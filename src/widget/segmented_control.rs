//! Mutually exclusive segmented controls with an optional sliding active thumb.
//!
//! Use [`TabBar`](super::TabBar) for page or view navigation.
//! Use [`ButtonGroup`](super::ButtonGroup) for joined action or toggle toolbars.
//! Use [`SegmentedControl`] for compact mode, view, or setting switches
//! (for example `Light / System / Dark`, `List / Grid`, or `Day / Week / Month`).

use std::borrow::{Borrow, Cow};
use std::marker::PhantomData;

use crate::{
    Element, Theme, spacing,
    token::{Interaction, Surface},
    widget::text::{self, IntoFragment},
};
use iced_core::{
    Animation, Background, Border, Color, Event, Font, Layout, Length, Padding, Pixels, Rectangle,
    Shadow, Shell, Size as LayoutSize, Vector, Widget, alignment, animation, layout, mouse,
    renderer, svg,
    text::{self as core_text, paragraph::Plain},
    time::{Duration, Instant},
    touch,
    widget::{self, Tree, tree},
    window,
};

/// Duration of the sliding active thumb animation.
const SLIDE_DURATION: Duration = Duration::from_millis(160);

/// Duration of the thumb fade in/out animation for `None` ↔ `Some` transitions.
const FADE_DURATION: Duration = Duration::from_millis(120);

/// Creates a [`SegmentedControl`] from selectable segments.
///
/// Segments can be passed directly as values implementing [`ToString`]
/// or constructed with [`Segment::new`], [`Segment::icon_only`], or
/// [`Segment::custom`] for custom labels, icons, widgets, or per-segment
/// disabled states.
pub fn segmented_control<'a, T, Message, Renderer>(
    segments: impl IntoIterator<Item = impl Into<Segment<'a, T, Message, Renderer>>>,
    selected: Option<impl Borrow<T>>,
    on_select: impl Fn(T) -> Message + 'a,
) -> SegmentedControl<'a, T, Message, Renderer>
where
    T: Clone + PartialEq + 'a,
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    SegmentedControl::new(segments, selected, on_select)
}

enum Leading<'a, Message, Renderer> {
    Svg(svg::Handle),
    Widget(Element<'a, Message, Renderer>),
}

/// A single option within a [`SegmentedControl`].
pub struct Segment<'a, T, Message, Renderer = iced_widget::Renderer> {
    value: T,
    label: Option<Cow<'a, str>>,
    leading: Option<Leading<'a, Message, Renderer>>,
    disabled: bool,
}

impl<'a, T, Message, Renderer> Segment<'a, T, Message, Renderer>
where
    Message: 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    /// Creates a labeled segment for `value`.
    pub fn new(value: T, label: impl IntoFragment<'a>) -> Self {
        Self {
            value,
            label: Some(label.into_fragment()),
            leading: None,
            disabled: false,
        }
    }

    /// Creates an icon-only segment for `value`.
    pub fn icon_only(value: T, icon: svg::Handle) -> Self {
        Self {
            value,
            label: None,
            leading: Some(Leading::Svg(icon)),
            disabled: false,
        }
    }

    /// Creates a segment containing only a custom widget for `value`.
    pub fn custom(
        value: T,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            value,
            label: None,
            leading: Some(Leading::Widget(content._boxed())),
            disabled: false,
        }
    }

    /// Sets a leading widget rendered before the segment label (such as a
    /// status dot, color swatch, icon font glyph, or spinner).
    ///
    /// For SVG icons, [`Segment::icon`] is a convenience shortcut that avoids
    /// boxing and automatically sizes and tints the icon to match the segment.
    #[must_use]
    pub fn leading(
        mut self,
        content: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        self.leading = Some(Leading::Widget(content._boxed()));
        self
    }

    /// Sets a leading SVG icon rendered before the segment label.
    ///
    /// This is a shortcut for [`Segment::leading`] specialized for SVG handles:
    /// it automatically scales to [`Size::icon_size`] and tints to the segment's
    /// icon color without boxing a child widget.
    #[must_use]
    pub fn icon(mut self, handle: svg::Handle) -> Self {
        self.leading = Some(Leading::Svg(handle));
        self
    }

    /// Disables this individual segment.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl<'a, T: ToString, Message, Renderer> From<T> for Segment<'a, T, Message, Renderer> {
    fn from(value: T) -> Self {
        let label = value.to_string();
        Self {
            value,
            label: Some(Cow::Owned(label)),
            leading: None,
            disabled: false,
        }
    }
}

/// How a [`SegmentedControl`] determines its overall width and distributes
/// space across segments.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Width {
    /// Shrinks to fit, sizing each segment to its own content.
    #[default]
    Fit,
    /// Shrinks to fit, giving every segment the width of the widest segment.
    Equal,
    /// Fills the available horizontal space, dividing it equally across segments.
    Fill,
    /// Uses an explicit width in logical pixels, dividing it equally across segments.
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

/// A compact, mutually exclusive option switcher with an optional sliding thumb.
pub struct SegmentedControl<'a, T, Message, Renderer = iced_widget::Renderer>
where
    Renderer: core_text::Renderer + svg::Renderer,
{
    segments: Vec<Segment<'a, T, Message, Renderer>>,
    selected_index: Option<usize>,
    on_select: Box<dyn Fn(T) -> Message + 'a>,
    class: Class<'a>,
    size: Size,
    shape: Shape,
    width: Width,
    disabled: bool,
    animated: bool,
    font: Option<Font>,
    renderer: PhantomData<fn() -> Renderer>,
}

