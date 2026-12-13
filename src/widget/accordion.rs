//! Animated collapsible accordion sections.
//!
//! An [`Accordion`] organizes related content into vertically stacked,
//! collapsible [`Item`] sections with smooth height reveal, rotating chevron
//! indicators, and hover feedback.
//!
//! By default an [`Accordion`] manages its own expanded state (uncontrolled)
//! with a single section open at a time. Call [`Accordion::multiple`] to allow
//! multiple sections to remain open simultaneously, or set [`Item::expanded`]
//! together with [`Accordion::on_toggle`] to control expanded state from
//! application state.

use std::f32::consts::FRAC_PI_2;

use crate::{
    Element, Theme, icon, spacing,
    token::{Interaction, Surface},
    widget::text::Size as TextSize,
};
use iced_core::{
    Animation, Background, Border, Color, Event, Font, Layout, Length, Padding, Pixels, Radians,
    Rectangle, Shadow, Shell, Size, Vector, Widget, alignment, animation, border, layout, mouse,
    overlay, renderer, svg, text,
    time::{Duration, Instant},
    touch,
    widget::{self, Operation, Tree, tree},
    window,
};

/// Duration of the expand/collapse height and chevron rotation animation.
const EXPANSION_DURATION: Duration = Duration::from_millis(240);

/// Duration of the header hover background and icon color transition.
const HOVER_DURATION: Duration = Duration::from_millis(120);

/// Size of the trailing disclosure chevron icon in logical pixels.
const CHEVRON_SIZE: f32 = 16.0;

/// Spacing between title/subtitle text, optional trailing widget, and chevron.
const HEADER_GAP: f32 = spacing::SM;

/// Vertical spacing between title and subtitle in a header.
const SUBTITLE_GAP: f32 = spacing::XXS;

/// Maximum vertical slide distance applied to body content during reveal.
const MAX_SLIDE_OFFSET: f32 = 10.0;

/// Default header padding.
const DEFAULT_HEADER_PADDING: Padding = Padding {
    top: spacing::MD,
    right: spacing::LG,
    bottom: spacing::MD,
    left: spacing::LG,
};

/// Default body content padding.
const DEFAULT_CONTENT_PADDING: Padding = Padding {
    top: spacing::SM,
    right: spacing::LG,
    bottom: spacing::SM,
    left: spacing::LG,
};

/// Creates an [`Accordion`] from an iterator of [`Item`]s.
pub fn accordion<'a, Message, Renderer>(
    items: impl IntoIterator<Item = Item<'a, Message, Renderer>>,
) -> Accordion<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    Accordion::new(items)
}

/// Creates a collapsible [`Item`] with a header `title` and body `content`.
pub fn item<'a, Message, Renderer>(
    title: impl text::IntoFragment<'a>,
    content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
) -> Item<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    Item::new(title, content)
}

/// A single collapsible section within an [`Accordion`].
pub struct Item<'a, Message, Renderer = iced_widget::Renderer> {
    title: text::Fragment<'a>,
    subtitle: Option<text::Fragment<'a>>,
    content: Element<'a, Message, Renderer>,
    trailing: Option<Element<'a, Message, Renderer>>,
    is_expanded: Option<bool>,
    default_expanded: bool,
    disabled: bool,
}

impl<'a, Message, Renderer> Item<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    /// Creates a new collapsible [`Item`] with the given `title` and body `content`.
    pub fn new(
        title: impl text::IntoFragment<'a>,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            title: title.into_fragment(),
            subtitle: None,
            content: iced_core::Widget::_boxed(content),
            trailing: None,
            is_expanded: None,
            default_expanded: false,
            disabled: false,
        }
    }

    /// Sets a muted subtitle displayed beneath the header title.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl text::IntoFragment<'a>) -> Self {
        self.subtitle = Some(subtitle.into_fragment());
        self
    }

    /// Sets a trailing widget displayed in the header before the disclosure chevron.
    ///
    /// Events captured by the trailing widget will not toggle the section.
    #[must_use]
    pub fn trailing(
        mut self,
        trailing: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        self.trailing = Some(iced_core::Widget::_boxed(trailing));
        self
    }

    /// Controls whether this item is expanded from application state.
    ///
    /// Pair with [`Accordion::on_toggle`] to respond to user clicks.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.is_expanded = Some(expanded);
        self
    }

    /// Sets whether this item starts expanded when uncontrolled.
    ///
    /// Ignored when [`Item::expanded`] is also set.
    #[must_use]
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.default_expanded = expanded;
        self
    }

    /// Disables user interaction on this section's header.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A vertically stacked group of animated collapsible sections.
pub struct Accordion<'a, Message, Renderer = iced_widget::Renderer> {
    items: Vec<Item<'a, Message, Renderer>>,
    multiple: bool,
    collapsible: bool,
    on_toggle: Option<Box<dyn Fn(usize, bool) -> Message + 'a>>,
    width: Length,
    spacing: Option<f32>,
    header_padding: Padding,
    content_padding: Padding,
    title_size: Option<Pixels>,
    subtitle_size: Option<Pixels>,
    font: Option<Font>,
    animated: bool,
    class: Class<'a>,
}

