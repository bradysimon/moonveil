//! Joined button groups for related actions, toggle toolbars, and split buttons.
//!
//! Use [`SegmentedControl`](super::SegmentedControl) for mutually exclusive
//! mode or setting switches with a sliding active thumb.
//! Use [`ButtonGroup`] for joined action toolbars (for example `Bold / Italic / Underline`,
//! `-` `100%` `+`, or split primary actions like `Deploy | ▾`) with a single
//! shared outer border, crisp internal dividers, and outer-only corner radii.

use std::borrow::Cow;
use std::marker::PhantomData;

use crate::{
    Element, Theme, spacing,
    token::{Fill, Interaction, Semantic, Surface},
    widget::{
        button::SemanticStyle,
        text::{self, IntoFragment},
    },
};
use iced_core::{
    Background, Border, Color, Event, Font, Layout, Length, Padding, Pixels, Rectangle, Shell,
    Size as LayoutSize, Vector, Widget, alignment, border, layout, mouse, overlay, renderer, svg,
    text::{self as core_text, paragraph::Plain},
    touch,
    widget::{self, Tree, tree},
};

pub use crate::token::Intent;

/// Creates a [`ButtonGroup`] from an iterator of [`Item`]s.
pub fn button_group<'a, Message, Renderer>(
    items: impl IntoIterator<Item = Item<'a, Message, Renderer>>,
) -> ButtonGroup<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    ButtonGroup::new(items)
}

/// Creates a labeled [`Item`] for use inside a [`ButtonGroup`].
pub fn item<'a, Message, Renderer>(label: impl IntoFragment<'a>) -> Item<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    Item::new(label)
}

/// An icon or custom widget used on the leading or trailing edge of an [`Item`].
/// SVGs will be automatically sized and tinted appropriately based on the context.
enum Slot<'a, Message, Renderer> {
    Svg(svg::Handle),
    Widget(Element<'a, Message, Renderer>),
}

/// A single button or static segment within a [`ButtonGroup`].
pub struct Item<'a, Message, Renderer = iced_widget::Renderer> {
    label: Option<Cow<'a, str>>,
    leading: Option<Slot<'a, Message, Renderer>>,
    trailing: Option<Slot<'a, Message, Renderer>>,
    on_press: Option<Message>,
    active: bool,
    disabled: bool,
}

impl<'a, Message, Renderer> Item<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    /// Creates a labeled item.
    ///
    /// Without [`Item::on_press`] (and when not [`Item::disabled`]), the item
    /// renders as a non-interactive static readout (such as a `100%` zoom
    /// indicator between `-` and `+` buttons).
    pub fn new(label: impl IntoFragment<'a>) -> Self {
        Self {
            label: Some(label.into_fragment()),
            leading: None,
            trailing: None,
            on_press: None,
            active: false,
            disabled: false,
        }
    }

    /// Creates an icon-only item.
    ///
    /// The SVG icon is automatically sized to [`Size::icon_size`] and tinted
    /// to match the item's state color.
    pub fn icon_only(icon: svg::Handle) -> Self {
        Self {
            label: None,
            leading: Some(Slot::Svg(icon)),
            trailing: None,
            on_press: None,
            active: false,
            disabled: false,
        }
    }

    /// Creates an item containing a custom widget.
    pub fn custom(content: impl iced_core::Widget<Message, Theme, Renderer> + 'a) -> Self {
        Self {
            label: None,
            leading: Some(Slot::Widget(content._boxed())),
            trailing: None,
            on_press: None,
            active: false,
            disabled: false,
        }
    }

    /// Sets a leading SVG icon rendered before the label.
    ///
    /// Automatically scales to [`Size::icon_size`] and tints to match the
    /// item's icon color without boxing a child widget.
    #[must_use]
    pub fn icon(mut self, handle: svg::Handle) -> Self {
        self.leading = Some(Slot::Svg(handle));
        self
    }

    /// Sets a leading widget rendered before the label.
    #[must_use]
    pub fn leading(
        mut self,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        self.leading = Some(Slot::Widget(content._boxed()));
        self
    }

    /// Sets a trailing SVG icon rendered after the label.
    #[must_use]
    pub fn trailing_icon(mut self, handle: svg::Handle) -> Self {
        self.trailing = Some(Slot::Svg(handle));
        self
    }

    /// Sets a trailing widget rendered after the label.
    #[must_use]
    pub fn trailing(
        mut self,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        self.trailing = Some(Slot::Widget(content._boxed()));
        self
    }

    /// Sets the message emitted when this item is pressed.
    #[must_use]
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Sets the message emitted when this item is pressed, or leaves it
    /// non-interactive if `None`.
    #[must_use]
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    /// Sets whether this item is in its active (toggled-on) state.
    #[must_use]
    pub fn active(mut self, is_active: bool) -> Self {
        self.active = is_active;
        self
    }

    /// Disables this individual item and renders it in its disabled state.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The layout axis of a [`ButtonGroup`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Orientation {
    /// Joins buttons side by side with vertical dividers.
    #[default]
    Horizontal,
    /// Stacks buttons vertically with horizontal dividers.
    Vertical,
}

/// How a [`ButtonGroup`] determines its overall width and distributes space
/// across items.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Width {
    /// Shrinks to fit, sizing each item to its own content.
    #[default]
    Fit,
    /// Shrinks to fit, giving every item the width of the widest item.
    Equal,
    /// Fills the available horizontal space, dividing it equally across items
    /// (or stretching all items to full width when [`Orientation::Vertical`]).
    Fill,
    /// Uses an explicit width in logical pixels.
    Fixed(f32),
}

impl From<Pixels> for Width {
    fn from(width: Pixels) -> Self {
        Self::Fixed(width.0)
    }
}

impl From<f32> for Width {
    fn from(width: f32) -> Self {
        Self::Fixed(width)
    }
}

impl From<u32> for Width {
    fn from(width: u32) -> Self {
        Self::Fixed(width as f32)
    }
}

/// A joined group of related action buttons, toggle buttons, or static readouts.
pub struct ButtonGroup<'a, Message, Renderer = iced_widget::Renderer>
where
    Renderer: core_text::Renderer + svg::Renderer,
{
    items: Vec<Item<'a, Message, Renderer>>,
    orientation: Orientation,
    class: Class<'a>,
    size: Size,
    shape: Shape,
    width: Width,
    disabled: bool,
    font: Option<Font>,
    renderer: PhantomData<fn() -> Renderer>,
}