impl<'a, T, Message, Renderer> SegmentedControl<'a, T, Message, Renderer>
where
    T: Clone + PartialEq + 'a,
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    /// Creates a new [`SegmentedControl`] from the given segments.
    pub fn new(
        segments: impl IntoIterator<Item = impl Into<Segment<'a, T, Message, Renderer>>>,
        selected: Option<impl Borrow<T>>,
        on_select: impl Fn(T) -> Message + 'a,
    ) -> Self {
        let segments: Vec<_> = segments.into_iter().map(Into::into).collect();
        let selected_index = selected.as_ref().and_then(|selected| {
            let selected = selected.borrow();
            segments
                .iter()
                .position(|segment| &segment.value == selected)
        });
        Self {
            segments,
            selected_index,
            on_select: Box::new(on_select),
            class: Class::default(),
            size: Size::default(),
            shape: Shape::default(),
            width: Width::default(),
            disabled: false,
            animated: true,
            font: None,
            renderer: PhantomData,
        }
    }

    /// Sets the style class of the segmented control.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// Sets a custom style closure for the segmented control.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the text size, icon size, and padding of the segmented control.
    #[must_use]
    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    /// Sets the corner treatment of the track and active thumb.
    #[must_use]
    pub fn shape(mut self, shape: Shape) -> Self {
        self.shape = shape;
        self
    }

    /// Sets how the control sizes itself and distributes width across segments.
    #[must_use]
    pub fn width(mut self, width: impl Into<Width>) -> Self {
        self.width = width.into();
        self
    }

    /// Disables the entire segmented control.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Enables or disables the sliding thumb animation.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets the font used for segment labels.
    #[must_use]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    fn is_segment_enabled(&self, index: usize) -> bool {
        !self.disabled && self.segments.get(index).is_some_and(|s| !s.disabled)
    }

    fn resolve_style(&self, theme: &Theme, status: Status) -> Style {
        match &self.class {
            Class::Variant(variant) => appearance(theme, status, *variant, self.shape, self.size),
            Class::Custom(style_fn) => style_fn(theme, status),
        }
    }

    fn layout_inset(&self) -> f32 {
        match &self.class {
            Class::Variant(Variant::Outline) => 0.0,
            Class::Variant(Variant::Track | Variant::Accent) | Class::Custom(_) => {
                self.size.track_inset()
            }
        }
    }
}

/// A segmented control style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A recessed inset track with a raised sliding thumb.
    #[default]
    Track,
    /// A recessed inset track with an accent-filled sliding thumb.
    Accent,
    /// A bordered frame with joined segments and shared dividers.
    Outline,
}

/// The corner treatment of a [`SegmentedControl`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// Standard rounding scaled to the control size.
    #[default]
    Rounded,
    /// Fully rounded ends for both track and active thumb.
    Pill,
}

/// The text size, icon size, and padding of a [`SegmentedControl`].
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

    /// The total vertical and per-segment horizontal padding of the control.
    ///
    /// Tracked variants split the vertical padding between the outer track
    /// inset and the inner thumb so all variants share the same height.
    pub fn padding(self) -> Padding {
        match self {
            Self::Small => Padding::from([4.0, 8.0]),
            Self::Medium => Padding::from([6.0, 12.0]),
            Self::Large => Padding::from([8.0, 16.0]),
        }
    }

    /// The horizontal gap between a segment's icon and label.
    pub fn gap(self) -> f32 {
        match self {
            Self::Small => spacing::XXS,
            Self::Medium | Self::Large => spacing::XS,
        }
    }

    /// The inset padding between the outer track edge and the segments for tracked variants.
    pub fn track_inset(self) -> f32 {
        match self {
            Self::Small => 2.0,
            Self::Medium | Self::Large => 3.0,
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

/// The interaction status of a [`Segment`] within a [`SegmentedControl`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The segment is idle and can be selected.
    Active {
        /// Whether the segment is currently selected.
        is_selected: bool,
    },
    /// The pointer is hovering over the segment.
    Hovered {
        /// Whether the segment is currently selected.
        is_selected: bool,
    },
    /// The segment is currently being pressed.
    Pressed {
        /// Whether the segment is currently selected.
        is_selected: bool,
    },
    /// The segment is disabled and cannot be interacted with.
    Disabled {
        /// Whether the segment is currently selected.
        is_selected: bool,
    },
}

/// The visual appearance of a [`SegmentedControl`] and its segments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The background of the outer track container.
    pub track_background: Option<Background>,
    /// The border and corner radius of the outer track container.
    pub track_border: Border,
    /// The inset between the outer track border and the segments.
    pub track_inset: f32,
    /// The background of the active sliding thumb.
    pub thumb_background: Background,
    /// The border and corner radius of the active sliding thumb.
    pub thumb_border: Border,
    /// The shadow cast by the active sliding thumb.
    pub thumb_shadow: Shadow,
    /// Optional highlight drawn behind an unselected segment for its current [`Status`].
    pub segment_background: Option<Background>,
    /// Text color of the segment for its current [`Status`].
    pub text_color: Color,
    /// Icon color of the segment for its current [`Status`].
    pub icon_color: Color,
    /// Color of vertical dividers between inactive segments.
    pub divider_color: Color,
    /// Whether vertical dividers span the full inner height (`true`) or are inset vertically (`false`).
    pub full_height_dividers: bool,
}

/// A custom segmented control style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A variant or custom style function.
pub enum Class<'a> {
    /// A segmented control variant.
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

/// Returns the style for a segmented control status, variant, shape, and size.
pub fn appearance(
    theme: &Theme,
    status: Status,
    variant: Variant,
    shape: Shape,
    size: Size,
) -> Style {
    match variant {
        Variant::Track => {
            let colors = theme.colors();
            tracked_appearance(
                theme,
                status,
                shape,
                size,
                Thumb {
                    background: theme.surface(Surface::Raised).into(),
                    border_color: colors.borders.standard.into(),
                    border_width: theme.appearance().border.hairline,
                    shadow: thumb_shadow(theme),
                    text: colors.content.primary.into(),
                },
            )
        }
        Variant::Accent => {
            let accent = theme.colors().accent.solid.active;
            tracked_appearance(
                theme,
                status,
                shape,
                size,
                Thumb {
                    background: accent.color.into(),
                    border_color: Color::TRANSPARENT,
                    border_width: 0.0,
                    shadow: Shadow::default(),
                    text: accent.text.into(),
                },
            )
        }
        Variant::Outline => outline_appearance(theme, status, shape, size),
    }
}

struct Thumb {
    background: Color,
    border_color: Color,
    border_width: f32,
    shadow: Shadow,
    text: Color,
}

