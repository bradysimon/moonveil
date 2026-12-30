//! Interactive chips for filtering, selection, actions, and removable tags.
//!
//! Use [`Badge`](super::Badge) for compact, read-only labels and counts.
//! Use [`Chip`] when the user can toggle, trigger, or dismiss an item.

use std::borrow::Cow;

use crate::{
    Element, Theme, icon, spacing,
    token::{Fill, Intent, Interaction, Pair, Surface},
    widget::text::{self, IntoFragment},
};
use iced_core::{
    Background, Border, Color, Event, Font, Layout, Length, Padding, Pixels, Rectangle, Shell,
    Size as LayoutSize, Vector, Widget, alignment, layout, mouse, renderer, svg,
    text::{self as core_text, paragraph::Plain},
    touch,
    widget::{self, Tree, tree},
};

/// Creates a chip displaying `label`.
pub fn chip<'a, Message, Renderer>(label: impl IntoFragment<'a>) -> Chip<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    Chip::new(label)
}

enum Leading<'a, Message, Renderer> {
    Svg(svg::Handle),
    Widget(Element<'a, Message, Renderer>),
}

/// An interactive pill or rounded tag supporting selection, click actions,
/// leading content, and an optional trailing remove button.
pub struct Chip<'a, Message, Renderer = iced_widget::Renderer>
where
    Renderer: core_text::Renderer + svg::Renderer,
{
    label: Cow<'a, str>,
    selected: bool,
    checkmark: bool,
    leading: Option<Leading<'a, Message, Renderer>>,
    on_press: Option<Message>,
    on_remove: Option<Message>,
    disabled: bool,
    class: Class<'a>,
    shape: Shape,
    size: Size,
    width: Length,
    font: Option<Font>,
}

impl<'a, Message, Renderer> Chip<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    /// Creates a chip displaying `label`.
    pub fn new(label: impl IntoFragment<'a>) -> Self {
        Self {
            label: label.into_fragment(),
            selected: false,
            checkmark: false,
            leading: None,
            on_press: None,
            on_remove: None,
            disabled: false,
            class: Class::default(),
            shape: Shape::default(),
            size: Size::default(),
            width: Length::Shrink,
            font: None,
        }
    }

    /// Sets whether the chip is in its selected state.
    #[must_use]
    pub fn selected(mut self, is_selected: bool) -> Self {
        self.selected = is_selected;
        self
    }

    /// Shows a leading checkmark when the chip is selected and no custom leading content is set.
    #[must_use]
    pub fn checkmark(mut self, show: bool) -> Self {
        self.checkmark = show;
        self
    }

    /// Sets a leading widget rendered before the label (such as an avatar,
    /// color dot, icon font glyph, or spinner).
    ///
    /// For SVG icons, [`Chip::icon`] is a convenience shortcut that avoids
    /// boxing and automatically sizes and tints the icon to match the chip.
    #[must_use]
    pub fn leading(
        mut self,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        self.leading = Some(Leading::Widget(content._boxed()));
        self
    }

    /// Sets a leading SVG icon rendered before the label.
    ///
    /// This is a shortcut for [`Chip::leading`] specialized for SVG handles:
    /// it automatically scales to [`Size::icon_size`] and tints to the chip's
    /// icon color without boxing a child widget.
    #[must_use]
    pub fn icon(mut self, handle: svg::Handle) -> Self {
        self.leading = Some(Leading::Svg(handle));
        self
    }

    /// Sets the message emitted when the chip body is pressed.
    #[must_use]
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Sets the message emitted when the chip body is pressed, if `Some`.
    #[must_use]
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    /// Shows a trailing remove (`×`) button that emits `message` when pressed.
    #[must_use]
    pub fn on_remove(mut self, message: Message) -> Self {
        self.on_remove = Some(message);
        self
    }

    /// Shows a trailing remove (`×`) button if `Some`.
    #[must_use]
    pub fn on_remove_maybe(mut self, message: Option<Message>) -> Self {
        self.on_remove = message;
        self
    }

    /// Disables all interaction on the chip and renders it in its disabled state.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the style class of the chip.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// Sets a custom style closure for the chip.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the corner treatment of variants.
    #[must_use]
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets the text size, icon size, and padding of the chip.
    #[must_use]
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Sets the width of the chip.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the font used for the chip label.
    #[must_use]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    fn leading_svg(&self) -> Option<svg::Handle> {
        match &self.leading {
            Some(Leading::Svg(handle)) => Some(handle.clone()),
            Some(Leading::Widget(_)) => None,
            None if self.checkmark && self.selected => Some(icon::check()),
            None => None,
        }
    }

    fn body_interactive(&self) -> bool {
        !self.disabled && self.on_press.is_some()
    }

    fn remove_interactive(&self) -> bool {
        !self.disabled && self.on_remove.is_some()
    }

    fn effective_padding(&self) -> Padding {
        let mut padding = self.size.padding();
        if self.on_remove.is_some() {
            padding.right = (padding.right * 0.5).max(spacing::XS);
        }
        padding
    }

    fn resolve_style(&self, theme: &Theme, status: Status) -> Style {
        match &self.class {
            Class::Variant(variant) => appearance(theme, status, *variant, self.shape),
            Class::Custom(style_fn) => style_fn(theme, status),
        }
    }
}