impl<'a, Message, Renderer> ButtonGroup<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    /// Creates a new [`ButtonGroup`] from the given items.
    pub fn new(items: impl IntoIterator<Item = Item<'a, Message, Renderer>>) -> Self {
        Self {
            items: items.into_iter().collect(),
            orientation: Orientation::default(),
            class: Class::default(),
            size: Size::default(),
            shape: Shape::default(),
            width: Width::default(),
            disabled: false,
            font: None,
            renderer: PhantomData,
        }
    }

    /// Sets the layout orientation of the button group.
    #[must_use]
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Sets the style class of the button group.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// Sets a custom style closure for the button group.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the text size, icon size, and padding of the button group.
    #[must_use]
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Sets the corner treatment of the button group.
    #[must_use]
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets how the group sizes itself and distributes width across items.
    #[must_use]
    pub fn width(mut self, width: impl Into<Width>) -> Self {
        self.width = width.into();
        self
    }

    /// Disables every item in the button group.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the font used for item labels.
    #[must_use]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    fn is_item_disabled(&self, index: usize) -> bool {
        self.disabled || self.items.get(index).is_some_and(|item| item.disabled)
    }

    fn is_item_interactive(&self, index: usize) -> bool {
        !self.is_item_disabled(index)
            && self
                .items
                .get(index)
                .is_some_and(|item| item.on_press.is_some())
    }

    fn is_item_static(&self, index: usize) -> bool {
        !self.is_item_disabled(index)
            && self
                .items
                .get(index)
                .is_some_and(|item| item.on_press.is_none())
    }

    fn item_status(
        &self,
        index: usize,
        hovered_index: Option<usize>,
        pressed_index: Option<usize>,
    ) -> Status {
        let is_toggled = self.items.get(index).is_some_and(|item| item.active);
        if self.is_item_disabled(index) {
            Status::Disabled { is_toggled }
        } else if self.is_item_static(index) {
            Status::Static
        } else if hovered_index == Some(index) {
            if pressed_index == Some(index) {
                Status::Pressed { is_toggled }
            } else {
                Status::Hovered { is_toggled }
            }
        } else {
            Status::Active { is_toggled }
        }
    }

    fn resolve_style(&self, theme: &Theme, status: Status) -> Style {
        match &self.class {
            Class::Variant(variant) => appearance(theme, status, *variant, self.shape, self.size),
            Class::Custom(style_fn) => style_fn(theme, status),
        }
    }
}

/// A built-in [`ButtonGroup`] visual style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A raised neutral group with a standard border and shared dividers.
    #[default]
    Secondary,
    /// A high-emphasis accent-filled group (such as a split primary action).
    Primary,
    /// A bordered group with a transparent resting surface and shared dividers.
    Outline,
    /// A borderless group with subtle inset dividers and hover/active fills.
    Ghost,
    /// A group carrying explicit semantic intent and visual treatment.
    Semantic {
        intent: Intent,
        style: SemanticStyle,
    },
}

/// The corner treatment of a [`ButtonGroup`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// Standard rounding scaled to the control size.
    #[default]
    Rounded,
    /// Fully rounded outer ends.
    Pill,
}

/// The text size, icon size, and padding of a [`ButtonGroup`].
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
            Self::Small => text::Size::Body.sm().into(),
            Self::Medium => text::Size::Body.md().into(),
            Self::Large => text::Size::Body.lg().into(),
        }
    }

    /// The icon size in logical pixels.
    pub fn icon_size(self) -> f32 {
        match self {
            Self::Small => 13.0,
            Self::Medium => 15.0,
            Self::Large => 17.0,
        }
    }

    /// The per-item padding of the button group.
    pub fn padding(self) -> Padding {
        match self {
            Self::Small => Padding::from([4.0, 8.0]),
            Self::Medium => Padding::from([6.0, 12.0]),
            Self::Large => Padding::from([8.0, 16.0]),
        }
    }

    /// The horizontal gap between an item's icon and label.
    pub fn gap(self) -> f32 {
        match self {
            Self::Small => spacing::XXS,
            Self::Medium | Self::Large => spacing::XS,
        }
    }

    fn control_radius(self, theme: &Theme, shape: Shape) -> f32 {
        let radius = &theme.appearance().radius;
        match shape {
            Shape::Pill => radius.full,
            Shape::Rounded => match self {
                Self::Small => radius.xs,
                Self::Medium => radius.sm,
                Self::Large => radius.md,
            },
        }
    }
}

/// The interaction status of an [`Item`] within a [`ButtonGroup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The item is idle and can be pressed.
    Active {
        /// Whether the item is toggled on.
        is_toggled: bool,
    },
    /// The pointer is hovering over the item.
    Hovered {
        /// Whether the item is toggled on.
        is_toggled: bool,
    },
    /// The item is currently being pressed.
    Pressed {
        /// Whether the item is toggled on.
        is_toggled: bool,
    },
    /// The item is disabled and cannot be interacted with.
    Disabled {
        /// Whether the item is toggled on.
        is_toggled: bool,
    },
    /// The item is a non-interactive static readout.
    Static,
}

/// The visual appearance of a [`ButtonGroup`] and its items.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The resting background of the outer group container.
    pub background: Option<Background>,
    /// The outer border and corner radius of the group.
    pub border: Border,
    /// The corner radius used for inner item fills at outer ends.
    pub inner_radius: border::Radius,
    /// Color of internal dividers between adjacent items.
    pub divider_color: Color,
    /// Whether dividers span the full inner cross-axis (`true`) or are inset (`false`).
    pub full_span_dividers: bool,
    /// Optional fill drawn behind the item for its current [`Status`].
    pub item_background: Option<Background>,
    /// Text color of the item for its current [`Status`].
    pub text_color: Color,
    /// Icon color of the item for its current [`Status`].
    pub icon_color: Color,
}

/// A custom button group style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A variant or custom style function.
pub enum Class<'a> {
    /// A built-in button group variant.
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