fn tracked_appearance(
    theme: &Theme,
    status: Status,
    shape: Shape,
    size: Size,
    thumb: Thumb,
) -> Style {
    let colors = theme.colors();
    let app = theme.appearance();
    let inset = size.track_inset();
    let inner_radius = size.control_radius(theme, shape);
    let outer_radius = match shape {
        Shape::Pill => app.radius.full,
        Shape::Rounded => crate::Radii::around(inner_radius, inset),
    };
    let (segment_background, foreground) = segment_colors(
        theme,
        status,
        theme.interaction_on(Surface::Inset, Interaction::Hover),
        theme.interaction_on(Surface::Inset, Interaction::Pressed),
        thumb.text,
    );

    Style {
        track_background: Some(Background::Color(theme.surface(Surface::Inset).into())),
        track_border: Border {
            color: colors.borders.subtle.into(),
            width: app.border.hairline,
            radius: outer_radius.into(),
        },
        track_inset: inset,
        thumb_background: Background::Color(thumb.background),
        thumb_border: Border {
            color: thumb.border_color,
            width: thumb.border_width,
            radius: inner_radius.into(),
        },
        thumb_shadow: thumb.shadow,
        segment_background,
        text_color: foreground,
        icon_color: foreground,
        divider_color: colors.borders.subtle.into(),
        full_height_dividers: false,
    }
}

fn outline_appearance(theme: &Theme, status: Status, shape: Shape, size: Size) -> Style {
    let colors = theme.colors();
    let app = theme.appearance();
    let border_width = app.border.control;
    let outer_radius = size.control_radius(theme, shape);
    let inner_radius = match shape {
        Shape::Pill => app.radius.full,
        Shape::Rounded => crate::Radii::within(outer_radius, border_width),
    };
    let accent = colors.accent.soft.active;
    let (segment_background, foreground) = segment_colors(
        theme,
        status,
        colors.interaction.hover,
        colors.interaction.pressed,
        accent.text.into(),
    );

    Style {
        track_background: None,
        track_border: Border {
            color: colors.borders.strong.into(),
            width: border_width,
            radius: outer_radius.into(),
        },
        track_inset: 0.0,
        thumb_background: Background::Color(accent.color.into()),
        thumb_border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: inner_radius.into(),
        },
        thumb_shadow: Shadow::default(),
        segment_background,
        text_color: foreground,
        icon_color: foreground,
        divider_color: colors.borders.standard.into(),
        full_height_dividers: true,
    }
}

fn segment_colors(
    theme: &Theme,
    status: Status,
    hover: crate::Color,
    pressed: crate::Color,
    selected_text: Color,
) -> (Option<Background>, Color) {
    let content = theme.colors().content;
    match status {
        Status::Disabled { .. } => (None, content.disabled.into()),
        Status::Active { is_selected: true }
        | Status::Hovered { is_selected: true }
        | Status::Pressed { is_selected: true } => (None, selected_text),
        Status::Active { is_selected: false } => (None, content.secondary.into()),
        Status::Hovered { is_selected: false } => (
            Some(Background::Color(hover.into())),
            content.primary.into(),
        ),
        Status::Pressed { is_selected: false } => (
            Some(Background::Color(pressed.into())),
            content.primary.into(),
        ),
    }
}

fn thumb_shadow(theme: &Theme) -> Shadow {
    let popover = theme.appearance().shadow.popover;

    if popover.blur_radius <= 0.0 || popover.color.components()[3] <= 0.0 {
        Shadow::default()
    } else {
        Shadow {
            color: popover.color.into(),
            offset: Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        }
    }
}