impl<'a, Message, Renderer> Accordion<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    /// Creates a new [`Accordion`] from an iterator of [`Item`]s.
    pub fn new(items: impl IntoIterator<Item = Item<'a, Message, Renderer>>) -> Self {
        Self {
            items: items.into_iter().collect(),
            multiple: false,
            collapsible: true,
            on_toggle: None,
            width: Length::Fill,
            spacing: None,
            header_padding: DEFAULT_HEADER_PADDING,
            content_padding: DEFAULT_CONTENT_PADDING,
            title_size: None,
            subtitle_size: None,
            font: None,
            animated: true,
            class: Class::default(),
        }
    }

    /// Appends an [`Item`] to the [`Accordion`].
    #[must_use]
    pub fn push(mut self, item: Item<'a, Message, Renderer>) -> Self {
        self.items.push(item);
        self
    }

    /// Sets whether multiple sections may be expanded simultaneously.
    ///
    /// Defaults to `false` (expanding one section collapses any other open section).
    #[must_use]
    pub fn multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    /// Sets whether an expanded section can be collapsed by clicking its header
    /// when [`Accordion::multiple`] is `false`.
    ///
    /// Defaults to `true`.
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Sets a callback invoked with `(index, next_expanded)` when a section header is clicked.
    #[must_use]
    pub fn on_toggle(mut self, on_toggle: impl Fn(usize, bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    /// Sets the width of the [`Accordion`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the vertical spacing between sections.
    ///
    /// By default [`Variant::Separated`] uses [`spacing::SM`], [`Variant::Ghost`]
    /// uses [`spacing::XXS`], and [`Variant::Grouped`] / [`Variant::Flush`] use `0.0`
    /// (with hairline dividers drawn between adjacent sections).
    #[must_use]
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = Some(spacing.into().0);
        self
    }

    /// Sets the padding inside each section's clickable header.
    #[must_use]
    pub fn header_padding(mut self, padding: impl Into<Padding>) -> Self {
        self.header_padding = padding.into();
        self
    }

    /// Sets the padding around each section's body content.
    #[must_use]
    pub fn content_padding(mut self, padding: impl Into<Padding>) -> Self {
        self.content_padding = padding.into();
        self
    }

    /// Sets the text size of section titles.
    #[must_use]
    pub fn title_size(mut self, size: impl Into<Pixels>) -> Self {
        self.title_size = Some(size.into());
        self
    }

    /// Sets the text size of section subtitles.
    #[must_use]
    pub fn subtitle_size(mut self, size: impl Into<Pixels>) -> Self {
        self.subtitle_size = Some(size.into());
        self
    }

    /// Sets the [`Font`] used for section titles and subtitles.
    #[must_use]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    /// Enables or disables built-in expand/collapse, chevron, and hover animations.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets a custom style function for the [`Accordion`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the style class of the [`Accordion`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn effective_spacing(&self) -> f32 {
        if let Some(spacing) = self.spacing {
            return spacing;
        }

        match self.class {
            Class::Variant(Variant::Separated) => spacing::SM,
            Class::Variant(Variant::Ghost) => spacing::XXS,
            Class::Variant(Variant::Grouped | Variant::Flush) | Class::Custom(_) => 0.0,
        }
    }

    fn is_separated(&self) -> bool {
        matches!(self.class, Class::Variant(Variant::Separated))
    }

    fn is_ghost(&self) -> bool {
        matches!(self.class, Class::Variant(Variant::Ghost))
    }
}

/// The interaction status of an [`Accordion`] section header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The section header is idle and can be interacted with.
    Active {
        /// Whether the section is currently expanded.
        is_expanded: bool,
    },
    /// The pointer is hovering over the section header.
    Hovered {
        /// Whether the section is currently expanded.
        is_expanded: bool,
    },
    /// The section header is currently being pressed.
    Pressed {
        /// Whether the section is currently expanded.
        is_expanded: bool,
    },
    /// The section is disabled and cannot be toggled.
    Disabled {
        /// Whether the section is currently expanded.
        is_expanded: bool,
    },
}

/// The visual appearance of an [`Accordion`] and its sections.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the accordion container (or each card in [`Variant::Separated`]).
    pub background: Option<Background>,
    /// The outer border and corner radius.
    pub border: Border,
    /// The drop shadow cast by the container or cards.
    pub shadow: Shadow,
    /// The color of hairline dividers between adjacent sections.
    pub divider_color: Color,
    /// The thickness of hairline dividers between adjacent sections.
    pub divider_width: f32,
    /// The background drawn behind a section header (typically on hover or press).
    pub header_background: Option<Background>,
    /// The corner radius of a standalone header highlight (used by [`Variant::Ghost`]).
    pub header_radius: border::Radius,
    /// The color of section titles.
    pub title_color: Color,
    /// The color of section subtitles.
    pub subtitle_color: Color,
    /// The color of the disclosure chevron icon.
    pub icon_color: Color,
}

/// A custom accordion style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// An accordion style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A single rounded card containing all sections, separated by hairline dividers.
    #[default]
    Grouped,
    /// Individual rounded cards for each section, separated by spacing.
    Separated,
    /// Borderless sections separated by hairline dividers, flush with the surrounding plane.
    Flush,
    /// Minimal borderless sections with no dividers and a rounded hover pill on headers.
    Ghost,
}

/// A built-in variant or custom style function.
pub enum Class<'a> {
    /// A built-in variant.
    Variant(Variant),
    /// A custom style function.
    Custom(StyleFn<'a>),
}

impl Default for Class<'_> {
    fn default() -> Self {
        Self::Variant(Variant::default())
    }
}

impl<'a> From<Variant> for Class<'a> {
    fn from(variant: Variant) -> Self {
        Self::Variant(variant)
    }
}

impl<'a> From<StyleFn<'a>> for Class<'a> {
    fn from(style: StyleFn<'a>) -> Self {
        Self::Custom(style)
    }
}

/// The theme catalog used to style an [`Accordion`].
pub trait Catalog: Sized {
    /// The accordion style class type.
    type Class<'a>;

    /// Returns the default accordion class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves an accordion class into a [`Style`] for the given [`Status`].
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;

    /// The global text selection color.
    fn selection(&self) -> Color;
}

impl Catalog for Theme {
    type Class<'a> = Class<'a>;

    fn default<'a>() -> Self::Class<'a> {
        Class::default()
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        match class {
            Class::Variant(variant) => appearance(self, status, *variant),
            Class::Custom(style) => style(self, status),
        }
    }

    fn selection(&self) -> Color {
        self.colors().interaction.text_selection.into()
    }
}

/// Returns the style for a built-in accordion variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    let appearance = theme.appearance();
    let colors = theme.colors();

    let (is_expanded, is_disabled) = match status {
        Status::Active { is_expanded }
        | Status::Hovered { is_expanded }
        | Status::Pressed { is_expanded } => (is_expanded, false),
        Status::Disabled { is_expanded } => (is_expanded, true),
    };

    let surface = match variant {
        Variant::Grouped | Variant::Separated => Surface::Raised,
        Variant::Flush | Variant::Ghost => Surface::Surface,
    };

    let header_background = match status {
        Status::Hovered { .. } => Some(Background::Color(
            theme.interaction_on(surface, Interaction::Hover).into(),
        )),
        Status::Pressed { .. } => Some(Background::Color(
            theme.interaction_on(surface, Interaction::Pressed).into(),
        )),
        Status::Active { .. } | Status::Disabled { .. } => None,
    };

    let title_color = if is_disabled {
        colors.content.disabled.into()
    } else {
        colors.content.primary.into()
    };

    let subtitle_color = if is_disabled {
        colors.content.disabled.into()
    } else {
        colors.content.muted.into()
    };

    let icon_color = if is_disabled {
        colors.content.disabled.into()
    } else if is_expanded || matches!(status, Status::Hovered { .. } | Status::Pressed { .. }) {
        colors.content.primary.into()
    } else {
        colors.content.muted.into()
    };

    match variant {
        Variant::Grouped => Style {
            background: Some(Background::Color(theme.surface(Surface::Raised).into())),
            border: Border {
                color: colors.borders.subtle.into(),
                width: appearance.border.hairline,
                radius: appearance.radius.md.into(),
            },
            shadow: Shadow::default(),
            divider_color: colors.borders.subtle.into(),
            divider_width: appearance.border.hairline,
            header_background,
            header_radius: 0.0.into(),
            title_color,
            subtitle_color,
            icon_color,
        },
        Variant::Separated => Style {
            background: Some(Background::Color(theme.surface(Surface::Raised).into())),
            border: Border {
                color: colors.borders.subtle.into(),
                width: appearance.border.hairline,
                radius: appearance.radius.md.into(),
            },
            shadow: Shadow::default(),
            divider_color: Color::TRANSPARENT,
            divider_width: 0.0,
            header_background,
            header_radius: 0.0.into(),
            title_color,
            subtitle_color,
            icon_color,
        },
        Variant::Flush => Style {
            background: None,
            border: Border::default(),
            shadow: Shadow::default(),
            divider_color: colors.borders.subtle.into(),
            divider_width: appearance.border.hairline,
            header_background,
            header_radius: 0.0.into(),
            title_color,
            subtitle_color,
            icon_color,
        },
        Variant::Ghost => Style {
            background: None,
            border: Border::default(),
            shadow: Shadow::default(),
            divider_color: Color::TRANSPARENT,
            divider_width: 0.0,
            header_background,
            header_radius: appearance.radius.sm.into(),
            title_color,
            subtitle_color,
            icon_color,
        },
    }
}