/// Returns the style for a button group status, variant, shape, and size.
pub fn appearance(
    theme: &Theme,
    status: Status,
    variant: Variant,
    shape: Shape,
    size: Size,
) -> Style {
    let colors = theme.colors();
    let outer_radius = size.control_radius(theme, shape);

    match variant {
        Variant::Secondary => surface_appearance(
            theme,
            status,
            shape,
            outer_radius,
            SurfacePalette {
                background: Some(theme.surface(Surface::Raised)),
                border: Some((colors.borders.standard, colors.borders.standard)),
                active_fill: colors.accent.soft,
                hover: theme.interaction_on(Surface::Raised, Interaction::Hover),
                pressed: theme.interaction_on(Surface::Raised, Interaction::Pressed),
                idle_text: colors.content.primary,
                hovered_text: colors.content.primary,
                static_text: colors.content.secondary,
            },
        ),
        Variant::Primary => {
            let semantic = colors.accent;
            filled_appearance(
                theme,
                status,
                semantic.solid,
                semantic.border,
                false,
                shape,
                outer_radius,
            )
        }
        Variant::Outline => surface_appearance(
            theme,
            status,
            shape,
            outer_radius,
            SurfacePalette {
                background: None,
                border: Some((colors.borders.strong, colors.borders.standard)),
                active_fill: colors.accent.soft,
                hover: colors.interaction.hover,
                pressed: colors.interaction.pressed,
                idle_text: colors.content.primary,
                hovered_text: colors.content.primary,
                static_text: colors.content.secondary,
            },
        ),
        Variant::Ghost => surface_appearance(
            theme,
            status,
            shape,
            outer_radius,
            SurfacePalette {
                background: None,
                border: None,
                active_fill: colors.accent.soft,
                hover: colors.interaction.hover,
                pressed: colors.interaction.pressed,
                idle_text: colors.content.secondary,
                hovered_text: colors.content.primary,
                static_text: colors.content.muted,
            },
        ),
        Variant::Semantic { intent, style } => {
            let sem = semantic(theme, intent);
            match style {
                SemanticStyle::Solid | SemanticStyle::Soft => filled_appearance(
                    theme,
                    status,
                    if style == SemanticStyle::Soft {
                        sem.soft
                    } else {
                        sem.solid
                    },
                    sem.border,
                    style == SemanticStyle::Soft,
                    shape,
                    outer_radius,
                ),
                SemanticStyle::Outline | SemanticStyle::Ghost => surface_appearance(
                    theme,
                    status,
                    shape,
                    outer_radius,
                    SurfacePalette {
                        background: None,
                        border: (style == SemanticStyle::Outline)
                            .then_some((sem.border, sem.border)),
                        active_fill: sem.soft,
                        hover: colors.interaction.hover,
                        pressed: colors.interaction.pressed,
                        idle_text: sem.foreground,
                        hovered_text: sem.foreground,
                        static_text: sem.foreground,
                    },
                ),
            }
        }
    }
}

struct SurfacePalette {
    background: Option<crate::Color>,
    border: Option<(crate::Color, crate::Color)>,
    active_fill: Fill,
    hover: crate::Color,
    pressed: crate::Color,
    idle_text: crate::Color,
    hovered_text: crate::Color,
    static_text: crate::Color,
}

fn surface_appearance(
    theme: &Theme,
    status: Status,
    shape: Shape,
    outer_radius: f32,
    palette: SurfacePalette,
) -> Style {
    let colors = theme.colors();
    let border_width = theme.appearance().border.control;
    let (border, inner_radius, divider_color, full_span_dividers) = match palette.border {
        Some((outer, divider)) => (
            Border {
                color: outer.into(),
                width: border_width,
                radius: outer_radius.into(),
            },
            inner_corner_radius(theme, shape, outer_radius, border_width),
            divider.into(),
            true,
        ),
        None => (
            Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: outer_radius.into(),
            },
            outer_radius,
            colors.borders.subtle.into(),
            false,
        ),
    };

    let (item_background, foreground): (Option<Background>, Color) = match status {
        Status::Disabled { is_toggled } => (
            is_toggled.then(|| Background::Color(palette.active_fill.active.color.into())),
            colors.content.disabled.into(),
        ),
        Status::Static => (None, palette.static_text.into()),
        Status::Active { is_toggled: true } => (
            Some(Background::Color(palette.active_fill.active.color.into())),
            palette.active_fill.active.text.into(),
        ),
        Status::Hovered { is_toggled: true } => (
            Some(Background::Color(palette.active_fill.hovered.color.into())),
            palette.active_fill.hovered.text.into(),
        ),
        Status::Pressed { is_toggled: true } => (
            Some(Background::Color(palette.active_fill.pressed.color.into())),
            palette.active_fill.pressed.text.into(),
        ),
        Status::Active { is_toggled: false } => (None, palette.idle_text.into()),
        Status::Hovered { is_toggled: false } => (
            Some(Background::Color(palette.hover.into())),
            palette.hovered_text.into(),
        ),
        Status::Pressed { is_toggled: false } => (
            Some(Background::Color(palette.pressed.into())),
            palette.hovered_text.into(),
        ),
    };

    Style {
        background: palette
            .background
            .map(|color| Background::Color(color.into())),
        border,
        inner_radius: inner_radius.into(),
        divider_color,
        full_span_dividers,
        item_background,
        text_color: foreground,
        icon_color: foreground,
    }
}

fn semantic(theme: &Theme, intent: Intent) -> Semantic {
    match intent {
        Intent::Accent => theme.colors().accent,
        Intent::Success => theme.colors().success,
        Intent::Warning => theme.colors().warning,
        Intent::Danger => theme.colors().danger,
    }
}

fn filled_appearance(
    theme: &Theme,
    status: Status,
    fill: Fill,
    border_color: crate::Color,
    soft: bool,
    shape: Shape,
    outer_radius: f32,
) -> Style {
    let border_width = theme.appearance().border.control;
    let inner_radius = inner_corner_radius(theme, shape, outer_radius, border_width);
    let base_text: Color = fill.active.text.into();

    let (item_background, foreground): (Option<Background>, Color) = match status {
        Status::Disabled { is_toggled } => (
            is_toggled.then(|| Background::Color(fill.pressed.color.into())),
            if soft {
                theme.colors().content.disabled.into()
            } else {
                scale_alpha(base_text, 0.45)
            },
        ),
        Status::Static => (
            None,
            if soft {
                base_text
            } else {
                scale_alpha(base_text, 0.85)
            },
        ),
        Status::Active { is_toggled: true }
        | Status::Hovered { is_toggled: true }
        | Status::Pressed { is_toggled: true }
        | Status::Pressed { is_toggled: false } => (
            Some(Background::Color(fill.pressed.color.into())),
            fill.pressed.text.into(),
        ),
        Status::Hovered { is_toggled: false } => (
            Some(Background::Color(fill.hovered.color.into())),
            fill.hovered.text.into(),
        ),
        Status::Active { is_toggled: false } => (None, base_text),
    };

    Style {
        background: Some(Background::Color(fill.active.color.into())),
        border: Border {
            color: border_color.into(),
            width: border_width,
            radius: outer_radius.into(),
        },
        inner_radius: inner_radius.into(),
        divider_color: if soft {
            border_color.into()
        } else {
            scale_alpha(base_text, 0.22)
        },
        full_span_dividers: true,
        item_background,
        text_color: foreground,
        icon_color: foreground,
    }
}