/// The interaction status of a [`Chip`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The chip is idle.
    Active {
        /// Whether the chip is currently selected.
        is_selected: bool,
    },
    /// The pointer is hovering over the chip body.
    Hovered {
        /// Whether the chip is currently selected.
        is_selected: bool,
    },
    /// The chip body is being pressed.
    Pressed {
        /// Whether the chip is currently selected.
        is_selected: bool,
    },
    /// The chip is disabled and cannot be interacted with.
    Disabled {
        /// Whether the chip is currently selected.
        is_selected: bool,
    },
}

/// The visual appearance of a [`Chip`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The fill of the chip container.
    pub background: Option<Background>,
    /// The color of the chip label.
    pub text_color: Color,
    /// The color of leading and trailing icons.
    pub icon_color: Color,
    /// The border and corner radius of the chip.
    pub border: Border,
    /// The highlight behind the remove button when hovered.
    pub remove_hover_background: Option<Background>,
    /// The highlight behind the remove button when pressed.
    pub remove_pressed_background: Option<Background>,
}

/// A custom chip style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// The visual treatment of a semantic chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SemanticStyle {
    /// A high-emphasis semantic fill.
    Solid,
    /// A low-emphasis semantic fill.
    Soft,
    /// Semantic content and border on the surrounding surface.
    Outline,
}

/// A chip style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A neutral chip suited to filter toggles and tags.
    #[default]
    Neutral,
    /// A bordered chip without a resting fill when unselected.
    Outline,
    /// A chip carrying explicit semantic intent and treatment.
    Semantic {
        intent: Intent,
        style: SemanticStyle,
    },
}

/// The corner treatment of a chip.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// Fully rounded ends suited to filter chips and tags.
    #[default]
    Pill,
    /// Compact rounding suited to denser lists and toolbars.
    Rounded,
}