struct ItemState<P: text::Paragraph> {
    title: text::paragraph::Plain<P>,
    subtitle: text::paragraph::Plain<P>,
    is_expanded: bool,
    expansion: Animation<bool>,
    hover: Animation<bool>,
    is_pressed: bool,
    header_height: f32,
    body_height: f32,
    title_bounds: Rectangle,
    subtitle_bounds: Option<Rectangle>,
    chevron_bounds: Rectangle,
}

impl<P: text::Paragraph> ItemState<P> {
    fn new(is_expanded: bool) -> Self {
        Self {
            title: text::paragraph::Plain::default(),
            subtitle: text::paragraph::Plain::default(),
            is_expanded,
            expansion: new_expansion_animation(is_expanded),
            hover: new_hover_animation(false),
            is_pressed: false,
            header_height: 0.0,
            body_height: 0.0,
            title_bounds: Rectangle::default(),
            subtitle_bounds: None,
            chevron_bounds: Rectangle::default(),
        }
    }

    fn set_expanded(&mut self, expanded: bool, animated: bool, now: Instant) {
        if self.is_expanded == expanded {
            return;
        }
        self.is_expanded = expanded;
        if animated {
            self.expansion.go_mut(expanded, now);
        } else {
            self.expansion = new_expansion_animation(expanded);
        }
    }

    fn progress(&self, now: Instant) -> f32 {
        self.expansion.interpolate(0.0_f32, 1.0_f32, now)
    }

    fn is_expansion_animating(&self, now: Instant) -> bool {
        self.expansion.is_animating(now)
    }

    fn is_hover_animating(&self, now: Instant) -> bool {
        self.hover.is_animating(now)
    }
}

struct State<P: text::Paragraph> {
    items: Vec<ItemState<P>>,
    now: Instant,
    was_expansion_animating: bool,
    last_hovered: Option<usize>,
}

impl<P: text::Paragraph> State<P> {
    fn new(initial: &[bool]) -> Self {
        Self {
            items: initial.iter().map(|&open| ItemState::new(open)).collect(),
            now: Instant::now(),
            was_expansion_animating: false,
            last_hovered: None,
        }
    }

    fn any_expansion_animating(&self, now: Instant) -> bool {
        self.items
            .iter()
            .any(|item| item.is_expansion_animating(now))
    }

    fn any_hover_animating(&self, now: Instant) -> bool {
        self.items.iter().any(|item| item.is_hover_animating(now))
    }
}