fn inner_corner_radius(theme: &Theme, shape: Shape, outer_radius: f32, border_width: f32) -> f32 {
    match shape {
        Shape::Pill => theme.appearance().radius.full,
        Shape::Rounded => crate::Radii::within(outer_radius, border_width),
    }
}

fn scale_alpha(mut color: Color, factor: f32) -> Color {
    color.a *= factor.clamp(0.0, 1.0);
    color
}

struct State<P: core_text::Paragraph> {
    paragraphs: Vec<Plain<P>>,
    item_bounds: Vec<Rectangle>,
    leading_icon_bounds: Vec<Option<Rectangle>>,
    trailing_icon_bounds: Vec<Option<Rectangle>>,
    text_bounds: Vec<Option<Rectangle>>,
    hovered_index: Option<usize>,
    pressed_index: Option<usize>,
}

impl<P: core_text::Paragraph> Default for State<P> {
    fn default() -> Self {
        Self {
            paragraphs: Vec::new(),
            item_bounds: Vec::new(),
            leading_icon_bounds: Vec::new(),
            trailing_icon_bounds: Vec::new(),
            text_bounds: Vec::new(),
            hovered_index: None,
            pressed_index: None,
        }
    }
}

impl<P: core_text::Paragraph> State<P> {
    fn hit_test(&self, origin: iced_core::Point, cursor: mouse::Cursor) -> Option<usize> {
        self.item_bounds.iter().position(|rel| {
            cursor.is_over(Rectangle {
                x: origin.x + rel.x,
                y: origin.y + rel.y,
                ..*rel
            })
        })
    }
}

fn leading_tree_index(index: usize) -> usize {
    index * 2
}

fn trailing_tree_index(index: usize) -> usize {
    index * 2 + 1
}

impl<Message, Renderer> widget::Meta for ButtonGroup<'_, Message, Renderer> where
    Renderer: core_text::Renderer + svg::Renderer
{
}