fn completed_slide() -> Animation<f32> {
    Animation::new(1.0)
        .duration(SLIDE_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn new_fade_animation(visible: bool) -> Animation<bool> {
    Animation::new(visible)
        .duration(FADE_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn lerp_rect(a: Rectangle, b: Rectangle, t: f32) -> Rectangle {
    Rectangle {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        width: a.width + (b.width - a.width) * t,
        height: a.height + (b.height - a.height) * t,
    }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

fn scale_alpha(mut color: Color, factor: f32) -> Color {
    color.a *= factor.clamp(0.0, 1.0);
    color
}

fn scale_background_alpha(background: Background, factor: f32) -> Background {
    match background {
        Background::Color(color) => Background::Color(scale_alpha(color, factor)),
        Background::Gradient(gradient) => Background::Gradient(gradient.scale_alpha(factor)),
    }
}

struct State<P: core_text::Paragraph> {
    paragraphs: Vec<Plain<P>>,
    segment_bounds: Vec<Rectangle>,
    icon_bounds: Vec<Option<Rectangle>>,
    text_bounds: Vec<Option<Rectangle>>,
    hovered_index: Option<usize>,
    pressed_index: Option<usize>,
    drag_target: Option<usize>,
    last_selected: Option<usize>,
    from_index: Option<usize>,
    from_bounds: Option<Rectangle>,
    fade_out_index: Option<usize>,
    fade_out_bounds: Option<Rectangle>,
    slide: Animation<f32>,
    thumb_opacity: Animation<bool>,
    now: Instant,
}

impl<P: core_text::Paragraph> State<P> {
    fn new(selected_index: Option<usize>) -> Self {
        Self {
            paragraphs: Vec::new(),
            segment_bounds: Vec::new(),
            icon_bounds: Vec::new(),
            text_bounds: Vec::new(),
            hovered_index: None,
            pressed_index: None,
            drag_target: None,
            last_selected: selected_index,
            from_index: None,
            from_bounds: None,
            fade_out_index: None,
            fade_out_bounds: None,
            slide: completed_slide(),
            thumb_opacity: new_fade_animation(selected_index.is_some()),
            now: Instant::now(),
        }
    }

    fn start_slide(
        &mut self,
        from_index: usize,
        from_bounds: Rectangle,
        now: Instant,
        animated: bool,
    ) {
        if animated {
            self.from_index = Some(from_index);
            self.from_bounds = Some(from_bounds);
            self.slide = Animation::new(0.0)
                .duration(SLIDE_DURATION)
                .easing(animation::Easing::EaseOutCubic);
            self.slide.go_mut(1.0, now);
            self.now = now;
        } else {
            self.from_index = None;
            self.from_bounds = None;
            self.slide = completed_slide();
        }
    }

    fn segment_at_x(&self, origin_x: f32, cursor_x: f32) -> Option<usize> {
        let first = self.segment_bounds.first()?;
        let rel_x = cursor_x - origin_x;
        if rel_x < first.x {
            return Some(0);
        }
        self.segment_bounds
            .iter()
            .position(|seg| rel_x >= seg.x && rel_x < seg.x + seg.width)
            .or_else(|| self.segment_bounds.len().checked_sub(1))
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.slide.is_animating(now) || self.thumb_opacity.is_animating(now)
    }

    fn slide_progress(&self, now: Instant) -> f32 {
        if self.from_bounds.is_some() {
            self.slide.interpolate_with(|v| v, now).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    fn thumb_alpha(&self, now: Instant) -> f32 {
        self.thumb_opacity
            .interpolate(0.0, 1.0, now)
            .clamp(0.0, 1.0)
    }

    fn current_thumb_bounds(
        &self,
        selected_index: Option<usize>,
        now: Instant,
    ) -> Option<Rectangle> {
        let Some(selected) = selected_index else {
            return (self.thumb_alpha(now) > 0.0)
                .then_some(self.fade_out_bounds)
                .flatten();
        };
        let target = *self.segment_bounds.get(selected)?;
        if let Some(from) = self.from_bounds {
            let t = self.slide_progress(now);
            if t < 1.0 {
                return Some(lerp_rect(from, target, t));
            }
        }
        Some(target)
    }

    fn selection_weight(&self, index: usize, selected_index: Option<usize>, now: Instant) -> f32 {
        let slide_t = self.slide_progress(now);
        let alpha = self.thumb_alpha(now);

        if self.from_bounds.is_some() && slide_t < 1.0 {
            if selected_index == Some(index) {
                slide_t * alpha
            } else if self.from_index == Some(index) {
                (1.0 - slide_t) * alpha
            } else {
                0.0
            }
        } else if selected_index == Some(index)
            || (selected_index.is_none() && self.fade_out_index == Some(index))
        {
            alpha
        } else {
            0.0
        }
    }

    fn hit_test(&self, origin: iced_core::Point, cursor: mouse::Cursor) -> Option<usize> {
        self.segment_bounds.iter().position(|rel| {
            cursor.is_over(Rectangle {
                x: origin.x + rel.x,
                y: origin.y + rel.y,
                ..*rel
            })
        })
    }
}

impl<T, Message, Renderer> widget::Meta for SegmentedControl<'_, T, Message, Renderer> where
    Renderer: core_text::Renderer + svg::Renderer
{
}

impl<'a, T, Message, Renderer> Widget<Message, Theme, Renderer>
    for SegmentedControl<'a, T, Message, Renderer>
where
    T: Clone + PartialEq + 'a,
    Message: Clone + 'a,
    Renderer: core_text::Renderer + svg::Renderer + 'a,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph>::new(self.selected_index()))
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
        tree.children.resize_with(self.segments.len(), Tree::empty);
        for (segment, child_tree) in self.segments.iter_mut().zip(tree.children.iter_mut()) {
            if let Some(Leading::Widget(child)) = &mut segment.leading {
                child_tree.diff(child);
            } else {
                *child_tree = Tree::empty();
            }
        }

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let selected_index = self.selected_index();

        if state.last_selected != selected_index {
            let now = Instant::now();
            let previous_selected = state.last_selected;
            let previous_rect = state.current_thumb_bounds(previous_selected, now);

            if !self.animated {
                state.from_index = None;
                state.from_bounds = None;
                state.fade_out_index = None;
                state.fade_out_bounds = None;
                state.slide = completed_slide();
                state.thumb_opacity = new_fade_animation(selected_index.is_some());
            } else {
                match (previous_selected, selected_index) {
                    (Some(prev), Some(_)) => {
                        state.fade_out_index = None;
                        state.fade_out_bounds = None;
                        if let Some(from) = previous_rect {
                            state.from_index = Some(prev);
                            state.from_bounds = Some(from);
                            state.slide = Animation::new(0.0)
                                .duration(SLIDE_DURATION)
                                .easing(animation::Easing::EaseOutCubic);
                            state.slide.go_mut(1.0, now);
                        } else {
                            state.from_index = None;
                            state.from_bounds = None;
                            state.slide = completed_slide();
                        }
                        state.thumb_opacity.go_mut(true, now);
                        state.now = now;
                    }
                    (None, Some(_)) => {
                        state.from_index = None;
                        state.from_bounds = None;
                        state.fade_out_index = None;
                        state.fade_out_bounds = None;
                        state.slide = completed_slide();
                        state.thumb_opacity.go_mut(true, now);
                        state.now = now;
                    }
                    (Some(prev), None) => {
                        state.from_index = None;
                        state.from_bounds = None;
                        state.fade_out_index = Some(prev);
                        state.fade_out_bounds = previous_rect;
                        state.slide = completed_slide();
                        state.thumb_opacity.go_mut(false, now);
                        state.now = now;
                    }
                    (None, None) => {}
                }
            }

            state.last_selected = selected_index;
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let count = self.segments.len();
        tree.children.resize_with(count, Tree::empty);

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        state.paragraphs.resize_with(count, Plain::default);
        state.segment_bounds.clear();
        state.icon_bounds.clear();
        state.text_bounds.clear();

        if count == 0 {
            tree.size = LayoutSize::ZERO;
            return;
        }

        let inset = self.layout_inset();
        let padding = self.size.padding();
        let icon_size = self.size.icon_size();
        let gap = self.size.gap();
        let text_size = self.size.text_size();

        let outer_length = Widget::size(self).width;
        let limits = limits.width(outer_length);

        let unconstrained = layout::Limits::new(LayoutSize::ZERO, LayoutSize::INFINITE);

        let mut leading_sizes: Vec<Option<LayoutSize>> = Vec::with_capacity(count);
        let mut natural_text_sizes = Vec::with_capacity(count);
        let mut natural_widths = Vec::with_capacity(count);
        let mut max_content_height: f32 = 0.0;

        for (index, segment) in self.segments.iter_mut().enumerate() {
            let leading_size = match &mut segment.leading {
                Some(Leading::Widget(child)) => {
                    child.layout(&mut tree.children[index], renderer, &unconstrained);
                    Some(tree.children[index].size)
                }
                Some(Leading::Svg(_)) => Some(LayoutSize::new(icon_size, icon_size)),
                None => None,
            };

            let text_bounds = if let Some(label) = segment.label.as_deref() {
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

            let has_label = segment.label.is_some();

            let content_width = match (leading_size, has_label) {
                (Some(size), true) => size.width + gap + text_bounds.width,
                (Some(size), false) => size.width,
                (None, true) => text_bounds.width,
                (None, false) => 0.0,
            };

            let content_height = match (leading_size, has_label) {
                (Some(size), true) => size.height.max(text_bounds.height),
                (Some(size), false) => size.height,
                (None, true) => text_bounds.height,
                (None, false) => 0.0,
            };

            max_content_height = max_content_height.max(content_height);
            leading_sizes.push(leading_size);
            natural_text_sizes.push(text_bounds);
            natural_widths.push(padding.x() + content_width);
        }

        let total_height = padding.y() + max_content_height;

        let max_natural_width = natural_widths.iter().copied().fold(0.0_f32, f32::max);
        let intrinsic_inner_width = match self.width {
            Width::Fit => natural_widths.iter().sum(),
            Width::Equal | Width::Fill | Width::Fixed(_) => max_natural_width * count as f32,
        };

        let final_size = limits.resolve(
            outer_length,
            Length::Shrink,
            LayoutSize::new(intrinsic_inner_width + inset * 2.0, total_height),
        );

        let inner_width = (final_size.width - inset * 2.0).max(0.0);
        let inner_height = (final_size.height - inset * 2.0).max(0.0);

        let segment_widths: Vec<f32> = match self.width {
            Width::Fit => {
                let sum: f32 = natural_widths.iter().sum();
                if sum > 0.0 && sum > inner_width {
                    let scale = inner_width / sum;
                    natural_widths.iter().map(|w| w * scale).collect()
                } else if sum < inner_width {
                    let extra = (inner_width - sum) / count as f32;
                    natural_widths.iter().map(|w| w + extra).collect()
                } else {
                    natural_widths
                }
            }
            Width::Equal | Width::Fill | Width::Fixed(_) => {
                vec![inner_width / count as f32; count]
            }
        };

        let mut x = inset;
        for (index, (segment, seg_width)) in self.segments.iter().zip(segment_widths).enumerate() {
            let seg_rect = Rectangle {
                x,
                y: inset,
                width: seg_width,
                height: inner_height,
            };

            let leading_size = leading_sizes[index];
            let has_label = segment.label.is_some();
            let available_inner = (seg_width - padding.x()).max(0.0);

            let max_text_width = if let Some(size) = leading_size {
                (available_inner - size.width - gap).max(0.0)
            } else {
                available_inner
            };

            let text_size_resolved = if let Some(label) = segment.label.as_deref() {
                if natural_text_sizes[index].width > max_text_width {
                    let clamped_limits = layout::Limits::new(
                        LayoutSize::ZERO,
                        LayoutSize::new(max_text_width, inner_height),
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

            let content_width = match (leading_size, has_label) {
                (Some(size), true) => size.width + gap + text_size_resolved.width,
                (Some(size), false) => size.width,
                (None, true) => text_size_resolved.width,
                (None, false) => 0.0,
            };

            let mut cursor_x =
                seg_rect.x + ((seg_rect.width - content_width) * 0.5).max(padding.left);

            let icon_rect = if let Some(size) = leading_size {
                let y = seg_rect.y + (seg_rect.height - size.height) * 0.5;
                if matches!(segment.leading, Some(Leading::Widget(_))) {
                    tree.children[index].translation = Vector::new(cursor_x, y);
                    cursor_x += size.width + gap;
                    None
                } else {
                    let rect = Rectangle {
                        x: cursor_x,
                        y,
                        width: size.width,
                        height: size.height,
                    };
                    cursor_x += size.width + gap;
                    Some(rect)
                }
            } else {
                None
            };

            let text_rect = if has_label {
                Some(Rectangle {
                    x: cursor_x,
                    y: seg_rect.y + (seg_rect.height - text_size_resolved.height) * 0.5,
                    width: text_size_resolved.width.min(max_text_width),
                    height: text_size_resolved.height,
                })
            } else {
                None
            };

            state.segment_bounds.push(seg_rect);
            state.icon_bounds.push(icon_rect);
            state.text_bounds.push(text_rect);
            x += seg_width;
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

        for (segment, child_tree) in self.segments.iter_mut().zip(tree.children.iter_mut()) {
            if (!self.disabled && !segment.disabled
                || matches!(event, Event::Window(window::Event::RedrawRequested(_))))
                && let Some(Leading::Widget(child)) = &mut segment.leading
            {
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

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = *now;
            if state.is_animating(*now) {
                if bounds.intersection(viewport).is_some() {
                    shell.request_redraw();
                }
            } else {
                if state.from_bounds.is_some() {
                    state.from_bounds = None;
                    state.from_index = None;
                }
                if state.fade_out_bounds.is_some() && !state.thumb_opacity.value() {
                    state.fade_out_bounds = None;
                    state.fade_out_index = None;
                }
            }
            return;
        }

        if self.disabled {
            if state.hovered_index.is_some()
                || state.pressed_index.is_some()
                || state.drag_target.is_some()
            {
                state.hovered_index = None;
                state.pressed_index = None;
                state.drag_target = None;
                shell.request_redraw();
            }
            return;
        }

        let hovered = state
            .hit_test(bounds.position(), cursor)
            .filter(|&index| self.is_segment_enabled(index));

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
                    if self.selected_index() == Some(index) {
                        state.drag_target = Some(index);
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. }) => {
                if let Some(current_target) = state.drag_target
                    && let Some(pos) = cursor.position()
                    && let Some(next_target) = state
                        .segment_at_x(bounds.x, pos.x)
                        .filter(|&index| self.is_segment_enabled(index))
                    && next_target != current_target
                {
                    let now = Instant::now();
                    if let Some(from) = state.current_thumb_bounds(Some(current_target), now) {
                        state.start_slide(current_target, from, now, self.animated);
                    }
                    state.drag_target = Some(next_target);
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if let Some(target) = state.drag_target.take() {
                    state.pressed_index = None;
                    if self.selected_index() != Some(target)
                        && let Some(segment) = self.segments.get(target)
                    {
                        state.last_selected = Some(target);
                        shell.publish((self.on_select)(segment.value.clone()));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                } else if let Some(pressed) = state.pressed_index.take() {
                    if hovered == Some(pressed)
                        && let Some(segment) = self.segments.get(pressed)
                    {
                        shell.publish((self.on_select)(segment.value.clone()));
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. })
                if state.pressed_index.is_some() || state.drag_target.is_some() =>
            {
                if let Some(prev) = state.drag_target.take()
                    && let Some(selected) = self.selected_index()
                    && prev != selected
                {
                    let now = Instant::now();
                    if let Some(from) = state.current_thumb_bounds(Some(prev), now) {
                        state.start_slide(prev, from, now, self.animated);
                    }
                }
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

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        if state.drag_target.is_some() {
            return mouse::Interaction::Pointer;
        }

        let bounds = layout.bounds();
        if !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }

        if let Some(index) = state.hit_test(bounds.position(), cursor)
            && self.is_segment_enabled(index)
        {
            if let Some(Leading::Widget(child)) =
                self.segments.get(index).and_then(|s| s.leading.as_ref())
                && let Some(child_tree) = tree.children.get(index)
            {
                let child_layout = Layout::new(child_tree.size)
                    .move_to(bounds.position() + child_tree.translation);
                let interaction =
                    child.mouse_interaction(child_tree, child_layout, cursor, viewport, renderer);
                if interaction != mouse::Interaction::None {
                    return interaction;
                }
            }
            return mouse::Interaction::Pointer;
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
        if !bounds.intersects(viewport) || self.segments.is_empty() {
            return;
        }

        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let group_status = if self.disabled {
            Status::Disabled { is_selected: false }
        } else {
            Status::Active { is_selected: false }
        };
        let style = self.resolve_style(theme, group_status);
        let selected_index = state.drag_target.or_else(|| self.selected_index());
        let hovered_index = if self.disabled || state.drag_target.is_some() {
            None
        } else {
            state
                .hit_test(bounds.position(), cursor)
                .filter(|&index| self.is_segment_enabled(index))
        };

        // 1. Track background & border.
        if style.track_background.is_some() || style.track_border.width > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: style.track_border,
                    snap: true,
                    ..renderer::Quad::default()
                },
                style
                    .track_background
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        // 2. Vertical dividers between inactive segments.
        let is_sliding = state.from_bounds.is_some() && state.slide.is_animating(state.now);
        for index in 1..self.segments.len() {
            let divider_alpha = if style.full_height_dividers {
                1.0
            } else {
                let adjacent = state
                    .selection_weight(index - 1, selected_index, state.now)
                    .max(state.selection_weight(index, selected_index, state.now));
                1.0 - adjacent
            };

            if divider_alpha <= 0.001 {
                continue;
            }

            if let Some(seg) = state.segment_bounds.get(index) {
                let divider_height = if style.full_height_dividers {
                    (seg.height - style.track_border.width * 2.0).max(0.0)
                } else {
                    (seg.height * 0.56).max(8.0)
                };
                let divider_y = bounds.y + seg.y + (seg.height - divider_height) * 0.5;

                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + seg.x - 0.5,
                            y: divider_y,
                            width: 1.0,
                            height: divider_height,
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    Background::Color(scale_alpha(style.divider_color, divider_alpha)),
                );
            }
        }

        // 3. Hover / press highlight on unselected segments.
        for (index, seg) in state.segment_bounds.iter().enumerate() {
            if Some(index) == selected_index || !self.is_segment_enabled(index) {
                continue;
            }

            let is_hovered = hovered_index == Some(index);
            let is_pressed = state.pressed_index == Some(index) && is_hovered;
            let status = if is_pressed {
                Status::Pressed { is_selected: false }
            } else if is_hovered {
                Status::Hovered { is_selected: false }
            } else {
                Status::Active { is_selected: false }
            };

            if let Some(background) = self.resolve_style(theme, status).segment_background {
                let seg_bounds = inset_for_outline(
                    Rectangle {
                        x: bounds.x + seg.x,
                        y: bounds.y + seg.y,
                        ..*seg
                    },
                    bounds,
                    &style,
                );
                let radius = segment_radius(index, self.segments.len(), &style);
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: seg_bounds,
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

        // 4. Sliding / fading active thumb.
        let thumb_alpha = state.thumb_alpha(state.now);
        if thumb_alpha > 0.001
            && let Some(thumb_rel) = state.current_thumb_bounds(selected_index, state.now)
        {
            let thumb_bounds = inset_for_outline(
                Rectangle {
                    x: bounds.x + thumb_rel.x,
                    y: bounds.y + thumb_rel.y,
                    ..thumb_rel
                },
                bounds,
                &style,
            );
            let thumb_index = selected_index.or(state.fade_out_index);
            let mut thumb_border = if style.track_inset == 0.0 && !is_sliding {
                Border {
                    radius: thumb_index
                        .map(|index| segment_radius(index, self.segments.len(), &style))
                        .unwrap_or(style.thumb_border.radius),
                    ..style.thumb_border
                }
            } else {
                style.thumb_border
            };
            thumb_border.color = scale_alpha(thumb_border.color, thumb_alpha);

            let mut thumb_shadow = style.thumb_shadow;
            thumb_shadow.color = scale_alpha(thumb_shadow.color, thumb_alpha);

            renderer.fill_quad(
                renderer::Quad {
                    bounds: thumb_bounds,
                    border: thumb_border,
                    shadow: thumb_shadow,
                    snap: true,
                },
                scale_background_alpha(style.thumb_background, thumb_alpha),
            );
        }

        // 5. Icons and labels.
        let selection_color: Color = theme.colors().interaction.text_selection.into();
        let selected_style = self.resolve_style(theme, Status::Active { is_selected: true });
        for (index, segment) in self.segments.iter().enumerate() {
            let is_disabled = !self.is_segment_enabled(index);
            let is_hovered = hovered_index == Some(index);
            let is_pressed = state.pressed_index == Some(index) && is_hovered;

            let (text_color, icon_color) = if is_disabled {
                let disabled = self.resolve_style(
                    theme,
                    Status::Disabled {
                        is_selected: Some(index) == selected_index,
                    },
                );
                (disabled.text_color, disabled.icon_color)
            } else {
                let weight = state.selection_weight(index, selected_index, state.now);
                let unselected_status = if is_pressed {
                    Status::Pressed { is_selected: false }
                } else if is_hovered {
                    Status::Hovered { is_selected: false }
                } else {
                    Status::Active { is_selected: false }
                };
                let unselected = self.resolve_style(theme, unselected_status);
                (
                    lerp_color(unselected.text_color, selected_style.text_color, weight),
                    lerp_color(unselected.icon_color, selected_style.icon_color, weight),
                )
            };

            if let Some(Leading::Widget(child)) = &segment.leading
                && let Some(child_tree) = tree.children.get(index)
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
            } else if let (Some(icon_rel), Some(Leading::Svg(handle))) = (
                state.icon_bounds.get(index).and_then(|r| *r),
                segment.leading.as_ref(),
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
        for (segment, child_tree) in self.segments.iter_mut().zip(tree.children.iter_mut()) {
            if let Some(Leading::Widget(child)) = &mut segment.leading {
                let child_layout =
                    Layout::new(child_tree.size).move_to(origin + child_tree.translation);
                child.operate(child_tree, child_layout, viewport, renderer, operation);
            }
        }
    }
}

fn inset_for_outline(rect: Rectangle, track_bounds: Rectangle, style: &Style) -> Rectangle {
    if style.track_inset == 0.0 && style.track_border.width > 0.0 {
        let bw = style.track_border.width;
        let min_x = track_bounds.x + bw;
        let max_x = track_bounds.x + track_bounds.width - bw;
        let x = rect.x.max(min_x);
        let right = (rect.x + rect.width).min(max_x);
        Rectangle {
            x,
            y: rect.y + bw,
            width: (right - x).max(0.0),
            height: (rect.height - bw * 2.0).max(0.0),
        }
    } else {
        rect
    }
}

fn segment_radius(index: usize, count: usize, style: &Style) -> iced_core::border::Radius {
    if style.track_inset > 0.0 || count <= 1 {
        return style.thumb_border.radius;
    }

    let r = style.thumb_border.radius;
    if index == 0 {
        iced_core::border::Radius {
            top_left: r.top_left,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: r.bottom_left,
        }
    } else if index + 1 == count {
        iced_core::border::Radius {
            top_left: 0.0,
            top_right: r.top_right,
            bottom_right: r.bottom_right,
            bottom_left: 0.0,
        }
    } else {
        iced_core::border::Radius::from(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Definition, Polarity, Radii, Theme, icon};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Mode {
        Light,
        System,
        Dark,
    }

    impl std::fmt::Display for Mode {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Light => f.write_str("Light"),
                Self::System => f.write_str("System"),
                Self::Dark => f.write_str("Dark"),
            }
        }
    }

    #[test]
    fn constructs_from_display_values_and_segments() {
        let control: SegmentedControl<'_, Mode, Mode> = segmented_control(
            [Mode::Light, Mode::System, Mode::Dark],
            Some(Mode::System),
            |m| m,
        );
        assert_eq!(control.segments.len(), 3);
        assert_eq!(control.selected_index(), Some(1));

        let selected_label = String::from("Week");
        let borrowed: SegmentedControl<'_, String, String> = segmented_control(
            [
                String::from("Day"),
                String::from("Week"),
                String::from("Month"),
            ],
            Some(&selected_label),
            |s| s,
        );
        assert_eq!(borrowed.selected_index(), Some(1));

        let with_icons: SegmentedControl<'_, Mode, Mode> = segmented_control(
            [
                Segment::new(Mode::Light, "Light").icon(icon::check()),
                Segment::new(Mode::System, "Sync").leading(text::text("•")),
                Segment::custom(Mode::Dark, text::text("★")).disabled(true),
            ],
            Some(Mode::Light),
            |m| m,
        );
        assert_eq!(with_icons.segments.len(), 3);
        assert!(with_icons.is_segment_enabled(0));
        assert!(with_icons.is_segment_enabled(1));
        assert!(!with_icons.is_segment_enabled(2));
        assert!(matches!(
            with_icons.segments[0].leading,
            Some(Leading::Svg(_))
        ));
        assert!(matches!(
            with_icons.segments[1].leading,
            Some(Leading::Widget(_))
        ));
        assert!(with_icons.segments[2].label.is_none());
        assert!(matches!(
            with_icons.segments[2].leading,
            Some(Leading::Widget(_))
        ));
    }

    #[test]
    fn width_enum_maps_to_expected_widget_length() {
        let make = |w: Width| -> SegmentedControl<'_, Mode, Mode> {
            segmented_control([Mode::Light, Mode::Dark], Some(Mode::Light), |m| m).width(w)
        };

        assert_eq!(Widget::size(&make(Width::Fit)).width, Length::Shrink);
        assert_eq!(Widget::size(&make(Width::Equal)).width, Length::Shrink);
        assert_eq!(Widget::size(&make(Width::Fill)).width, Length::Fill);
        assert_eq!(
            Widget::size(&make(Width::Fixed(240.0))).width,
            Length::Fixed(240.0)
        );
        let fixed: SegmentedControl<'_, Mode, Mode> =
            segmented_control([Mode::Light, Mode::Dark], Some(Mode::Light), |m| m).width(240);
        assert_eq!(Widget::size(&fixed).width, Length::Fixed(240.0));
    }

    #[test]
    fn appearance_preserves_concentric_and_sharp_radii() {
        let standard = Theme::default_dark();
        let idle = Status::Active { is_selected: false };
        let track = appearance(
            &standard,
            idle,
            Variant::Track,
            Shape::Rounded,
            Size::Medium,
        );
        let sm = standard.appearance().radius.sm;
        assert_eq!(track.thumb_border.radius, sm.into());
        assert_eq!(
            track.track_border.radius,
            Radii::around(sm, Size::Medium.track_inset()).into()
        );

        let outline = appearance(
            &standard,
            idle,
            Variant::Outline,
            Shape::Rounded,
            Size::Medium,
        );
        assert_eq!(outline.track_border.radius, sm.into());
        assert_eq!(
            outline.thumb_border.radius,
            Radii::within(sm, standard.appearance().border.control).into()
        );

        let sharp = Theme::new(Definition::default_for(Polarity::Dark).with_radius(Radii::SHARP))
            .expect("sharp theme resolves");
        let sharp_track = appearance(&sharp, idle, Variant::Track, Shape::Rounded, Size::Medium);
        assert_eq!(sharp_track.track_border.radius, 0.0.into());
        assert_eq!(sharp_track.thumb_border.radius, 0.0.into());
    }

    #[test]
    fn variants_and_statuses_produce_distinct_styles() {
        let theme = Theme::default_dark();
        let idle = Status::Active { is_selected: false };
        let track = appearance(&theme, idle, Variant::Track, Shape::Rounded, Size::Medium);
        let accent = appearance(&theme, idle, Variant::Accent, Shape::Rounded, Size::Medium);
        let outline = appearance(&theme, idle, Variant::Outline, Shape::Rounded, Size::Medium);

        assert_ne!(track.thumb_background, accent.thumb_background);
        assert!(track.track_background.is_some());
        assert!(outline.track_background.is_none());
        assert_eq!(outline.track_inset, 0.0);
        assert!(outline.full_height_dividers);

        let hovered = appearance(
            &theme,
            Status::Hovered { is_selected: false },
            Variant::Track,
            Shape::Rounded,
            Size::Medium,
        );
        let selected = appearance(
            &theme,
            Status::Active { is_selected: true },
            Variant::Track,
            Shape::Rounded,
            Size::Medium,
        );
        let disabled = appearance(
            &theme,
            Status::Disabled { is_selected: false },
            Variant::Track,
            Shape::Rounded,
            Size::Medium,
        );
        assert!(track.segment_background.is_none());
        assert!(hovered.segment_background.is_some());
        assert!(selected.segment_background.is_none());
        assert_ne!(selected.text_color, track.text_color);
        assert_ne!(disabled.text_color, track.text_color);
    }

    #[test]
    fn selection_weight_crossfades_on_slide_and_fade_transitions() {
        let mut state = State::<()>::new(Some(0));
        let start = Instant::now();
        let rect0 = Rectangle::new(iced_core::Point::new(0.0, 0.0), LayoutSize::new(50.0, 24.0));
        let rect1 = Rectangle::new(
            iced_core::Point::new(50.0, 0.0),
            LayoutSize::new(50.0, 24.0),
        );
        state.segment_bounds = vec![rect0, rect1];

        // Simulate slide from segment 0 to segment 1.
        state.from_index = Some(0);
        state.from_bounds = Some(rect0);
        state.slide = Animation::new(0.0)
            .duration(SLIDE_DURATION)
            .easing(animation::Easing::EaseOutCubic);
        state.slide.go_mut(1.0, start);

        let mid = start + SLIDE_DURATION / 2;
        let w0 = state.selection_weight(0, Some(1), mid);
        let w1 = state.selection_weight(1, Some(1), mid);
        assert!(w0 > 0.0 && w0 < 1.0);
        assert!(w1 > 0.0 && w1 < 1.0);
        assert!((w0 + w1 - 1.0).abs() < 1e-4);

        let end = start + SLIDE_DURATION + Duration::from_millis(10);
        assert_eq!(state.selection_weight(0, Some(1), end), 0.0);
        assert_eq!(state.selection_weight(1, Some(1), end), 1.0);

        // Simulate fade-out from Some(1) to None.
        state.from_index = None;
        state.from_bounds = None;
        state.fade_out_index = Some(1);
        state.fade_out_bounds = Some(rect1);
        state.thumb_opacity.go_mut(false, end);

        let fade_mid = end + FADE_DURATION / 2;
        let alpha_mid = state.thumb_alpha(fade_mid);
        assert!(alpha_mid > 0.0 && alpha_mid < 1.0);
        assert_eq!(state.current_thumb_bounds(None, fade_mid), Some(rect1));
        assert_eq!(state.selection_weight(1, None, fade_mid), alpha_mid);

        let fade_end = end + FADE_DURATION + Duration::from_millis(10);
        assert_eq!(state.thumb_alpha(fade_end), 0.0);
        assert_eq!(state.current_thumb_bounds(None, fade_end), None);
    }

    #[test]
    fn segment_at_x_projects_and_clamps_for_drag() {
        let mut state = State::<()>::new(Some(0));
        state.segment_bounds = vec![
            Rectangle::new(iced_core::Point::new(3.0, 3.0), LayoutSize::new(40.0, 24.0)),
            Rectangle::new(
                iced_core::Point::new(43.0, 3.0),
                LayoutSize::new(60.0, 24.0),
            ),
            Rectangle::new(
                iced_core::Point::new(103.0, 3.0),
                LayoutSize::new(50.0, 24.0),
            ),
        ];

        let origin_x = 100.0;
        assert_eq!(state.segment_at_x(origin_x, 80.0), Some(0));
        assert_eq!(state.segment_at_x(origin_x, 120.0), Some(0));
        assert_eq!(state.segment_at_x(origin_x, 150.0), Some(1));
        assert_eq!(state.segment_at_x(origin_x, 210.0), Some(2));
        assert_eq!(state.segment_at_x(origin_x, 400.0), Some(2));
    }
}