/// The text size, icon size, and padding of a chip.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// The label text size in logical pixels.
    pub fn text_size(self) -> Pixels {
        match self {
            Self::Small => text::Size::Label.px(text::Scale::Small),
            Self::Medium => text::Size::Label.into(),
            Self::Large => text::Size::Body.into(),
        }
    }

    /// The padding between the content and the chip edge.
    pub fn padding(self) -> Padding {
        match self {
            Self::Small => Padding::from([2.0, 8.0]),
            Self::Medium => Padding::from([4.0, 10.0]),
            Self::Large => Padding::from([6.0, 12.0]),
        }
    }

    /// The leading icon size in logical pixels.
    pub fn icon_size(self) -> f32 {
        match self {
            Self::Small => 12.0,
            Self::Medium => 14.0,
            Self::Large => 16.0,
        }
    }

    /// The remove button hit target diameter in logical pixels.
    pub fn remove_button_size(self) -> f32 {
        match self {
            Self::Small => 16.0,
            Self::Medium => 18.0,
            Self::Large => 20.0,
        }
    }

    /// The remove `×` glyph size in logical pixels.
    pub fn remove_icon_size(self) -> f32 {
        match self {
            Self::Small => 10.0,
            Self::Medium => 12.0,
            Self::Large => 14.0,
        }
    }

    /// The gap between the leading icon, label, and remove button.
    pub fn gap(self) -> f32 {
        match self {
            Self::Small => spacing::XS,
            Self::Medium => 6.0,
            Self::Large => spacing::SM,
        }
    }
}

/// The style of a chip.
pub enum Class<'a> {
    /// A pre-defined [`Variant`].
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

/// Returns the style for a chip variant, status, and shape.
pub fn appearance(theme: &Theme, status: Status, variant: Variant, shape: Shape) -> Style {
    let colors = theme.colors();
    let app = theme.appearance();
    let radius = match shape {
        Shape::Pill => app.radius.full,
        Shape::Rounded => app.radius.sm,
    };

    let remove_hover = Some(Background::Color(colors.interaction.hover.into()));
    let remove_pressed = Some(Background::Color(colors.interaction.pressed.into()));

    if let Status::Disabled { .. } = status {
        let disabled_color: Color = colors.content.disabled.into();
        return Style {
            background: None,
            text_color: disabled_color,
            icon_color: disabled_color,
            border: Border {
                color: colors.borders.subtle.into(),
                width: app.border.hairline,
                radius: radius.into(),
            },
            remove_hover_background: None,
            remove_pressed_background: None,
        };
    }

    let is_selected = matches!(
        status,
        Status::Active { is_selected: true }
            | Status::Hovered { is_selected: true }
            | Status::Pressed { is_selected: true }
    );

    match variant {
        Variant::Neutral => {
            if is_selected {
                let semantic = colors.accent;
                let pair = pair(semantic.soft, status);
                filled_style(
                    pair,
                    Some((semantic.border, app.border.control)),
                    radius,
                    remove_hover,
                    remove_pressed,
                )
            } else {
                let background = match status {
                    Status::Active { .. } | Status::Disabled { .. } => {
                        theme.surface(Surface::Raised)
                    }
                    Status::Hovered { .. } => {
                        theme.interaction_on(Surface::Raised, Interaction::Hover)
                    }
                    Status::Pressed { .. } => {
                        theme.interaction_on(Surface::Raised, Interaction::Pressed)
                    }
                };
                Style {
                    background: Some(Background::Color(background.into())),
                    text_color: colors.content.primary.into(),
                    icon_color: colors.content.secondary.into(),
                    border: Border {
                        color: colors.borders.standard.into(),
                        width: app.border.hairline,
                        radius: radius.into(),
                    },
                    remove_hover_background: remove_hover,
                    remove_pressed_background: remove_pressed,
                }
            }
        }
        Variant::Outline => {
            if is_selected {
                let semantic = colors.accent;
                let pair = pair(semantic.soft, status);
                filled_style(
                    pair,
                    Some((semantic.border, app.border.control)),
                    radius,
                    remove_hover,
                    remove_pressed,
                )
            } else {
                let background = match status {
                    Status::Active { .. } | Status::Disabled { .. } => None,
                    Status::Hovered { .. } => {
                        Some(Background::Color(colors.interaction.hover.into()))
                    }
                    Status::Pressed { .. } => {
                        Some(Background::Color(colors.interaction.pressed.into()))
                    }
                };
                Style {
                    background,
                    text_color: colors.content.primary.into(),
                    icon_color: colors.content.secondary.into(),
                    border: Border {
                        color: colors.borders.strong.into(),
                        width: app.border.hairline,
                        radius: radius.into(),
                    },
                    remove_hover_background: remove_hover,
                    remove_pressed_background: remove_pressed,
                }
            }
        }
        Variant::Semantic { intent, style } => {
            let semantic = colors.semantic(intent);
            match style {
                SemanticStyle::Solid => {
                    let pair = pair(semantic.solid, status);
                    let border = is_selected.then_some((semantic.border, app.border.control));
                    filled_style(pair, border, radius, remove_hover, remove_pressed)
                }
                SemanticStyle::Soft => {
                    if is_selected {
                        let pair = pair(semantic.solid, status);
                        filled_style(pair, None, radius, remove_hover, remove_pressed)
                    } else {
                        let pair = pair(semantic.soft, status);
                        filled_style(pair, None, radius, remove_hover, remove_pressed)
                    }
                }
                SemanticStyle::Outline => {
                    if is_selected {
                        let pair = pair(semantic.soft, status);
                        filled_style(
                            pair,
                            Some((semantic.border, app.border.control)),
                            radius,
                            remove_hover,
                            remove_pressed,
                        )
                    } else {
                        let background = match status {
                            Status::Active { .. } | Status::Disabled { .. } => None,
                            Status::Hovered { .. } => {
                                Some(Background::Color(colors.interaction.hover.into()))
                            }
                            Status::Pressed { .. } => {
                                Some(Background::Color(colors.interaction.pressed.into()))
                            }
                        };
                        Style {
                            background,
                            text_color: semantic.foreground.into(),
                            icon_color: semantic.foreground.into(),
                            border: Border {
                                color: semantic.border.into(),
                                width: app.border.hairline,
                                radius: radius.into(),
                            },
                            remove_hover_background: remove_hover,
                            remove_pressed_background: remove_pressed,
                        }
                    }
                }
            }
        }
    }
}