fn new_expansion_animation(is_expanded: bool) -> Animation<bool> {
    Animation::new(is_expanded)
        .duration(EXPANSION_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn new_hover_animation(is_hovered: bool) -> Animation<bool> {
    Animation::new(is_hovered)
        .duration(HOVER_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

impl<Message, Renderer> widget::Meta for Accordion<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: text::Renderer + svg::Renderer,
{
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Accordion<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: text::Renderer + svg::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        let mut seen_open = false;
        let initial: Vec<bool> = self
            .items
            .iter()
            .map(|item| {
                let want_open = item.is_expanded.unwrap_or(item.default_expanded);
                if !self.multiple && item.is_expanded.is_none() {
                    if want_open && !seen_open {
                        seen_open = true;
                        true
                    } else {
                        false
                    }
                } else {
                    want_open
                }
            })
            .collect();

        tree::State::new(State::<Renderer::Paragraph>::new(&initial))
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Shrink,
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        let now = Instant::now();
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if state.items.len() < self.items.len() {
            for item in &self.items[state.items.len()..] {
                let initial = item.is_expanded.unwrap_or(item.default_expanded);
                state.items.push(ItemState::new(initial));
            }
        } else if state.items.len() > self.items.len() {
            state.items.truncate(self.items.len());
        }

        for (item, item_state) in self.items.iter().zip(state.items.iter_mut()) {
            if let Some(controlled) = item.is_expanded
                && item_state.is_expanded != controlled
            {
                item_state.set_expanded(controlled, self.animated, now);
                state.now = now;
            }

            if item.disabled {
                item_state.is_pressed = false;
                if item_state.hover.value() {
                    item_state.hover = new_hover_animation(false);
                }
            }
        }

        tree.children.resize_with(self.items.len(), Tree::empty);
        for (item, item_tree) in self.items.iter_mut().zip(tree.children.iter_mut()) {
            if let Some(trailing) = &mut item.trailing {
                item_tree.diff_children(&mut [&mut item.content, trailing]);
            } else {
                item_tree.diff_children(&mut [&mut item.content]);
            }
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let limits = limits.width(self.width);
        let max_width = limits.max.width;
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let now = state.now;
        let spacing = self.effective_spacing();
        let title_size = self.title_size.unwrap_or_else(|| TextSize::Body.into());
        let subtitle_size = self.subtitle_size.unwrap_or_else(|| TextSize::Label.into());

        tree.children.resize_with(self.items.len(), Tree::empty);

        let mut y = 0.0_f32;
        let mut max_item_width = 0.0_f32;

        for (index, ((item, item_state), item_tree)) in self
            .items
            .iter_mut()
            .zip(state.items.iter_mut())
            .zip(tree.children.iter_mut())
            .enumerate()
        {
            if index > 0 {
                y += spacing;
            }

            let available_width = if max_width.is_finite() {
                max_width
            } else {
                limits.min.width
            };

            // Layout optional trailing widget first so we know how much width remains for text.
            let trailing_size = if let Some(trailing) = &mut item.trailing {
                let trailing_limits = layout::Limits::new(
                    Size::ZERO,
                    Size::new(
                        (available_width
                            - self.header_padding.x()
                            - CHEVRON_SIZE
                            - HEADER_GAP * 2.0)
                            .max(0.0),
                        f32::INFINITY,
                    ),
                );
                trailing.layout(&mut item_tree.children[1], renderer, &trailing_limits);
                item_tree.children[1].size
            } else {
                Size::ZERO
            };

            let reserved_right = CHEVRON_SIZE
                + HEADER_GAP
                + if item.trailing.is_some() {
                    trailing_size.width + HEADER_GAP
                } else {
                    0.0
                };

            let text_max_width =
                (available_width - self.header_padding.x() - reserved_right).max(0.0);
            let text_limits =
                layout::Limits::new(Size::ZERO, Size::new(text_max_width, f32::INFINITY));

            let title_size_px = widget::text::layout(
                &mut item_state.title,
                renderer,
                &text_limits,
                item.title.as_ref(),
                widget::text::Format {
                    width: Length::Shrink,
                    height: Length::Shrink,
                    line_height: None,
                    size: Some(title_size),
                    font: self.font,
                    align_x: text::Alignment::Default,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Auto,
                    wrapping: text::Wrapping::Word,
                    ellipsis: text::Ellipsis::None,
                },
            );

            let subtitle_size_px = if let Some(subtitle) = item.subtitle.as_deref() {
                Some(widget::text::layout(
                    &mut item_state.subtitle,
                    renderer,
                    &text_limits,
                    subtitle,
                    widget::text::Format {
                        width: Length::Shrink,
                        height: Length::Shrink,
                        line_height: None,
                        size: Some(subtitle_size),
                        font: self.font,
                        align_x: text::Alignment::Default,
                        align_y: alignment::Vertical::Top,
                        shaping: text::Shaping::Auto,
                        wrapping: text::Wrapping::Word,
                        ellipsis: text::Ellipsis::None,
                    },
                ))
            } else {
                None
            };

            let text_block_height = match subtitle_size_px {
                Some(sub) => title_size_px.height + SUBTITLE_GAP + sub.height,
                None => title_size_px.height,
            };
            let text_block_width = match subtitle_size_px {
                Some(sub) => title_size_px.width.max(sub.width),
                None => title_size_px.width,
            };

            let header_inner_height = text_block_height
                .max(trailing_size.height)
                .max(CHEVRON_SIZE);
            let header_height = header_inner_height + self.header_padding.y();

            let natural_header_width = self.header_padding.x() + text_block_width + reserved_right;

            let item_width = match self.width {
                Length::Fill | Length::FillPortion(_) if max_width.is_finite() => max_width,
                Length::Fixed(w) => w.clamp(limits.min.width, limits.max.width),
                _ => natural_header_width.clamp(limits.min.width, limits.max.width),
            };

            // Position header sub-elements relative to item top-left.
            let text_top =
                self.header_padding.top + (header_inner_height - text_block_height) / 2.0;
            item_state.title_bounds = Rectangle {
                x: self.header_padding.left,
                y: text_top,
                width: text_max_width
                    .min(item_width - self.header_padding.x() - reserved_right)
                    .max(0.0),
                height: title_size_px.height,
            };
            item_state.subtitle_bounds = subtitle_size_px.map(|sub| Rectangle {
                x: self.header_padding.left,
                y: text_top + title_size_px.height + SUBTITLE_GAP,
                width: item_state.title_bounds.width,
                height: sub.height,
            });

            let chevron_x = (item_width - self.header_padding.right - CHEVRON_SIZE).max(0.0);
            let chevron_y = self.header_padding.top + (header_inner_height - CHEVRON_SIZE) / 2.0;
            item_state.chevron_bounds = Rectangle {
                x: chevron_x,
                y: chevron_y,
                width: CHEVRON_SIZE,
                height: CHEVRON_SIZE,
            };

            if item.trailing.is_some() {
                let trailing_x = (chevron_x - HEADER_GAP - trailing_size.width).max(0.0);
                let trailing_y =
                    self.header_padding.top + (header_inner_height - trailing_size.height) / 2.0;
                item_tree.children[1].translation = Vector::new(trailing_x, trailing_y);
            }

            // Layout body content at its full natural height when visible or animating.
            let progress = item_state.progress(now);
            let body_height = if progress > 0.001 || item_state.is_expanded {
                let content_max_width = (item_width - self.content_padding.x()).max(0.0);
                let content_limits =
                    layout::Limits::new(Size::ZERO, Size::new(content_max_width, f32::INFINITY));
                item.content
                    .layout(&mut item_tree.children[0], renderer, &content_limits);
                item_tree.children[0].translation = Vector::new(
                    self.content_padding.left,
                    header_height + self.content_padding.top,
                );
                item_tree.children[0].size.height + self.content_padding.y()
            } else {
                0.0
            };

            let visible_body_height = if progress <= 0.001 {
                0.0
            } else if progress >= 0.999 {
                body_height
            } else {
                (body_height * progress).round()
            };

            item_state.header_height = header_height;
            item_state.body_height = body_height;

            let item_height = header_height + visible_body_height;
            item_tree.translation = Vector::new(0.0, y);
            item_tree.size = Size::new(item_width, item_height);

            y += item_height;
            max_item_width = max_item_width.max(item_width);
        }

        tree.size = limits.resolve(self.width, Length::Shrink, Size::new(max_item_width, y));
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let now = state.now;

        // 1. Forward events to trailing header widgets and visible body content first.
        let mut clicked_index: Option<usize> = None;
        let mut hovered_index: Option<usize> = None;

        for (index, ((item, item_state), (item_layout, item_tree))) in self
            .items
            .iter_mut()
            .zip(state.items.iter_mut())
            .zip(layout.iter_mut(&mut tree.children))
            .enumerate()
        {
            let item_bounds = item_layout.bounds();
            let header_bounds = Rectangle {
                height: item_state.header_height,
                ..item_bounds
            };

            // Forward to trailing widget if present.
            if let Some(trailing) = &mut item.trailing {
                let trailing_tree = &mut item_tree.children[1];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                trailing.update(
                    trailing_tree,
                    event,
                    trailing_layout,
                    cursor,
                    renderer,
                    shell,
                    viewport,
                );
            }

            // Forward to body content when expanded or animating open.
            let progress = item_state.progress(now);
            if progress > 0.001 {
                let visible_body_bounds = Rectangle {
                    x: item_bounds.x,
                    y: item_bounds.y + item_state.header_height,
                    width: item_bounds.width,
                    height: (item_bounds.height - item_state.header_height).max(0.0),
                };

                let content_cursor = if progress >= 0.999 || cursor.is_over(visible_body_bounds) {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                };

                let content_tree = &mut item_tree.children[0];
                let content_layout = Layout::new(content_tree.size)
                    .move_to(item_bounds.position() + content_tree.translation);

                let content_viewport = if progress >= 0.999 {
                    *viewport
                } else {
                    viewport
                        .intersection(&visible_body_bounds)
                        .unwrap_or_default()
                };

                item.content.update(
                    content_tree,
                    event,
                    content_layout,
                    content_cursor,
                    renderer,
                    shell,
                    &content_viewport,
                );
            }

            let over_interactive_trailing = item.trailing.as_ref().is_some_and(|trailing| {
                let trailing_tree = &item_tree.children[1];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                cursor.is_over(trailing_layout.bounds())
                    && trailing.mouse_interaction(
                        trailing_tree,
                        trailing_layout,
                        cursor,
                        viewport,
                        renderer,
                    ) != mouse::Interaction::None
            });

            let is_header_hovered =
                !item.disabled && cursor.is_over(header_bounds) && !over_interactive_trailing;
            if is_header_hovered {
                hovered_index = Some(index);
            }

            // Handle header press/release only if no child captured the event.
            if !item.disabled && !shell.is_event_captured() {
                match event {
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    | Event::Touch(touch::Event::FingerPressed { .. }) => {
                        if is_header_hovered {
                            item_state.is_pressed = true;
                            shell.capture_event();
                            shell.request_redraw();
                        }
                    }
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    | Event::Touch(touch::Event::FingerLifted { .. }) => {
                        if item_state.is_pressed {
                            item_state.is_pressed = false;
                            if is_header_hovered {
                                clicked_index = Some(index);
                            }
                            shell.capture_event();
                            shell.request_redraw();
                        }
                    }
                    Event::Touch(touch::Event::FingerLost { .. }) if item_state.is_pressed => {
                        item_state.is_pressed = false;
                        shell.request_redraw();
                    }
                    _ => {}
                }
            }
        }

        // 2. Apply toggle when a header was clicked.
        if let Some(index) = clicked_index {
            let toggle_now = Instant::now();
            state.now = toggle_now;

            let item = &self.items[index];
            let current = state.items[index].is_expanded;
            let next = !current;

            if item.is_expanded.is_some() {
                // Controlled mode: only emit the callback.
                if let Some(on_toggle) = &self.on_toggle {
                    shell.publish(on_toggle(index, next));
                }
            } else {
                // Uncontrolled mode: update internal state respecting `multiple` and `collapsible`.
                let allow_change = next || self.multiple || self.collapsible;
                if allow_change {
                    if next && !self.multiple {
                        for (i, other) in state.items.iter_mut().enumerate() {
                            if i != index && other.is_expanded {
                                other.set_expanded(false, self.animated, toggle_now);
                            }
                        }
                    }
                    state.items[index].set_expanded(next, self.animated, toggle_now);
                    if let Some(on_toggle) = &self.on_toggle {
                        shell.publish(on_toggle(index, next));
                    }
                    shell.invalidate_layout();
                    shell.request_redraw();
                }
            }
        }

        // 3. Update hover animations on hover target change.
        if state.last_hovered != hovered_index {
            let hover_now = Instant::now();
            state.now = hover_now;
            state.last_hovered = hovered_index;

            for (index, item_state) in state.items.iter_mut().enumerate() {
                let want_hover = hovered_index == Some(index);
                if item_state.hover.value() != want_hover {
                    if self.animated {
                        item_state.hover.go_mut(want_hover, hover_now);
                    } else {
                        item_state.hover = new_hover_animation(want_hover);
                    }
                }
            }

            shell.request_redraw();
        }

        // 4. Advance animations on RedrawRequested.
        if let Event::Window(window::Event::RedrawRequested(frame_now)) = event {
            state.now = *frame_now;

            let expansion_animating = state.any_expansion_animating(*frame_now);
            let hover_animating = state.any_hover_animating(*frame_now);

            if expansion_animating {
                state.was_expansion_animating = true;
                shell.invalidate_layout();
                shell.request_redraw();
            } else if state.was_expansion_animating {
                state.was_expansion_animating = false;
                shell.invalidate_layout();
                shell.request_redraw();
            } else if hover_animating && layout.bounds().intersection(viewport).is_some() {
                shell.request_redraw();
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let now = state.now;

        for ((item, item_state), (item_layout, item_tree)) in self
            .items
            .iter()
            .zip(state.items.iter())
            .zip(layout.iter(&tree.children))
        {
            let item_bounds = item_layout.bounds();
            let header_bounds = Rectangle {
                height: item_state.header_height,
                ..item_bounds
            };

            if let Some(trailing) = &item.trailing {
                let trailing_tree = &item_tree.children[1];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                let interaction = trailing.mouse_interaction(
                    trailing_tree,
                    trailing_layout,
                    cursor,
                    viewport,
                    renderer,
                );
                if interaction != mouse::Interaction::None {
                    return interaction;
                }
            }

            if cursor.is_over(header_bounds) {
                return if item.disabled {
                    mouse::Interaction::NotAllowed
                } else {
                    mouse::Interaction::Pointer
                };
            }

            let progress = item_state.progress(now);
            if progress > 0.001 {
                let visible_body_bounds = Rectangle {
                    x: item_bounds.x,
                    y: item_bounds.y + item_state.header_height,
                    width: item_bounds.width,
                    height: (item_bounds.height - item_state.header_height).max(0.0),
                };

                if cursor.is_over(visible_body_bounds) {
                    let content_tree = &item_tree.children[0];
                    let content_layout = Layout::new(content_tree.size)
                        .move_to(item_bounds.position() + content_tree.translation);
                    let interaction = item.content.mouse_interaction(
                        content_tree,
                        content_layout,
                        cursor,
                        viewport,
                        renderer,
                    );
                    if interaction != mouse::Interaction::None {
                        return interaction;
                    }
                }
            }
        }

        mouse::Interaction::None
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let now = state.now;
        let base_style = theme.style(&self.class, Status::Active { is_expanded: false });
        let is_separated = self.is_separated();
        let is_ghost = self.is_ghost();
        let item_count = self.items.len();

        // Draw unified outer background for non-separated variants (e.g. Grouped).
        if !is_separated && (base_style.background.is_some() || base_style.shadow.color.a > 0.0) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color::TRANSPARENT,
                        width: 0.0,
                        radius: base_style.border.radius,
                    },
                    shadow: base_style.shadow,
                    snap: true,
                },
                base_style
                    .background
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        for (index, ((item, item_state), (item_layout, item_tree))) in self
            .items
            .iter()
            .zip(state.items.iter())
            .zip(layout.iter(&tree.children))
            .enumerate()
        {
            let item_bounds = item_layout.bounds();
            if !item_bounds.intersects(viewport) {
                continue;
            }

            let progress = item_state.progress(now);
            let hover_t = if item.disabled {
                0.0
            } else {
                item_state.hover.interpolate(0.0_f32, 1.0_f32, now)
            };

            let active_style = theme.style(
                &self.class,
                if item.disabled {
                    Status::Disabled {
                        is_expanded: item_state.is_expanded,
                    }
                } else {
                    Status::Active {
                        is_expanded: item_state.is_expanded,
                    }
                },
            );

            let interactive_style = if item.disabled {
                active_style
            } else if item_state.is_pressed {
                theme.style(
                    &self.class,
                    Status::Pressed {
                        is_expanded: item_state.is_expanded,
                    },
                )
            } else if hover_t > 0.001 {
                let hovered = theme.style(
                    &self.class,
                    Status::Hovered {
                        is_expanded: item_state.is_expanded,
                    },
                );
                blend_header_style(active_style, hovered, hover_t)
            } else {
                active_style
            };

            // Draw individual card background for Separated variant.
            if is_separated
                && (active_style.background.is_some() || active_style.shadow.color.a > 0.0)
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: item_bounds,
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: active_style.border.radius,
                        },
                        shadow: active_style.shadow,
                        snap: true,
                    },
                    active_style
                        .background
                        .unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
            }

            let header_bounds = Rectangle {
                height: item_state.header_height,
                ..item_bounds
            };

            // Draw header hover/press background with corner radii matching the card position.
            if let Some(header_bg) = interactive_style.header_background {
                let visible_body_height = (item_bounds.height - item_state.header_height).max(0.0);
                let card_radius = if is_separated {
                    active_style.border.radius
                } else {
                    base_style.border.radius
                };
                let header_radius = header_hover_radius(
                    is_ghost,
                    is_separated,
                    index,
                    item_count,
                    visible_body_height,
                    card_radius,
                    interactive_style.header_radius,
                );

                renderer.fill_quad(
                    renderer::Quad {
                        bounds: header_bounds,
                        border: Border {
                            radius: header_radius,
                            ..Border::default()
                        },
                        ..renderer::Quad::default()
                    },
                    header_bg,
                );
            }

            // Draw hairline divider above non-first items in Grouped / Flush variants.
            if index > 0 && base_style.divider_width > 0.0 && base_style.divider_color.a > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: item_bounds.x,
                            y: item_bounds.y,
                            width: item_bounds.width,
                            height: base_style.divider_width,
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    base_style.divider_color,
                );
            }

            // Draw header title and optional subtitle.
            let title_bounds = Rectangle {
                x: item_bounds.x + item_state.title_bounds.x,
                y: item_bounds.y + item_state.title_bounds.y,
                ..item_state.title_bounds
            };
            widget::text::draw(
                renderer,
                defaults,
                title_bounds,
                item_state.title.raw(),
                widget::text::Style {
                    color: Some(interactive_style.title_color),
                    selection: None,
                },
                theme.selection(),
                viewport,
            );

            if let Some(sub_rel) = item_state.subtitle_bounds {
                let sub_bounds = Rectangle {
                    x: item_bounds.x + sub_rel.x,
                    y: item_bounds.y + sub_rel.y,
                    ..sub_rel
                };
                widget::text::draw(
                    renderer,
                    defaults,
                    sub_bounds,
                    item_state.subtitle.raw(),
                    widget::text::Style {
                        color: Some(interactive_style.subtitle_color),
                        selection: None,
                    },
                    theme.selection(),
                    viewport,
                );
            }

            // Draw optional trailing header widget.
            if let Some(trailing) = &item.trailing {
                let trailing_tree = &item_tree.children[1];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                trailing.draw(
                    trailing_tree,
                    renderer,
                    theme,
                    defaults,
                    trailing_layout,
                    cursor,
                    viewport,
                );
            }

            // Draw rotating disclosure chevron (0 rad = pointing right, pi/2 = pointing down).
            let chevron_bounds = Rectangle {
                x: item_bounds.x + item_state.chevron_bounds.x,
                y: item_bounds.y + item_state.chevron_bounds.y,
                ..item_state.chevron_bounds
            };
            renderer.draw_svg(
                svg::Svg::new(icon::chevron_right())
                    .color(interactive_style.icon_color)
                    .rotation(Radians(progress * FRAC_PI_2)),
                chevron_bounds,
                *viewport,
            );

            // Draw body content when expanded or animating.
            if progress > 0.001 {
                let visible_body_bounds = Rectangle {
                    x: item_bounds.x,
                    y: item_bounds.y + item_state.header_height,
                    width: item_bounds.width,
                    height: (item_bounds.height - item_state.header_height).max(0.0),
                };

                let content_tree = &item_tree.children[0];
                let content_layout = Layout::new(content_tree.size)
                    .move_to(item_bounds.position() + content_tree.translation);

                if progress >= 0.999 {
                    item.content.draw(
                        content_tree,
                        renderer,
                        theme,
                        defaults,
                        content_layout,
                        cursor,
                        viewport,
                    );
                } else if let Some(clip) = viewport.intersection(&visible_body_bounds) {
                    let slide_distance = (item_state.body_height * 0.12).min(MAX_SLIDE_OFFSET);
                    let slide_y = -(1.0 - progress) * slide_distance;

                    renderer.with_layer(clip, |renderer| {
                        renderer.with_translation(Vector::new(0.0, slide_y), |renderer| {
                            item.content.draw(
                                content_tree,
                                renderer,
                                theme,
                                defaults,
                                content_layout,
                                mouse::Cursor::Unavailable,
                                &clip,
                            );
                        });
                    });
                }
            }

            // Draw individual card border on top for Separated variant so hover fills stay crisp.
            if is_separated && active_style.border.width > 0.0 && active_style.border.color.a > 0.0
            {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: item_bounds,
                        border: active_style.border,
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    Color::TRANSPARENT,
                );
            }
        }

        // Draw unified outer border on top for non-separated variants so hover fills stay crisp.
        if !is_separated && base_style.border.width > 0.0 && base_style.border.color.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: base_style.border,
                    snap: true,
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let now = state.now;

        for ((item, item_state), (item_layout, item_tree)) in self
            .items
            .iter_mut()
            .zip(state.items.iter())
            .zip(layout.iter_mut(&mut tree.children))
        {
            let item_bounds = item_layout.bounds();

            if let Some(trailing) = &mut item.trailing {
                let trailing_tree = &mut item_tree.children[1];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                trailing.operate(
                    trailing_tree,
                    trailing_layout,
                    viewport,
                    renderer,
                    operation,
                );
            }

            if item_state.progress(now) > 0.001 {
                let content_tree = &mut item_tree.children[0];
                let content_layout = Layout::new(content_tree.size)
                    .move_to(item_bounds.position() + content_tree.translation);
                item.content
                    .operate(content_tree, content_layout, viewport, renderer, operation);
            }
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let now = state.now;
        let mut overlays = Vec::new();

        for ((item, item_state), (item_layout, item_tree)) in self
            .items
            .iter_mut()
            .zip(state.items.iter())
            .zip(layout.iter_mut(&mut tree.children))
        {
            let item_bounds = item_layout.bounds();
            let (content_slice, rest) = item_tree.children.split_at_mut(1);

            if let Some(trailing) = &mut item.trailing {
                let trailing_tree = &mut rest[0];
                let trailing_layout = Layout::new(trailing_tree.size)
                    .move_to(item_bounds.position() + trailing_tree.translation);
                overlays.extend(trailing.overlay(
                    trailing_tree,
                    trailing_layout,
                    renderer,
                    viewport,
                    translation,
                    window,
                ));
            }

            if item_state.progress(now) > 0.001 {
                let content_tree = &mut content_slice[0];
                let content_layout = Layout::new(content_tree.size)
                    .move_to(item_bounds.position() + content_tree.translation);
                overlays.extend(item.content.overlay(
                    content_tree,
                    content_layout,
                    renderer,
                    viewport,
                    translation,
                    window,
                ));
            }
        }

        overlays
    }
}