impl<'a, Message, Renderer> Widget<Message, Theme, Renderer> for ButtonGroup<'a, Message, Renderer>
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

    fn size(&self) -> LayoutSize<Length> {
        let width = match self.width {
            Width::Fit | Width::Equal => Length::Shrink,
            Width::Fill => Length::Fill,
            Width::Fixed(px) => Length::Fixed(px.max(0.0)),
        };

        LayoutSize {
            width,
            height: Length::Shrink,
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.children.resize_with(self.items.len() * 2, Tree::empty);

        for (index, item) in self.items.iter_mut().enumerate() {
            let leading_idx = leading_tree_index(index);
            if let Some(Slot::Widget(child)) = &mut item.leading {
                tree.children[leading_idx].diff(child);
            } else {
                tree.children[leading_idx] = Tree::empty();
            }

            let trailing_idx = trailing_tree_index(index);
            if let Some(Slot::Widget(child)) = &mut item.trailing {
                tree.children[trailing_idx].diff(child);
            } else {
                tree.children[trailing_idx] = Tree::empty();
            }
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let count = self.items.len();

        state.paragraphs.resize_with(count, Plain::default);
        state.item_bounds.clear();
        state.leading_icon_bounds.clear();
        state.trailing_icon_bounds.clear();
        state.text_bounds.clear();

        if count == 0 {
            tree.size = LayoutSize::ZERO;
            return;
        }

        let padding = self.size.padding();
        let gap = self.size.gap();
        let icon_size = self.size.icon_size();
        let text_size = self.size.text_size();
        let outer_length = self.size().width;
        let unconstrained = layout::Limits::new(LayoutSize::ZERO, LayoutSize::INFINITE);

        let mut leading_sizes: Vec<Option<LayoutSize>> = Vec::with_capacity(count);
        let mut trailing_sizes: Vec<Option<LayoutSize>> = Vec::with_capacity(count);
        let mut natural_text_sizes: Vec<LayoutSize> = Vec::with_capacity(count);
        let mut natural_widths: Vec<f32> = Vec::with_capacity(count);
        let mut natural_heights: Vec<f32> = Vec::with_capacity(count);

        for (index, item) in self.items.iter_mut().enumerate() {
            let leading_size = match &mut item.leading {
                Some(Slot::Widget(child)) => {
                    let child_tree = &mut tree.children[leading_tree_index(index)];
                    child.layout(child_tree, renderer, &unconstrained);
                    Some(child_tree.size)
                }
                Some(Slot::Svg(_)) => Some(LayoutSize::new(icon_size, icon_size)),
                None => None,
            };

            let trailing_size = match &mut item.trailing {
                Some(Slot::Widget(child)) => {
                    let child_tree = &mut tree.children[trailing_tree_index(index)];
                    child.layout(child_tree, renderer, &unconstrained);
                    Some(child_tree.size)
                }
                Some(Slot::Svg(_)) => Some(LayoutSize::new(icon_size, icon_size)),
                None => None,
            };

            let text_bounds = if let Some(label) = item.label.as_deref() {
                widget::text::layout(
                    &mut state.paragraphs[index],
                    renderer,
                    &unconstrained,
                    label,
                    widget::text::Format {
                        width: Length::Shrink,
                        height: Length::Shrink,
                        line_height: None,
                        size: Some(text_size),
                        font: self.font,
                        align_x: core_text::Alignment::Default,
                        align_y: alignment::Vertical::Top,
                        shaping: core_text::Shaping::Auto,
                        wrapping: core_text::Wrapping::None,
                        ellipsis: core_text::Ellipsis::End,
                    },
                )
            } else {
                LayoutSize::ZERO
            };

            let has_label = item.label.is_some();
            let (content_width, content_height) = measure_content(
                leading_size,
                has_label.then_some(text_bounds),
                trailing_size,
                gap,
            );

            leading_sizes.push(leading_size);
            trailing_sizes.push(trailing_size);
            natural_text_sizes.push(text_bounds);
            natural_widths.push(padding.x() + content_width);
            natural_heights.push(padding.y() + content_height);
        }

        let max_natural_width = natural_widths.iter().copied().fold(0.0_f32, f32::max);
        let max_natural_height = natural_heights.iter().copied().fold(0.0_f32, f32::max);

        let (final_size, item_rects) = match self.orientation {
            Orientation::Horizontal => {
                let intrinsic_width = match self.width {
                    Width::Fit => natural_widths.iter().sum(),
                    Width::Equal | Width::Fill | Width::Fixed(_) => {
                        max_natural_width * count as f32
                    }
                };
                let final_size = limits.resolve(
                    outer_length,
                    Length::Shrink,
                    LayoutSize::new(intrinsic_width, max_natural_height),
                );
                let item_widths: Vec<f32> = match self.width {
                    Width::Fit => {
                        let sum: f32 = natural_widths.iter().sum();
                        if sum > 0.0 && sum > final_size.width {
                            let scale = final_size.width / sum;
                            natural_widths.iter().map(|w| w * scale).collect()
                        } else if sum < final_size.width {
                            let extra = (final_size.width - sum) / count as f32;
                            natural_widths.iter().map(|w| w + extra).collect()
                        } else {
                            natural_widths
                        }
                    }
                    Width::Equal | Width::Fill | Width::Fixed(_) => {
                        vec![final_size.width / count as f32; count]
                    }
                };

                let mut x = 0.0;
                let rects = item_widths
                    .into_iter()
                    .map(|width| {
                        let rect = Rectangle {
                            x,
                            y: 0.0,
                            width,
                            height: final_size.height,
                        };
                        x += width;
                        rect
                    })
                    .collect::<Vec<_>>();
                (final_size, rects)
            }
            Orientation::Vertical => {
                let total_height: f32 = natural_heights.iter().sum();
                let final_size = limits.resolve(
                    outer_length,
                    Length::Shrink,
                    LayoutSize::new(max_natural_width, total_height),
                );

                let mut y = 0.0;
                let rects = natural_heights
                    .into_iter()
                    .map(|height| {
                        let rect = Rectangle {
                            x: 0.0,
                            y,
                            width: final_size.width,
                            height,
                        };
                        y += height;
                        rect
                    })
                    .collect::<Vec<_>>();
                (final_size, rects)
            }
        };

        for (index, (item, item_rect)) in self.items.iter().zip(item_rects).enumerate() {
            let leading_size = leading_sizes[index];
            let trailing_size = trailing_sizes[index];
            let has_label = item.label.is_some();
            let available_inner = (item_rect.width - padding.x()).max(0.0);

            let mut reserved = 0.0;
            if let Some(size) = leading_size {
                reserved += size.width
                    + if has_label || trailing_size.is_some() {
                        gap
                    } else {
                        0.0
                    };
            }
            if let Some(size) = trailing_size {
                reserved += size.width + if has_label { gap } else { 0.0 };
            }
            let max_text_width = (available_inner - reserved).max(0.0);

            let text_size_resolved = if let Some(label) = item.label.as_deref() {
                if natural_text_sizes[index].width > max_text_width {
                    let clamped_limits = layout::Limits::new(
                        LayoutSize::ZERO,
                        LayoutSize::new(max_text_width, item_rect.height),
                    );
                    widget::text::layout(
                        &mut state.paragraphs[index],
                        renderer,
                        &clamped_limits,
                        label,
                        widget::text::Format {
                            width: Length::Shrink,
                            height: Length::Shrink,
                            line_height: None,
                            size: Some(text_size),
                            font: self.font,
                            align_x: core_text::Alignment::Default,
                            align_y: alignment::Vertical::Top,
                            shaping: core_text::Shaping::Auto,
                            wrapping: core_text::Wrapping::None,
                            ellipsis: core_text::Ellipsis::End,
                        },
                    )
                } else {
                    natural_text_sizes[index]
                }
            } else {
                LayoutSize::ZERO
            };

            let (content_width, _) = measure_content(
                leading_size,
                has_label.then_some(text_size_resolved),
                trailing_size,
                gap,
            );

            let mut cursor_x =
                item_rect.x + ((item_rect.width - content_width) * 0.5).max(padding.left);

            let leading_icon_rect = if let Some(size) = leading_size {
                let y = item_rect.y + (item_rect.height - size.height) * 0.5;
                let rect = if matches!(item.leading, Some(Slot::Widget(_))) {
                    tree.children[leading_tree_index(index)].translation = Vector::new(cursor_x, y);
                    None
                } else {
                    Some(Rectangle {
                        x: cursor_x,
                        y,
                        width: size.width,
                        height: size.height,
                    })
                };
                cursor_x += size.width;
                if has_label || trailing_size.is_some() {
                    cursor_x += gap;
                }
                rect
            } else {
                None
            };

            let text_rect = if has_label {
                let width = text_size_resolved.width.min(max_text_width);
                let rect = Rectangle {
                    x: cursor_x,
                    y: item_rect.y + (item_rect.height - text_size_resolved.height) * 0.5,
                    width,
                    height: text_size_resolved.height,
                };
                cursor_x += width;
                if trailing_size.is_some() {
                    cursor_x += gap;
                }
                Some(rect)
            } else {
                None
            };

            let trailing_icon_rect = if let Some(size) = trailing_size {
                let y = item_rect.y + (item_rect.height - size.height) * 0.5;
                if matches!(item.trailing, Some(Slot::Widget(_))) {
                    tree.children[trailing_tree_index(index)].translation =
                        Vector::new(cursor_x, y);
                    None
                } else {
                    Some(Rectangle {
                        x: cursor_x,
                        y,
                        width: size.width,
                        height: size.height,
                    })
                }
            } else {
                None
            };

            state.item_bounds.push(item_rect);
            state.leading_icon_bounds.push(leading_icon_rect);
            state.trailing_icon_bounds.push(trailing_icon_rect);
            state.text_bounds.push(text_rect);
        }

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

        for (index, item) in self.items.iter_mut().enumerate() {
            let disabled = self.disabled || item.disabled;
            if disabled {
                continue;
            }
            if let Some(Slot::Widget(child)) = &mut item.leading {
                let child_tree = &mut tree.children[leading_tree_index(index)];
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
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
            if let Some(Slot::Widget(child)) = &mut item.trailing {
                let child_tree = &mut tree.children[trailing_tree_index(index)];
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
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
        }

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if self.disabled {
            if state.hovered_index.is_some() || state.pressed_index.is_some() {
                state.hovered_index = None;
                state.pressed_index = None;
                shell.request_redraw();
            }
            return;
        }

        let hovered = state
            .hit_test(bounds.position(), cursor)
            .filter(|&index| self.is_item_interactive(index));

        if state.hovered_index != hovered {
            state.hovered_index = hovered;
            shell.request_redraw();
        }

        if shell.is_event_captured() {
            return;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(index) = hovered {
                    state.pressed_index = Some(index);
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(pressed) = state.pressed_index.take() {
                    if hovered == Some(pressed)
                        && let Some(message) = self
                            .items
                            .get(pressed)
                            .and_then(|item| item.on_press.as_ref())
                    {
                        shell.publish(message.clone());
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) if state.pressed_index.is_some() => {
                state.pressed_index = None;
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

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        if let Some(index) = state.hit_test(bounds.position(), cursor)
            && !self.is_item_disabled(index)
            && let Some(item) = self.items.get(index)
        {
            if let Some(Slot::Widget(child)) = &item.leading
                && let Some(child_tree) = tree.children.get(leading_tree_index(index))
            {
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
                let interaction =
                    child.mouse_interaction(child_tree, child_layout, cursor, viewport, renderer);
                if interaction != mouse::Interaction::None {
                    return interaction;
                }
            }
            if let Some(Slot::Widget(child)) = &item.trailing
                && let Some(child_tree) = tree.children.get(trailing_tree_index(index))
            {
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
                let interaction =
                    child.mouse_interaction(child_tree, child_layout, cursor, viewport, renderer);
                if interaction != mouse::Interaction::None {
                    return interaction;
                }
            }
            if self.is_item_interactive(index) {
                return mouse::Interaction::Pointer;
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
        if !bounds.intersects(viewport) || self.items.is_empty() {
            return;
        }

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let group_status = if self.disabled {
            Status::Disabled { is_toggled: false }
        } else {
            Status::Active { is_toggled: false }
        };
        let style = self.resolve_style(theme, group_status);
        let hovered_index = if self.disabled {
            None
        } else {
            state
                .hit_test(bounds.position(), cursor)
                .filter(|&index| self.is_item_interactive(index))
        };

        // 1. Outer group background & border.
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

        // 2. Per-item active / hover / press fills, inset inside the outer border.
        let count = self.items.len();
        for (index, item_rel) in state.item_bounds.iter().enumerate() {
            let status = self.item_status(index, hovered_index, state.pressed_index);
            let item_style = self.resolve_style(theme, status);

            if let Some(background) = item_style.item_background {
                let fill_bounds = inset_item_bounds(
                    Rectangle {
                        x: bounds.x + item_rel.x,
                        y: bounds.y + item_rel.y,
                        ..*item_rel
                    },
                    bounds,
                    style.border.width,
                    self.orientation,
                );
                let radius = item_radius(index, count, self.orientation, style.inner_radius);
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: fill_bounds,
                        border: Border {
                            radius,
                            ..Border::default()
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    background,
                );
            }
        }

        // 3. Internal dividers between adjacent items.
        let bw = style.border.width;
        for index in 1..count {
            let Some(item_rel) = state.item_bounds.get(index) else {
                continue;
            };
            let divider_bounds = match self.orientation {
                Orientation::Horizontal => {
                    let height = if style.full_span_dividers {
                        (bounds.height - bw * 2.0).max(0.0)
                    } else {
                        (bounds.height * 0.56).max(8.0)
                    };
                    let y = bounds.y + (bounds.height - height) * 0.5;
                    Rectangle {
                        x: bounds.x + item_rel.x - 0.5,
                        y,
                        width: 1.0,
                        height,
                    }
                }
                Orientation::Vertical => {
                    let width = if style.full_span_dividers {
                        (bounds.width - bw * 2.0).max(0.0)
                    } else {
                        (bounds.width * 0.56).max(8.0)
                    };
                    let x = bounds.x + (bounds.width - width) * 0.5;
                    Rectangle {
                        x,
                        y: bounds.y + item_rel.y - 0.5,
                        width,
                        height: 1.0,
                    }
                }
            };

            renderer.fill_quad(
                renderer::Quad {
                    bounds: divider_bounds,
                    snap: true,
                    ..renderer::Quad::default()
                },
                Background::Color(style.divider_color),
            );
        }

        // 4. Item content (leading, label, trailing).
        let selection_color: Color = theme.colors().interaction.text_selection.into();
        for (index, item) in self.items.iter().enumerate() {
            let status = self.item_status(index, hovered_index, state.pressed_index);
            let item_style = self.resolve_style(theme, status);
            let text_color = item_style.text_color;
            let icon_color = item_style.icon_color;

            if let Some(Slot::Widget(child)) = &item.leading
                && let Some(child_tree) = tree.children.get(leading_tree_index(index))
            {
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
                let child_defaults = renderer::Style {
                    text_color: icon_color,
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
            } else if let (Some(icon_rel), Some(Slot::Svg(handle))) = (
                state.leading_icon_bounds.get(index).and_then(|r| *r),
                item.leading.as_ref(),
            ) {
                let icon_bounds = Rectangle {
                    x: bounds.x + icon_rel.x,
                    y: bounds.y + icon_rel.y,
                    ..icon_rel
                };
                renderer.draw_svg(
                    svg::Svg::new(handle.clone()).color(icon_color),
                    icon_bounds,
                    *viewport,
                );
            }

            if let (Some(text_rel), Some(paragraph)) = (
                state.text_bounds.get(index).and_then(|r| *r),
                state.paragraphs.get(index),
            ) {
                let text_bounds = Rectangle {
                    x: bounds.x + text_rel.x,
                    y: bounds.y + text_rel.y,
                    ..text_rel
                };
                widget::text::draw(
                    renderer,
                    defaults,
                    text_bounds,
                    paragraph.raw(),
                    widget::text::Style {
                        color: Some(text_color),
                        selection: None,
                    },
                    selection_color,
                    viewport,
                );
            }

            if let Some(Slot::Widget(child)) = &item.trailing
                && let Some(child_tree) = tree.children.get(trailing_tree_index(index))
            {
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
                let child_defaults = renderer::Style {
                    text_color: icon_color,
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
            } else if let (Some(icon_rel), Some(Slot::Svg(handle))) = (
                state.trailing_icon_bounds.get(index).and_then(|r| *r),
                item.trailing.as_ref(),
            ) {
                let icon_bounds = Rectangle {
                    x: bounds.x + icon_rel.x,
                    y: bounds.y + icon_rel.y,
                    ..icon_rel
                };
                renderer.draw_svg(
                    svg::Svg::new(handle.clone()).color(icon_color),
                    icon_bounds,
                    *viewport,
                );
            }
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
        let origin = layout.bounds().position();
        for (index, item) in self.items.iter_mut().enumerate() {
            if let Some(Slot::Widget(child)) = &mut item.leading {
                let child_tree = &mut tree.children[leading_tree_index(index)];
                let child_layout =
                    Layout::new(child_tree.size).move_to(origin + child_tree.translation);
                child.operate(child_tree, child_layout, viewport, renderer, operation);
            }
            if let Some(Slot::Widget(child)) = &mut item.trailing {
                let child_tree = &mut tree.children[trailing_tree_index(index)];
                let child_layout =
                    Layout::new(child_tree.size).move_to(origin + child_tree.translation);
                child.operate(child_tree, child_layout, viewport, renderer, operation);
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
        window: LayoutSize,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        let origin = layout.bounds().position();
        let mut overlays = Vec::new();
        let mut remaining = tree.children.as_mut_slice();

        for item in &mut self.items {
            let (pair, rest) = remaining.split_at_mut(2);
            remaining = rest;
            let (leading_slice, trailing_slice) = pair.split_at_mut(1);

            if let Some(Slot::Widget(child)) = &mut item.leading {
                let child_tree = &mut leading_slice[0];
                let child_layout =
                    Layout::new(child_tree.size).move_to(origin + child_tree.translation);
                overlays.extend(child.overlay(
                    child_tree,
                    child_layout,
                    renderer,
                    viewport,
                    translation,
                    window,
                ));
            }
            if let Some(Slot::Widget(child)) = &mut item.trailing {
                let child_tree = &mut trailing_slice[0];
                let child_layout =
                    Layout::new(child_tree.size).move_to(origin + child_tree.translation);
                overlays.extend(child.overlay(
                    child_tree,
                    child_layout,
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

fn measure_content(
    leading: Option<LayoutSize>,
    text: Option<LayoutSize>,
    trailing: Option<LayoutSize>,
    gap: f32,
) -> (f32, f32) {
    let mut width = 0.0_f32;
    let mut height = 0.0_f32;
    let mut parts = 0usize;

    for part in [leading, text, trailing].into_iter().flatten() {
        width += part.width;
        height = height.max(part.height);
        parts += 1;
    }

    if parts > 1 {
        width += gap * (parts - 1) as f32;
    }

    (width, height)
}

fn inset_item_bounds(
    rect: Rectangle,
    group_bounds: Rectangle,
    border_width: f32,
    orientation: Orientation,
) -> Rectangle {
    if border_width <= 0.0 {
        return rect;
    }

    match orientation {
        Orientation::Horizontal => {
            let min_x = group_bounds.x + border_width;
            let max_x = group_bounds.x + group_bounds.width - border_width;
            let x = rect.x.max(min_x);
            let right = (rect.x + rect.width).min(max_x);
            Rectangle {
                x,
                y: rect.y + border_width,
                width: (right - x).max(0.0),
                height: (rect.height - border_width * 2.0).max(0.0),
            }
        }
        Orientation::Vertical => {
            let min_y = group_bounds.y + border_width;
            let max_y = group_bounds.y + group_bounds.height - border_width;
            let y = rect.y.max(min_y);
            let bottom = (rect.y + rect.height).min(max_y);
            Rectangle {
                x: rect.x + border_width,
                y,
                width: (rect.width - border_width * 2.0).max(0.0),
                height: (bottom - y).max(0.0),
            }
        }
    }
}

fn item_radius(
    index: usize,
    count: usize,
    orientation: Orientation,
    inner_radius: border::Radius,
) -> border::Radius {
    if count <= 1 {
        return inner_radius;
    }

    let r = inner_radius;
    match orientation {
        Orientation::Horizontal => {
            if index == 0 {
                border::Radius {
                    top_left: r.top_left,
                    top_right: 0.0,
                    bottom_right: 0.0,
                    bottom_left: r.bottom_left,
                }
            } else if index + 1 == count {
                border::Radius {
                    top_left: 0.0,
                    top_right: r.top_right,
                    bottom_right: r.bottom_right,
                    bottom_left: 0.0,
                }
            } else {
                border::Radius::from(0.0)
            }
        }
        Orientation::Vertical => {
            if index == 0 {
                border::Radius {
                    top_left: r.top_left,
                    top_right: r.top_right,
                    bottom_right: 0.0,
                    bottom_left: 0.0,
                }
            } else if index + 1 == count {
                border::Radius {
                    top_left: 0.0,
                    top_right: 0.0,
                    bottom_right: r.bottom_right,
                    bottom_left: r.bottom_left,
                }
            } else {
                border::Radius::from(0.0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Definition, Polarity, Radii, Theme, icon};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Msg {
        A,
        B,
        C,
    }

    #[test]
    fn constructs_interactive_static_and_disabled_items() {
        let group: ButtonGroup<'_, Msg> = button_group([
            Item::new("-").on_press(Msg::A),
            Item::new("100%"),
            Item::new("+").on_press(Msg::B).disabled(true),
            Item::icon_only(icon::chevron_down())
                .on_press(Msg::C)
                .active(true),
        ]);

        assert_eq!(group.items.len(), 4);
        assert!(group.is_item_interactive(0));
        assert!(!group.is_item_static(0));
        assert!(!group.is_item_disabled(0));

        assert!(!group.is_item_interactive(1));
        assert!(group.is_item_static(1));
        assert!(!group.is_item_disabled(1));

        assert!(!group.is_item_interactive(2));
        assert!(!group.is_item_static(2));
        assert!(group.is_item_disabled(2));

        assert!(group.is_item_interactive(3));
        assert!(group.items[3].active);
    }

    #[test]
    fn group_disabled_overrides_individual_items() {
        let group: ButtonGroup<'_, Msg> =
            button_group([Item::new("Bold").on_press(Msg::A), Item::new("100%")]).disabled(true);

        assert!(group.is_item_disabled(0));
        assert!(group.is_item_disabled(1));
        assert!(!group.is_item_interactive(0));
        assert!(!group.is_item_static(1));
    }

    #[test]
    fn width_enum_maps_to_expected_widget_length() {
        let make = |w: Width| -> ButtonGroup<'_, Msg> {
            button_group([Item::new("One").on_press(Msg::A)]).width(w)
        };

        assert_eq!(Widget::size(&make(Width::Fit)).width, Length::Shrink);
        assert_eq!(Widget::size(&make(Width::Equal)).width, Length::Shrink);
        assert_eq!(Widget::size(&make(Width::Fill)).width, Length::Fill);
        assert_eq!(
            Widget::size(&make(Width::Fixed(220.0))).width,
            Length::Fixed(220.0)
        );

        let fixed: ButtonGroup<'_, Msg> =
            button_group([Item::new("One").on_press(Msg::A)]).width(220);
        assert_eq!(Widget::size(&fixed).width, Length::Fixed(220.0));
    }

    #[test]
    fn item_radius_applies_only_to_outer_corners() {
        let inner = border::Radius::from(4.0);

        // Single item gets all four corners.
        assert_eq!(item_radius(0, 1, Orientation::Horizontal, inner), inner);
        assert_eq!(item_radius(0, 1, Orientation::Vertical, inner), inner);

        // Horizontal: left, middle, right.
        assert_eq!(
            item_radius(0, 3, Orientation::Horizontal, inner),
            border::Radius {
                top_left: 4.0,
                top_right: 0.0,
                bottom_right: 0.0,
                bottom_left: 4.0,
            }
        );
        assert_eq!(
            item_radius(1, 3, Orientation::Horizontal, inner),
            border::Radius::from(0.0)
        );
        assert_eq!(
            item_radius(2, 3, Orientation::Horizontal, inner),
            border::Radius {
                top_left: 0.0,
                top_right: 4.0,
                bottom_right: 4.0,
                bottom_left: 0.0,
            }
        );

        // Vertical: top, middle, bottom.
        assert_eq!(
            item_radius(0, 3, Orientation::Vertical, inner),
            border::Radius {
                top_left: 4.0,
                top_right: 4.0,
                bottom_right: 0.0,
                bottom_left: 0.0,
            }
        );
        assert_eq!(
            item_radius(1, 3, Orientation::Vertical, inner),
            border::Radius::from(0.0)
        );
        assert_eq!(
            item_radius(2, 3, Orientation::Vertical, inner),
            border::Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 4.0,
                bottom_left: 4.0,
            }
        );
    }

    #[test]
    fn inset_item_bounds_respects_outer_border_only() {
        let group = Rectangle::new(
            iced_core::Point::new(10.0, 20.0),
            LayoutSize::new(90.0, 30.0),
        );
        let first = Rectangle::new(
            iced_core::Point::new(10.0, 20.0),
            LayoutSize::new(30.0, 30.0),
        );
        let middle = Rectangle::new(
            iced_core::Point::new(40.0, 20.0),
            LayoutSize::new(30.0, 30.0),
        );
        let last = Rectangle::new(
            iced_core::Point::new(70.0, 20.0),
            LayoutSize::new(30.0, 30.0),
        );

        assert_eq!(
            inset_item_bounds(first, group, 1.0, Orientation::Horizontal),
            Rectangle::new(
                iced_core::Point::new(11.0, 21.0),
                LayoutSize::new(29.0, 28.0)
            )
        );
        assert_eq!(
            inset_item_bounds(middle, group, 1.0, Orientation::Horizontal),
            Rectangle::new(
                iced_core::Point::new(40.0, 21.0),
                LayoutSize::new(30.0, 28.0)
            )
        );
        assert_eq!(
            inset_item_bounds(last, group, 1.0, Orientation::Horizontal),
            Rectangle::new(
                iced_core::Point::new(70.0, 21.0),
                LayoutSize::new(29.0, 28.0)
            )
        );
    }

    #[test]
    fn appearance_preserves_concentric_and_sharp_radii() {
        let standard = Theme::default_dark();
        let idle = Status::Active { is_toggled: false };
        let secondary = appearance(
            &standard,
            idle,
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        let sm = standard.appearance().radius.sm;
        let bw = standard.appearance().border.control;

        assert_eq!(secondary.border.radius, sm.into());
        assert_eq!(secondary.inner_radius, Radii::within(sm, bw).into());
        assert!(secondary.background.is_some());
        assert!(secondary.full_span_dividers);

        let ghost = appearance(
            &standard,
            idle,
            Variant::Ghost,
            Shape::Rounded,
            Size::Medium,
        );
        assert_eq!(ghost.border.width, 0.0);
        assert_eq!(ghost.inner_radius, sm.into());
        assert!(!ghost.full_span_dividers);

        let sharp = Theme::new(Definition::default_for(Polarity::Dark).with_radius(Radii::SHARP))
            .expect("sharp theme resolves");
        let sharp_style = appearance(
            &sharp,
            idle,
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        assert_eq!(sharp_style.border.radius, 0.0.into());
        assert_eq!(sharp_style.inner_radius, 0.0.into());
    }

    #[test]
    fn variants_and_statuses_produce_distinct_styles() {
        let theme = Theme::default_dark();
        let idle = Status::Active { is_toggled: false };
        let primary = appearance(&theme, idle, Variant::Primary, Shape::Rounded, Size::Medium);
        let secondary = appearance(
            &theme,
            idle,
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        let outline = appearance(&theme, idle, Variant::Outline, Shape::Rounded, Size::Medium);
        let danger_soft = appearance(
            &theme,
            idle,
            Variant::Semantic {
                intent: Intent::Danger,
                style: SemanticStyle::Soft,
            },
            Shape::Rounded,
            Size::Medium,
        );

        assert_ne!(primary.background, secondary.background);
        assert!(outline.background.is_none());
        assert_ne!(danger_soft.background, secondary.background);

        let hovered = appearance(
            &theme,
            Status::Hovered { is_toggled: false },
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        let toggled = appearance(
            &theme,
            Status::Active { is_toggled: true },
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        let disabled = appearance(
            &theme,
            Status::Disabled { is_toggled: false },
            Variant::Secondary,
            Shape::Rounded,
            Size::Medium,
        );
        assert!(secondary.item_background.is_none());
        assert!(hovered.item_background.is_some());
        assert!(toggled.item_background.is_some());
        assert_ne!(hovered.item_background, toggled.item_background);
        assert_ne!(disabled.text_color, secondary.text_color);
    }
}