fn filled_style(
    pair: Pair,
    border: Option<(crate::Color, f32)>,
    radius: f32,
    remove_hover_background: Option<Background>,
    remove_pressed_background: Option<Background>,
) -> Style {
    let (border_color, border_width) = border
        .map_or((Color::TRANSPARENT, 0.0), |(color, width)| {
            (color.into(), width)
        });
    let text_color: Color = pair.text.into();

    Style {
        background: Some(Background::Color(pair.color.into())),
        text_color,
        icon_color: text_color,
        border: Border {
            color: border_color,
            width: border_width,
            radius: radius.into(),
        },
        remove_hover_background,
        remove_pressed_background,
    }
}

fn pair(fill: Fill, status: Status) -> Pair {
    match status {
        Status::Active { .. } | Status::Disabled { .. } => fill.active,
        Status::Hovered { .. } => fill.hovered,
        Status::Pressed { .. } => fill.pressed,
    }
}

struct State<P: core_text::Paragraph> {
    paragraph: Plain<P>,
    icon_bounds: Option<Rectangle>,
    text_bounds: Rectangle,
    remove_bounds: Option<Rectangle>,
    body_pressed: bool,
    remove_pressed: bool,
    body_hovered: bool,
    remove_hovered: bool,
}

impl<P: core_text::Paragraph> Default for State<P> {
    fn default() -> Self {
        Self {
            paragraph: Plain::default(),
            icon_bounds: None,
            text_bounds: Rectangle::default(),
            remove_bounds: None,
            body_pressed: false,
            remove_pressed: false,
            body_hovered: false,
            remove_hovered: false,
        }
    }
}

impl<Message, Renderer> widget::Meta for Chip<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: core_text::Renderer + svg::Renderer,
{
}