fn blend_header_style(from: Style, to: Style, t: f32) -> Style {
    let t = t.clamp(0.0, 1.0);
    let header_background = match (from.header_background, to.header_background) {
        (Some(Background::Color(a)), Some(Background::Color(b))) => {
            Some(Background::Color(blend_color(a, b, t)))
        }
        (None, Some(Background::Color(b))) => Some(Background::Color(Color { a: b.a * t, ..b })),
        (Some(Background::Color(a)), None) => Some(Background::Color(Color {
            a: a.a * (1.0 - t),
            ..a
        })),
        (_, other) => other,
    };

    Style {
        header_background,
        title_color: blend_color(from.title_color, to.title_color, t),
        subtitle_color: blend_color(from.subtitle_color, to.subtitle_color, t),
        icon_color: blend_color(from.icon_color, to.icon_color, t),
        ..to
    }
}

fn blend_color(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: lerp(a.r, b.r, t),
        g: lerp(a.g, b.g, t),
        b: lerp(a.b, b.b, t),
        a: lerp(a.a, b.a, t),
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Adjusts the header border radius based on the visible body height.
///
/// Ensures the bottom corners shrink smoothly as the body expands and contracts.
fn header_hover_radius(
    is_ghost: bool,
    is_separated: bool,
    index: usize,
    item_count: usize,
    visible_body_height: f32,
    card_radius: border::Radius,
    ghost_radius: border::Radius,
) -> border::Radius {
    if is_ghost {
        return ghost_radius;
    }

    let round_top = is_separated || index == 0;
    let round_bottom = is_separated || index + 1 == item_count;

    border::Radius {
        top_left: if round_top { card_radius.top_left } else { 0.0 },
        top_right: if round_top {
            card_radius.top_right
        } else {
            0.0
        },
        bottom_right: if round_bottom {
            (card_radius.bottom_right - visible_body_height).max(0.0)
        } else {
            0.0
        },
        bottom_left: if round_bottom {
            (card_radius.bottom_left - visible_body_height).max(0.0)
        } else {
            0.0
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::Point;

    #[test]
    fn appearance_resolves_all_variants_and_statuses() {
        let variants = [
            Variant::Grouped,
            Variant::Separated,
            Variant::Flush,
            Variant::Ghost,
        ];
        let statuses = [
            Status::Active { is_expanded: false },
            Status::Active { is_expanded: true },
            Status::Hovered { is_expanded: false },
            Status::Hovered { is_expanded: true },
            Status::Pressed { is_expanded: false },
            Status::Pressed { is_expanded: true },
            Status::Disabled { is_expanded: false },
            Status::Disabled { is_expanded: true },
        ];

        for theme in [Theme::default_dark(), Theme::default_light()] {
            for variant in variants {
                for status in statuses {
                    let style = appearance(&theme, status, variant);
                    assert!(style.title_color.a > 0.0);
                    assert!(style.icon_color.a > 0.0);

                    match variant {
                        Variant::Grouped | Variant::Separated => {
                            assert!(style.background.is_some());
                            assert!(style.border.width > 0.0);
                        }
                        Variant::Flush | Variant::Ghost => {
                            assert!(style.background.is_none());
                            assert_eq!(style.border.width, 0.0);
                        }
                    }

                    match variant {
                        Variant::Grouped | Variant::Flush => {
                            assert!(style.divider_width > 0.0);
                        }
                        Variant::Separated | Variant::Ghost => {
                            assert_eq!(style.divider_width, 0.0);
                        }
                    }

                    match status {
                        Status::Hovered { .. } | Status::Pressed { .. } => {
                            assert!(style.header_background.is_some());
                        }
                        Status::Active { .. } | Status::Disabled { .. } => {
                            assert!(style.header_background.is_none());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn item_state_toggles_without_animation() {
        let mut state: ItemState<()> = ItemState::new(false);
        let now = Instant::now();
        assert_eq!(state.progress(now), 0.0);

        state.set_expanded(true, false, now);
        assert!(state.is_expanded);
        assert_eq!(state.progress(now), 1.0);
        assert!(!state.is_expansion_animating(now));

        state.set_expanded(false, false, now);
        assert!(!state.is_expanded);
        assert_eq!(state.progress(now), 0.0);
    }

    #[test]
    fn item_state_animates_when_enabled() {
        let mut state: ItemState<()> = ItemState::new(false);
        let start = Instant::now();
        state.set_expanded(true, true, start);
        assert!(state.is_expanded);
        assert!(state.is_expansion_animating(start + Duration::from_millis(50)));

        let mid = state.progress(start + Duration::from_millis(100));
        assert!(mid > 0.0 && mid < 1.0);

        let end = state.progress(start + EXPANSION_DURATION + Duration::from_millis(10));
        assert_eq!(end, 1.0);
    }

    const VIEWPORT: Rectangle = Rectangle {
        x: 0.0,
        y: 0.0,
        width: 400.0,
        height: 600.0,
    };

    fn click(
        widget: &mut Accordion<'static, (usize, bool), ()>,
        tree: &mut Tree,
        point: Point,
    ) -> Vec<(usize, bool)> {
        let mut bus = iced_core::shell::Bus::default();
        let layout = Layout::new(tree.size);
        let cursor = mouse::Cursor::Available(point);

        for event in [
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ] {
            let mut shell =
                iced_core::Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);
            widget.update(tree, &event, layout, cursor, &(), &mut shell, &VIEWPORT);
        }

        widget.layout(tree, &(), &layout::Limits::new(Size::ZERO, VIEWPORT.size()));

        bus.drain().map(|(msg, _)| msg).collect()
    }

    #[test]
    fn uncontrolled_single_open_switches_and_collapses() {
        let mut widget = accordion([
            item("First", iced_widget::space().height(60.0)).default_expanded(true),
            item("Second", iced_widget::space().height(80.0)),
        ])
        .animated(false)
        .on_toggle(|i, open| (i, open));

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let state = tree.state.downcast_ref::<State<()>>();
        assert!(state.items[0].is_expanded);
        assert!(!state.items[1].is_expanded);
        let second_y = tree.children[1].translation.y + 10.0;

        // Clicking second header opens it and closes the first.
        let messages = click(&mut widget, &mut tree, Point::new(20.0, second_y));
        assert_eq!(messages, vec![(1, true)]);
        let state = tree.state.downcast_ref::<State<()>>();
        assert!(!state.items[0].is_expanded);
        assert!(state.items[1].is_expanded);

        // Clicking second header again collapses it (collapsible defaults to true).
        let second_y = tree.children[1].translation.y + 10.0;
        let messages = click(&mut widget, &mut tree, Point::new(20.0, second_y));
        assert_eq!(messages, vec![(1, false)]);
        let state = tree.state.downcast_ref::<State<()>>();
        assert!(!state.items[0].is_expanded);
        assert!(!state.items[1].is_expanded);
    }

    #[test]
    fn non_collapsible_keeps_active_item_open() {
        let mut widget = accordion([
            item("First", iced_widget::space().height(60.0)).default_expanded(true),
            item("Second", iced_widget::space().height(60.0)),
        ])
        .collapsible(false)
        .animated(false)
        .on_toggle(|i, open| (i, open));

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let messages = click(&mut widget, &mut tree, Point::new(20.0, 10.0));
        assert!(messages.is_empty());
        assert!(tree.state.downcast_ref::<State<()>>().items[0].is_expanded);
    }

    #[test]
    fn multiple_mode_keeps_other_items_open() {
        let mut widget = accordion([
            item("First", iced_widget::space().height(60.0)).default_expanded(true),
            item("Second", iced_widget::space().height(60.0)),
        ])
        .multiple(true)
        .animated(false);

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let second_y = tree.children[1].translation.y + 10.0;
        let _ = click(&mut widget, &mut tree, Point::new(20.0, second_y));
        let state = tree.state.downcast_ref::<State<()>>();
        assert!(state.items[0].is_expanded);
        assert!(state.items[1].is_expanded);
    }

    #[test]
    fn controlled_mode_emits_without_mutating_state() {
        let mut widget = accordion([
            item("First", iced_widget::space().height(60.0)).expanded(false),
            item("Second", iced_widget::space().height(60.0))
                .expanded(false)
                .disabled(true),
        ])
        .animated(false)
        .on_toggle(|i, open| (i, open));

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        // Clicking controlled item emits callback but leaves internal state untouched.
        let messages = click(&mut widget, &mut tree, Point::new(20.0, 10.0));
        assert_eq!(messages, vec![(0, true)]);
        assert!(!tree.state.downcast_ref::<State<()>>().items[0].is_expanded);

        // Clicking disabled item does nothing.
        let second_y = tree.children[1].translation.y + 10.0;
        let messages = click(&mut widget, &mut tree, Point::new(20.0, second_y));
        assert!(messages.is_empty());
    }

    #[test]
    fn decorative_trailing_allows_header_hover_and_toggle() {
        let mut widget = accordion([item("First", iced_widget::space().height(60.0))
            .trailing(iced_widget::space().width(40.0).height(20.0))])
        .animated(false)
        .on_toggle(|i, open| (i, open));

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let trailing_tree = &tree.children[0].children[1];
        let trailing_center = Point::new(
            trailing_tree.translation.x + trailing_tree.size.width / 2.0,
            trailing_tree.translation.y + trailing_tree.size.height / 2.0,
        );

        let messages = click(&mut widget, &mut tree, trailing_center);
        assert_eq!(messages, vec![(0, true)]);
        let state = tree.state.downcast_ref::<State<()>>();
        assert!(state.items[0].is_expanded);
        assert_eq!(state.last_hovered, Some(0));
    }

    #[test]
    fn interactive_trailing_captures_click_without_toggling() {
        let mut widget = accordion([item("First", iced_widget::space().height(60.0)).trailing(
            crate::widget::button(iced_widget::space().width(40.0).height(20.0))
                .on_press((99, true)),
        )])
        .animated(false)
        .on_toggle(|i, open| (i, open));

        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let trailing_tree = &tree.children[0].children[1];
        let trailing_center = Point::new(
            trailing_tree.translation.x + trailing_tree.size.width / 2.0,
            trailing_tree.translation.y + trailing_tree.size.height / 2.0,
        );

        let messages = click(&mut widget, &mut tree, trailing_center);
        assert_eq!(messages, vec![(99, true)]);
        let state = tree.state.downcast_ref::<State<()>>();
        assert!(!state.items[0].is_expanded);
        assert_eq!(state.last_hovered, None);
    }

    #[test]
    fn header_hover_radius_transitions_smoothly_with_visible_body_height() {
        let card: border::Radius = 12.0.into();
        let ghost: border::Radius = 6.0.into();

        // Separated: bottom corners smoothly shrink as visible body grows from 0 to radius.
        assert_eq!(
            header_hover_radius(false, true, 0, 2, 0.0, card, ghost),
            border::Radius::from(12.0)
        );
        assert_eq!(
            header_hover_radius(false, true, 0, 2, 5.0, card, ghost),
            border::Radius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 7.0,
                bottom_left: 7.0,
            }
        );
        assert_eq!(
            header_hover_radius(false, true, 0, 2, 12.0, card, ghost),
            border::Radius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            }
        );
        assert_eq!(
            header_hover_radius(false, true, 0, 2, 80.0, card, ghost),
            border::Radius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            }
        );

        // Grouped: last item smoothly rounds its bottom corners as body collapses.
        assert_eq!(
            header_hover_radius(false, false, 1, 2, 4.0, card, ghost),
            border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 8.0,
                bottom_left: 8.0,
            }
        );
        // Grouped: non-last item stays flat on the bottom.
        assert_eq!(
            header_hover_radius(false, false, 0, 2, 0.0, card, ghost),
            border::Radius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            }
        );
    }
}