impl<'a, Message, Renderer> Widget<Message, Theme, Renderer> for Chip<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph>::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        if let Some(Leading::Widget(child)) = &mut self.leading {
            tree.diff_children(&mut [child]);
        } else {
            tree.children.clear();
        }
    }

    fn size(&self) -> LayoutSize<Length> {
        LayoutSize {
            width: self.width,
            height: Length::Shrink,
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let limits = limits.width(self.width);
        let padding = self.effective_padding();
        let gap = self.size.gap();

        let has_remove = self.on_remove.is_some();
        let icon_size = self.size.icon_size();
        let remove_size = self.size.remove_button_size();
        let trailing_width = if has_remove { remove_size + gap } else { 0.0 };

        let leading_svg = self.leading_svg().is_some();
        let leading_size = if let Some(Leading::Widget(child)) = &mut self.leading {
            if tree.children.is_empty() {
                tree.children.push(Tree::new(child));
            }
            let max_child_width = if limits.max.width.is_finite() {
                (limits.max.width - padding.x() - trailing_width).max(0.0)
            } else {
                f32::INFINITY
            };
            let child_limits = layout::Limits::new(
                LayoutSize::ZERO,
                LayoutSize::new(max_child_width, f32::INFINITY),
            );
            child.layout(&mut tree.children[0], renderer, &child_limits);
            Some(tree.children[0].size)
        } else if leading_svg {
            Some(LayoutSize::new(icon_size, icon_size))
        } else {
            None
        };

        let leading_width = leading_size.map_or(0.0, |size| size.width + gap);

        let text_max_width = if limits.max.width.is_finite() {
            (limits.max.width - padding.x() - leading_width - trailing_width).max(0.0)
        } else {
            f32::INFINITY
        };

        let text_limits = layout::Limits::new(
            LayoutSize::ZERO,
            LayoutSize::new(text_max_width, f32::INFINITY),
        );

        let text_size = widget::text::layout(
            &mut state.paragraph,
            renderer,
            &text_limits,
            self.label.as_ref(),
            widget::text::Format {
                width: Length::Shrink,
                height: Length::Shrink,
                line_height: None,
                size: Some(self.size.text_size()),
                font: self.font,
                align_x: core_text::Alignment::Default,
                align_y: alignment::Vertical::Top,
                shaping: core_text::Shaping::Auto,
                wrapping: core_text::Wrapping::None,
                ellipsis: core_text::Ellipsis::End,
            },
        );

        let mut inner_height = text_size.height;
        if let Some(size) = leading_size {
            inner_height = inner_height.max(size.height);
        }
        if has_remove {
            inner_height = inner_height.max(remove_size);
        }

        let natural_width = padding.x() + leading_width + text_size.width + trailing_width;
        let total_height = padding.y() + inner_height;
        let final_size = limits.resolve(
            self.width,
            Length::Shrink,
            LayoutSize::new(natural_width, total_height),
        );

        let content_width = leading_width + text_size.width + trailing_width;
        let extra_x = ((final_size.width - padding.x() - content_width) * 0.5).max(0.0);
        let mut x = padding.left + extra_x;

        state.icon_bounds = if let Some(size) = leading_size {
            let y = (final_size.height - size.height) * 0.5;
            if matches!(self.leading, Some(Leading::Widget(_))) {
                tree.children[0].translation = Vector::new(x, y);
                x += size.width + gap;
                None
            } else {
                let bounds = Rectangle {
                    x,
                    y,
                    width: size.width,
                    height: size.height,
                };
                x += size.width + gap;
                Some(bounds)
            }
        } else {
            None
        };

        let available_text_width = (final_size.width - padding.right - trailing_width - x).max(0.0);
        state.text_bounds = Rectangle {
            x,
            y: (final_size.height - text_size.height) * 0.5,
            width: text_size.width.min(available_text_width),
            height: text_size.height,
        };
        x += state.text_bounds.width;

        state.remove_bounds = if has_remove {
            x += gap;
            Some(Rectangle {
                x,
                y: (final_size.height - remove_size) * 0.5,
                width: remove_size,
                height: remove_size,
            })
        } else {
            None
        };

        tree.size = final_size;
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
        let bounds = layout.bounds();

        if !self.disabled
            && let Some(Leading::Widget(child)) = &mut self.leading
            && let Some(child_tree) = tree.children.first_mut()
        {
            let child_layout =
                Layout::new(child_tree.size).move_to(bounds.position() + child_tree.translation);
            child.update(
                child_tree,
                event,
                child_layout,
                cursor,
                renderer,
                shell,
                viewport,
            );
        }

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if self.disabled {
            state.body_pressed = false;
            state.remove_pressed = false;
            state.body_hovered = false;
            state.remove_hovered = false;
            return;
        }

        let remove_bounds = state.remove_bounds.map(|rel| Rectangle {
            x: bounds.x + rel.x,
            y: bounds.y + rel.y,
            ..rel
        });

        let remove_interactive = self.remove_interactive();
        let body_interactive = self.body_interactive();

        let over_remove = remove_interactive && remove_bounds.is_some_and(|r| cursor.is_over(r));
        let over_body = body_interactive && cursor.is_over(bounds) && !over_remove;

        if state.body_hovered != over_body || state.remove_hovered != over_remove {
            state.body_hovered = over_body;
            state.remove_hovered = over_remove;
            shell.request_redraw();
        }

        if shell.is_event_captured() {
            return;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if over_remove {
                    state.remove_pressed = true;
                    shell.capture_event();
                    shell.request_redraw();
                } else if over_body {
                    state.body_pressed = true;
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if state.remove_pressed {
                    state.remove_pressed = false;
                    if over_remove && let Some(message) = self.on_remove.clone() {
                        shell.publish(message);
                    }
                    shell.capture_event();
                    shell.request_redraw();
                } else if state.body_pressed {
                    state.body_pressed = false;
                    if over_body && let Some(message) = self.on_press.clone() {
                        shell.publish(message);
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. })
                if state.body_pressed || state.remove_pressed =>
            {
                state.body_pressed = false;
                state.remove_pressed = false;
                shell.request_redraw();
            }
            _ => {}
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
        if self.disabled {
            return mouse::Interaction::None;
        }

        let bounds = layout.bounds();
        if !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }

        if let Some(Leading::Widget(child)) = &self.leading
            && let Some(child_tree) = tree.children.first()
        {
            let child_layout =
                Layout::new(child_tree.size).move_to(bounds.position() + child_tree.translation);
            let interaction =
                child.mouse_interaction(child_tree, child_layout, cursor, viewport, renderer);
            if interaction != mouse::Interaction::None {
                return interaction;
            }
        }

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let over_remove = state.remove_bounds.is_some_and(|rel| {
            cursor.is_over(Rectangle {
                x: bounds.x + rel.x,
                y: bounds.y + rel.y,
                ..rel
            })
        });

        if (over_remove && self.remove_interactive()) || (!over_remove && self.body_interactive()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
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
        let remove_bounds = state.remove_bounds.map(|rel| Rectangle {
            x: bounds.x + rel.x,
            y: bounds.y + rel.y,
            ..rel
        });

        let over_remove =
            self.remove_interactive() && remove_bounds.is_some_and(|r| cursor.is_over(r));
        let over_body = self.body_interactive() && cursor.is_over(bounds) && !over_remove;

        let status = if self.disabled {
            Status::Disabled {
                is_selected: self.selected,
            }
        } else if state.body_pressed && self.body_interactive() {
            Status::Pressed {
                is_selected: self.selected,
            }
        } else if over_body {
            Status::Hovered {
                is_selected: self.selected,
            }
        } else {
            Status::Active {
                is_selected: self.selected,
            }
        };

        let style = self.resolve_style(theme, status);

        if style.background.is_some() || style.border.width > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: style.border,
                    snap: true,
                    ..renderer::Quad::default()
                },
                style
                    .background
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        if let Some(Leading::Widget(child)) = &self.leading
            && let Some(child_tree) = tree.children.first()
        {
            let child_layout =
                Layout::new(child_tree.size).move_to(bounds.position() + child_tree.translation);
            let child_defaults = renderer::Style {
                text_color: style.icon_color,
            };
            child.draw(
                child_tree,
                renderer,
                theme,
                &child_defaults,
                child_layout,
                cursor,
                viewport,
            );
        } else if let (Some(icon_rel), Some(handle)) = (state.icon_bounds, self.leading_svg()) {
            let icon_bounds = Rectangle {
                x: bounds.x + icon_rel.x,
                y: bounds.y + icon_rel.y,
                ..icon_rel
            };
            renderer.draw_svg(
                svg::Svg::new(handle).color(style.icon_color),
                icon_bounds,
                *viewport,
            );
        }

        let text_bounds = Rectangle {
            x: bounds.x + state.text_bounds.x,
            y: bounds.y + state.text_bounds.y,
            ..state.text_bounds
        };
        widget::text::draw(
            renderer,
            defaults,
            text_bounds,
            state.paragraph.raw(),
            widget::text::Style {
                color: Some(style.text_color),
                selection: None,
            },
            theme.colors().interaction.text_selection.into(),
            viewport,
        );

        if let Some(remove_bounds) = remove_bounds {
            let remove_bg = if self.disabled {
                None
            } else if state.remove_pressed {
                style.remove_pressed_background
            } else if over_remove {
                style.remove_hover_background
            } else {
                None
            };

            if let Some(background) = remove_bg {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: remove_bounds,
                        border: Border {
                            radius: theme.appearance().radius.full.into(),
                            ..Border::default()
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    background,
                );
            }

            let icon_size = self.size.remove_icon_size();
            let offset = (remove_bounds.width - icon_size) * 0.5;
            let icon_bounds = Rectangle {
                x: remove_bounds.x + offset,
                y: remove_bounds.y + offset,
                width: icon_size,
                height: icon_size,
            };

            renderer.draw_svg(
                svg::Svg::new(icon::close()).color(style.icon_color),
                icon_bounds,
                *viewport,
            );
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(Leading::Widget(child)) = &mut self.leading
            && let Some(child_tree) = tree.children.first_mut()
        {
            let child_layout = Layout::new(child_tree.size)
                .move_to(layout.bounds().position() + child_tree.translation);
            child.operate(child_tree, child_layout, viewport, renderer, operation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_selected_uses_accent_soft() {
        let theme = Theme::default_dark();
        let style = appearance(
            &theme,
            Status::Active { is_selected: true },
            Variant::Neutral,
            Shape::Pill,
        );
        let pair = theme.colors().accent.soft.active;

        assert_eq!(style.background, Some(Background::Color(pair.color.into())));
        assert_eq!(style.text_color, Color::from(pair.text));
        assert_eq!(
            style.border.color,
            Color::from(theme.colors().accent.border)
        );
    }

    #[test]
    fn disabled_uses_disabled_content_and_no_fill() {
        let theme = Theme::default_dark();
        let style = appearance(
            &theme,
            Status::Disabled { is_selected: true },
            Variant::Semantic {
                intent: Intent::Success,
                style: SemanticStyle::Solid,
            },
            Shape::Pill,
        );

        assert_eq!(style.background, None);
        assert_eq!(
            style.text_color,
            Color::from(theme.colors().content.disabled)
        );
        assert_eq!(style.remove_hover_background, None);
    }

    #[test]
    fn pill_uses_full_radius_and_rounded_uses_sm() {
        let theme = Theme::default_dark();
        let pill = appearance(
            &theme,
            Status::Active { is_selected: false },
            Variant::Neutral,
            Shape::Pill,
        );
        let rounded = appearance(
            &theme,
            Status::Active { is_selected: false },
            Variant::Neutral,
            Shape::Rounded,
        );

        assert_eq!(pill.border.radius, theme.appearance().radius.full.into());
        assert_eq!(rounded.border.radius, theme.appearance().radius.sm.into());
    }
}
