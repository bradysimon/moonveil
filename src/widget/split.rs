//! Resizable split view with a draggable, animated divider between two panes.
//!
//! A [`Split`] arranges a `start` pane and an `end` pane either side by side
//! ([`Axis::Horizontal`], separated by a vertical divider) or stacked top to
//! bottom ([`Axis::Vertical`], separated by a horizontal divider).
//!
//! By default a [`Split`] manages its own divider position (uncontrolled).
//! Call [`Split::split_at`] together with [`Split::on_drag`] to control the
//! split position from application state.

use crate::{Element, Theme, token::Surface};
use iced_core::{
    Animation, Background, Border, Color, Event, Layout, Length, Pixels, Point, Rectangle, Shell,
    Size, Vector, Widget, animation, border, layout, mouse, overlay, renderer,
    time::{Duration, Instant},
    touch,
    widget::{self, Operation, Tree, tree},
    window,
};
use std::ops::{Range, RangeFrom, RangeFull, RangeInclusive, RangeTo, RangeToInclusive};

/// Duration of the divider hover highlight transition.
const HOVER_DURATION: Duration = Duration::from_millis(140);

/// Duration of the divider active-drag highlight transition.
const DRAG_DURATION: Duration = Duration::from_millis(120);

/// Maximum interval between two presses to count as a double-click reset.
const DOUBLE_CLICK_DURATION: Duration = Duration::from_millis(400);

/// Maximum pointer movement in logical pixels allowed during a double-click.
const DOUBLE_CLICK_LEEWAY: f32 = 3.0;

/// Default interactive hit-target thickness around the divider in logical pixels.
const DEFAULT_HIT_SIZE: f32 = 12.0;

/// Default relative split ratio when uncontrolled.
const DEFAULT_RELATIVE_SPLIT: f32 = 0.5;

/// Default pixel split size for [`Strategy::Start`] or [`Strategy::End`] when uncontrolled.
const DEFAULT_PIXEL_SPLIT: f32 = 240.0;

/// Creates a horizontal [`Split`] with `start` on the left and `end` on the right,
/// separated by a vertical draggable divider.
pub fn split<'a, Message, Renderer>(
    start: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    end: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
) -> Split<'a, Message, Renderer>
where
    Renderer: iced_core::Renderer + 'a,
{
    Split::new(start, end)
}

/// Creates a horizontal [`Split`] (left and right panes, vertical divider).
pub fn horizontal<'a, Message, Renderer>(
    start: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    end: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
) -> Split<'a, Message, Renderer>
where
    Renderer: iced_core::Renderer + 'a,
{
    Split::new(start, end).axis(Axis::Horizontal)
}

/// Creates a vertical [`Split`] (top and bottom panes, horizontal divider).
pub fn vertical<'a, Message, Renderer>(
    start: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    end: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
) -> Split<'a, Message, Renderer>
where
    Renderer: iced_core::Renderer + 'a,
{
    Split::new(start, end).axis(Axis::Vertical)
}

/// The layout direction along which the two panes are arranged.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Panes are arranged left to right, separated by a vertical divider.
    #[default]
    Horizontal,
    /// Panes are arranged top to bottom, separated by a horizontal divider.
    Vertical,
}

/// How the split position value is interpreted and preserved across container resizes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    /// The split position is a fraction (`0.0..=1.0`) of the available pane space.
    ///
    /// Both panes scale proportionally when the container is resized.
    #[default]
    Relative,
    /// The split position is the pixel size of the `start` (left or top) pane.
    ///
    /// The `start` pane keeps its size when the container is resized, while `end`
    /// absorbs the difference. Ideal for sidebars and navigation rails.
    Start,
    /// The split position is the pixel size of the `end` (right or bottom) pane.
    ///
    /// The `end` pane keeps its size when the container is resized, while `start`
    /// absorbs the difference. Ideal for trailing inspectors and bottom consoles.
    End,
}

/// Size constraints for a [`Split`] pane along the split axis, in logical pixels.
///
/// Standard Rust ranges over `f32`, `u32`, or [`Pixels`] convert into [`Limits`],
/// such as `180..=360`, `260.0..`, `..=400`, or `..`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Minimum pane size in logical pixels.
    pub min: f32,
    /// Optional maximum pane size in logical pixels.
    pub max: Option<f32>,
}

impl Limits {
    /// Unbounded pane size limits (`min = 0.0`, `max = None`).
    pub const NONE: Self = Self {
        min: 0.0,
        max: None,
    };

    /// Sets the minimum pane size in logical pixels.
    #[must_use]
    pub fn min(mut self, min: impl Into<Pixels>) -> Self {
        self.min = min.into().0.max(0.0);
        self
    }

    /// Sets the maximum pane size in logical pixels.
    #[must_use]
    pub fn max(mut self, max: impl Into<Pixels>) -> Self {
        self.max = Some(max.into().0.max(0.0));
        self
    }
}

impl<T: Into<Pixels>> From<RangeInclusive<T>> for Limits {
    fn from(range: RangeInclusive<T>) -> Self {
        let (min, max) = range.into_inner();
        Self {
            min: min.into().0.max(0.0),
            max: Some(max.into().0.max(0.0)),
        }
    }
}

impl<T: Into<Pixels>> From<Range<T>> for Limits {
    fn from(range: Range<T>) -> Self {
        Self {
            min: range.start.into().0.max(0.0),
            max: Some(range.end.into().0.max(0.0)),
        }
    }
}

impl<T: Into<Pixels>> From<RangeFrom<T>> for Limits {
    fn from(range: RangeFrom<T>) -> Self {
        Self {
            min: range.start.into().0.max(0.0),
            max: None,
        }
    }
}

impl<T: Into<Pixels>> From<RangeToInclusive<T>> for Limits {
    fn from(range: RangeToInclusive<T>) -> Self {
        Self {
            min: 0.0,
            max: Some(range.end.into().0.max(0.0)),
        }
    }
}

impl<T: Into<Pixels>> From<RangeTo<T>> for Limits {
    fn from(range: RangeTo<T>) -> Self {
        Self {
            min: 0.0,
            max: Some(range.end.into().0.max(0.0)),
        }
    }
}

impl From<RangeFull> for Limits {
    fn from(_: RangeFull) -> Self {
        Self::NONE
    }
}

/// A resizable two-pane split view with an animated draggable divider.
pub struct Split<'a, Message, Renderer = iced_widget::Renderer> {
    start: Element<'a, Message, Renderer>,
    end: Element<'a, Message, Renderer>,
    axis: Axis,
    strategy: Strategy,
    split_at: Option<f32>,
    default_split_at: Option<f32>,
    start_limits: Limits,
    end_limits: Limits,
    divider_thickness: Option<f32>,
    hit_size: f32,
    width: Option<Length>,
    height: Option<Length>,
    disabled: bool,
    animated: bool,
    on_drag: Option<Box<dyn Fn(f32) -> Message + 'a>>,
    on_drag_end: Option<Box<dyn Fn(f32) -> Message + 'a>>,
    class: Class<'a>,
}

impl<'a, Message, Renderer> Split<'a, Message, Renderer>
where
    Renderer: iced_core::Renderer + 'a,
{
    /// Creates a new [`Split`] with the given `start` and `end` panes.
    pub fn new(
        start: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
        end: impl iced_core::Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            start: iced_core::Widget::_boxed(start),
            end: iced_core::Widget::_boxed(end),
            axis: Axis::default(),
            strategy: Strategy::default(),
            split_at: None,
            default_split_at: None,
            start_limits: Limits::NONE,
            end_limits: Limits::NONE,
            divider_thickness: None,
            hit_size: DEFAULT_HIT_SIZE,
            width: None,
            height: None,
            disabled: false,
            animated: true,
            on_drag: None,
            on_drag_end: None,
            class: Class::default(),
        }
    }

    /// Sets the layout [`Axis`] of the split view.
    #[must_use]
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the sizing [`Strategy`] used to interpret the split position.
    #[must_use]
    pub fn strategy(mut self, strategy: Strategy) -> Self {
        self.strategy = strategy;
        self
    }

    /// Controls the split position from application state.
    ///
    /// Interpreted according to [`Strategy`]: a `0.0..=1.0` ratio for
    /// [`Strategy::Relative`], or logical pixels for [`Strategy::Start`] /
    /// [`Strategy::End`]. Pair with [`Split::on_drag`] to update state as the
    /// user drags the divider.
    #[must_use]
    pub fn split_at(mut self, position: f32) -> Self {
        self.split_at = Some(position);
        self
    }

    /// Sets the default split position.
    ///
    /// Used as the initial position when uncontrolled, and as the target
    /// position when the user double-clicks the divider to reset it.
    #[must_use]
    pub fn default_split_at(mut self, position: f32) -> Self {
        self.default_split_at = Some(position);
        self
    }

    /// Sets the size [`Limits`] of the `start` pane along the split axis.
    ///
    /// Accepts [`Limits`] or any standard Rust range over `f32`, `u32`, or
    /// [`Pixels`] (for example `180..=360`, `260.0..`, `..=400`, or `..`).
    #[must_use]
    pub fn start(mut self, limits: impl Into<Limits>) -> Self {
        self.start_limits = limits.into();
        self
    }

    /// Sets the size [`Limits`] of the `end` pane along the split axis.
    ///
    /// Accepts [`Limits`] or any standard Rust range over `f32`, `u32`, or
    /// [`Pixels`] (for example `260..`, `200.0..=600.0`, `..=500`, or `..`).
    #[must_use]
    pub fn end(mut self, limits: impl Into<Limits>) -> Self {
        self.end_limits = limits.into();
        self
    }

    /// Sets the minimum size of the `start` pane in logical pixels.
    #[must_use]
    pub fn min_start(mut self, min: impl Into<Pixels>) -> Self {
        self.start_limits.min = min.into().0.max(0.0);
        self
    }

    /// Sets the maximum size of the `start` pane in logical pixels.
    #[must_use]
    pub fn max_start(mut self, max: impl Into<Pixels>) -> Self {
        self.start_limits.max = Some(max.into().0.max(0.0));
        self
    }

    /// Sets the minimum size of the `end` pane in logical pixels.
    #[must_use]
    pub fn min_end(mut self, min: impl Into<Pixels>) -> Self {
        self.end_limits.min = min.into().0.max(0.0);
        self
    }

    /// Sets the maximum size of the `end` pane in logical pixels.
    #[must_use]
    pub fn max_end(mut self, max: impl Into<Pixels>) -> Self {
        self.end_limits.max = Some(max.into().0.max(0.0));
        self
    }

    /// Sets the layout thickness of the divider gutter between panes in logical pixels.
    ///
    /// When omitted, each [`Variant`] chooses a natural default (`0.0` px for
    /// [`Variant::Flat`] and [`Variant::Ghost`], `1.0` px for [`Variant::Hairline`],
    /// `8.0` px for [`Variant::Track`], and `9.0` px for [`Variant::Handle`]).
    #[must_use]
    pub fn divider_thickness(mut self, thickness: impl Into<Pixels>) -> Self {
        self.divider_thickness = Some(thickness.into().0.max(0.0));
        self
    }

    /// Sets the interactive hit-target thickness around the divider in logical pixels.
    ///
    /// Defaults to `12.0` px so thin hairline dividers remain easy to grab.
    #[must_use]
    pub fn hit_size(mut self, size: impl Into<Pixels>) -> Self {
        self.hit_size = size.into().0.max(1.0);
        self
    }

    /// Sets the width of the [`Split`].
    ///
    /// Defaults to [`Length::Fill`] for [`Axis::Horizontal`], or inherits from
    /// the panes starting from [`Length::Fit`] for [`Axis::Vertical`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Sets the height of the [`Split`].
    ///
    /// Defaults to [`Length::Fill`] for [`Axis::Vertical`], or inherits from
    /// the panes starting from [`Length::Fit`] for [`Axis::Horizontal`].
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Disables dragging and hover feedback on the divider.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Enables or disables built-in hover and drag highlight animations.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets a callback invoked continuously while the user drags the divider.
    ///
    /// The passed value is clamped to the active constraints and expressed in
    /// the units of [`Strategy`].
    #[must_use]
    pub fn on_drag(mut self, on_drag: impl Fn(f32) -> Message + 'a) -> Self {
        self.on_drag = Some(Box::new(on_drag));
        self
    }

    /// Sets a callback invoked once when the user finishes dragging the divider.
    #[must_use]
    pub fn on_drag_end(mut self, on_drag_end: impl Fn(f32) -> Message + 'a) -> Self {
        self.on_drag_end = Some(Box::new(on_drag_end));
        self
    }

    /// Sets a custom style function for the [`Split`] divider.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the style class of the [`Split`] divider.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn is_flat(&self) -> bool {
        matches!(self.class, Class::Variant(Variant::Flat))
    }

    fn resolved_size(&self) -> Size<Length> {
        let start = self.start.size();
        let end = self.end.size();

        match self.axis {
            Axis::Horizontal => Size {
                width: self.width.unwrap_or(Length::Fill),
                height: self
                    .height
                    .unwrap_or_else(|| Length::Fit.cross(start.height).cross(end.height)),
            },
            Axis::Vertical => Size {
                width: self
                    .width
                    .unwrap_or_else(|| Length::Fit.cross(start.width).cross(end.width)),
                height: self.height.unwrap_or(Length::Fill),
            },
        }
    }

    fn should_animate(&self) -> bool {
        self.animated && !self.is_flat()
    }

    fn effective_divider_thickness(&self) -> f32 {
        if let Some(thickness) = self.divider_thickness {
            return thickness;
        }

        match self.class {
            Class::Variant(Variant::Flat | Variant::Ghost) => 0.0,
            Class::Variant(Variant::Hairline) | Class::Custom(_) => 1.0,
            Class::Variant(Variant::Track) => 8.0,
            Class::Variant(Variant::Handle) => 9.0,
        }
    }

    fn default_position(&self) -> f32 {
        if let Some(position) = self.default_split_at {
            return position;
        }

        match self.strategy {
            Strategy::Relative => DEFAULT_RELATIVE_SPLIT,
            Strategy::Start | Strategy::End => DEFAULT_PIXEL_SPLIT,
        }
    }

    fn initial_position(&self) -> f32 {
        self.split_at.unwrap_or_else(|| self.default_position())
    }

    fn reset_target(&self) -> Option<f32> {
        if self.split_at.is_some() {
            self.default_split_at
        } else {
            Some(self.default_position())
        }
    }

    fn clamp_position(&self, available: f32, position: f32) -> f32 {
        if available <= 0.0 {
            return position;
        }

        let (start_size, _) = self.resolve_pane_sizes(available, position);
        self.position_from_start(start_size, available)
    }

    fn resolve_pane_sizes(&self, available: f32, position: f32) -> (f32, f32) {
        if available <= 0.0 {
            return (0.0, 0.0);
        }

        let raw_start = match self.strategy {
            Strategy::Relative => available * position.clamp(0.0, 1.0),
            Strategy::Start => position,
            Strategy::End => available - position,
        };

        let start = self.clamp_start_size(available, raw_start);
        let end = (available - start).max(0.0);
        (start, end)
    }

    fn clamp_start_size(&self, available: f32, desired_start: f32) -> f32 {
        if available <= 0.0 {
            return 0.0;
        }

        let min_s = self.start_limits.min.max(0.0);
        let min_e = self.end_limits.min.max(0.0);

        let low_from_max_end = self
            .end_limits
            .max
            .map_or(0.0, |max_e| (available - max_e.max(0.0)).max(0.0));
        let high_from_max_start = self
            .start_limits
            .max
            .map_or(available, |max_s| max_s.max(0.0).min(available));

        let low = min_s.max(low_from_max_end);
        let high = (available - min_e).max(0.0).min(high_from_max_start);

        if low > high {
            if min_s + min_e > 0.0 {
                (available * (min_s / (min_s + min_e))).clamp(0.0, available)
            } else {
                high.clamp(0.0, available)
            }
        } else {
            desired_start.clamp(low, high)
        }
    }

    fn position_from_start(&self, start_size: f32, available: f32) -> f32 {
        match self.strategy {
            Strategy::Relative => {
                if available > 0.0 {
                    (start_size / available).clamp(0.0, 1.0)
                } else {
                    DEFAULT_RELATIVE_SPLIT
                }
            }
            Strategy::Start => start_size,
            Strategy::End => (available - start_size).max(0.0),
        }
    }

    fn divider_hit_bounds(&self, bounds: Rectangle, state: &State) -> Rectangle {
        self.divider_hit_bounds_at(bounds, state.start_size, state.divider_gap)
    }

    fn divider_hit_bounds_at(
        &self,
        bounds: Rectangle,
        start_size: f32,
        divider_gap: f32,
    ) -> Rectangle {
        let divider_center = start_size + divider_gap * 0.5;
        let hit_thickness = divider_gap.max(self.hit_size);

        match self.axis {
            Axis::Horizontal => {
                let width = hit_thickness.min(bounds.width);
                let x = (divider_center - width * 0.5).clamp(0.0, (bounds.width - width).max(0.0));
                Rectangle {
                    x: bounds.x + x,
                    y: bounds.y,
                    width,
                    height: bounds.height,
                }
            }
            Axis::Vertical => {
                let height = hit_thickness.min(bounds.height);
                let y =
                    (divider_center - height * 0.5).clamp(0.0, (bounds.height - height).max(0.0));
                Rectangle {
                    x: bounds.x,
                    y: bounds.y + y,
                    width: bounds.width,
                    height,
                }
            }
        }
    }

    fn child_cursor(
        &self,
        cursor: mouse::Cursor,
        hit_bounds: Rectangle,
        state: &State,
    ) -> mouse::Cursor {
        if !self.disabled && (state.is_dragging || cursor.is_over(hit_bounds)) {
            mouse::Cursor::Unavailable
        } else {
            cursor
        }
    }
}

/// The interaction status of a [`Split`] divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The divider is idle.
    Active,
    /// The pointer is hovering over the divider hit area.
    Hovered,
    /// The user is actively dragging the divider.
    Dragged,
    /// Resizing is disabled.
    Disabled,
}

/// The visual appearance of a [`Split`] divider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Optional background fill drawn across the divider gutter.
    pub background: Option<Background>,
    /// The color of the divider line.
    pub line_color: Color,
    /// The thickness of the divider line in logical pixels.
    pub line_width: f32,
    /// Optional centered grip handle color.
    pub handle_color: Option<Color>,
    /// Cross-axis thickness of the grip handle in logical pixels.
    pub handle_thickness: f32,
    /// Length of the grip handle along the divider in logical pixels.
    pub handle_length: f32,
    /// Corner radius of the grip handle.
    pub handle_radius: border::Radius,
}

/// A custom split divider style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A split divider style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A crisp 1px hairline that stays quiet at rest and emphasizes on interaction.
    /// Ideal for sidebars and primary workspace splits.
    #[default]
    Hairline,
    /// An open gutter with a centered pill grip. Ideal for side-by-side panels
    /// and editor/preview panes.
    Handle,
    /// A recessed track with a subtle separator and centered grip.
    Track,
    /// Invisible at rest, revealing a clean line on hover and drag.
    Ghost,
    /// Draws nothing and does not animate; provides an invisible resize target
    /// with zero visual chrome.
    Flat,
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

/// The theme catalog used to style a [`Split`].
pub trait Catalog: Sized {
    /// The split style class type.
    type Class<'a>;

    /// Returns the default split class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a split class into a [`Style`] for the given [`Status`].
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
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
}

/// Returns the style for a built-in split variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    let appearance = theme.appearance();
    let colors = theme.colors();
    let pill_radius: border::Radius = appearance.radius.full.into();
    let hairline = appearance.border.hairline;
    let focus_width = appearance.border.focus;

    match variant {
        Variant::Hairline => {
            let (line_color, line_width) = match status {
                Status::Active | Status::Disabled => (colors.borders.subtle, hairline),
                Status::Hovered => (colors.borders.standard, hairline),
                Status::Dragged => (colors.accent.indicator, focus_width),
            };

            Style {
                background: None,
                line_color: line_color.into(),
                line_width,
                handle_color: None,
                handle_thickness: 0.0,
                handle_length: 0.0,
                handle_radius: pill_radius,
            }
        }
        Variant::Handle => {
            let (handle_color, handle_length) = match status {
                Status::Active => (colors.borders.strong, 28.0),
                Status::Hovered => (colors.content.secondary, 32.0),
                Status::Dragged => (colors.accent.indicator, 36.0),
                Status::Disabled => (colors.content.disabled, 24.0),
            };

            Style {
                background: None,
                line_color: Color::TRANSPARENT,
                line_width: 0.0,
                handle_color: Some(handle_color.into()),
                handle_thickness: 3.0,
                handle_length,
                handle_radius: pill_radius,
            }
        }
        Variant::Track => {
            let (line_color, handle_color, handle_length) = match status {
                Status::Active => (colors.borders.subtle, colors.borders.strong, 24.0),
                Status::Hovered => (colors.borders.standard, colors.content.secondary, 28.0),
                Status::Dragged => (colors.borders.strong, colors.accent.indicator, 32.0),
                Status::Disabled => (colors.borders.subtle, colors.content.disabled, 24.0),
            };

            Style {
                background: Some(Background::Color(theme.surface(Surface::Inset).into())),
                line_color: line_color.into(),
                line_width: hairline,
                handle_color: Some(handle_color.into()),
                handle_thickness: 3.0,
                handle_length,
                handle_radius: pill_radius,
            }
        }
        Variant::Ghost => match status {
            Status::Active | Status::Disabled => Style {
                background: None,
                line_color: Color::TRANSPARENT,
                line_width: 0.0,
                handle_color: None,
                handle_thickness: 0.0,
                handle_length: 0.0,
                handle_radius: pill_radius,
            },
            Status::Hovered => Style {
                background: None,
                line_color: colors.borders.standard.into(),
                line_width: hairline,
                handle_color: None,
                handle_thickness: 0.0,
                handle_length: 0.0,
                handle_radius: pill_radius,
            },
            Status::Dragged => Style {
                background: None,
                line_color: colors.accent.indicator.into(),
                line_width: focus_width,
                handle_color: None,
                handle_thickness: 0.0,
                handle_length: 0.0,
                handle_radius: pill_radius,
            },
        },
        Variant::Flat => Style {
            background: None,
            line_color: Color::TRANSPARENT,
            line_width: 0.0,
            handle_color: None,
            handle_thickness: 0.0,
            handle_length: 0.0,
            handle_radius: pill_radius,
        },
    }
}

struct State {
    position: f32,
    start_size: f32,
    end_size: f32,
    divider_gap: f32,
    available: f32,
    is_hovered: bool,
    is_dragging: bool,
    did_drag: bool,
    drag_offset: f32,
    press_origin: Option<Point>,
    last_click: Option<(Point, Instant)>,
    last_emitted: Option<f32>,
    hover: Animation<bool>,
    drag: Animation<bool>,
    now: Instant,
}

impl State {
    fn new(position: f32) -> Self {
        Self {
            position,
            start_size: 0.0,
            end_size: 0.0,
            divider_gap: 0.0,
            available: 0.0,
            is_hovered: false,
            is_dragging: false,
            did_drag: false,
            drag_offset: 0.0,
            press_origin: None,
            last_click: None,
            last_emitted: None,
            hover: new_hover_animation(false),
            drag: new_drag_animation(false),
            now: Instant::now(),
        }
    }

    fn set_hovered(&mut self, hovered: bool, animated: bool, now: Instant) -> bool {
        if self.is_hovered == hovered {
            return false;
        }
        self.is_hovered = hovered;
        self.now = now;
        if animated {
            self.hover.go_mut(hovered, now);
        } else {
            self.hover = new_hover_animation(hovered);
        }
        true
    }

    fn set_dragging(&mut self, dragging: bool, animated: bool, now: Instant) -> bool {
        if self.is_dragging == dragging {
            return false;
        }
        self.is_dragging = dragging;
        self.now = now;
        if animated {
            self.drag.go_mut(dragging, now);
        } else {
            self.drag = new_drag_animation(dragging);
        }
        true
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.hover.is_animating(now) || self.drag.is_animating(now)
    }
}

fn new_hover_animation(is_hovered: bool) -> Animation<bool> {
    Animation::new(is_hovered)
        .duration(HOVER_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn new_drag_animation(is_dragging: bool) -> Animation<bool> {
    Animation::new(is_dragging)
        .duration(DRAG_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

impl<Message, Renderer> widget::Meta for Split<'_, Message, Renderer> where
    Renderer: iced_core::Renderer
{
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Split<'_, Message, Renderer>
where
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.initial_position()))
    }

    fn size(&self) -> Size<Length> {
        self.resolved_size()
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();

        if let Some(controlled) = self.split_at {
            state.position = controlled;
        }

        if self.disabled || self.is_flat() {
            state.is_hovered = false;
            if self.disabled {
                state.is_dragging = false;
                state.did_drag = false;
                state.press_origin = None;
                state.last_click = None;
            }
            if state.hover.value() {
                state.hover = new_hover_animation(false);
            }
            if state.drag.value() {
                state.drag = new_drag_animation(false);
            }
        }

        tree.diff_children(&mut [&mut self.start, &mut self.end]);
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let size = self.resolved_size();
        let limits = limits.width(size.width).height(size.height);
        let state = tree.state.downcast_mut::<State>();

        let position = self.split_at.unwrap_or(state.position);
        let divider_gap = self.effective_divider_thickness();

        let axis_total = match self.axis {
            Axis::Horizontal => {
                if limits.max.width.is_finite() {
                    limits.max.width
                } else {
                    limits.min.width
                }
            }
            Axis::Vertical => {
                if limits.max.height.is_finite() {
                    limits.max.height
                } else {
                    limits.min.height
                }
            }
        };
        let effective_gap = divider_gap.min(axis_total);
        let available = (axis_total - effective_gap).max(0.0);
        let (start_size, end_size) = self.resolve_pane_sizes(available, position);

        state.start_size = start_size;
        state.end_size = end_size;
        state.divider_gap = effective_gap;
        state.available = available;

        let (start_limits, end_limits, end_translation) = match self.axis {
            Axis::Horizontal => (
                layout::Limits::with_flags(
                    Size::new(start_size, limits.min.height),
                    Size::new(start_size, limits.max.height),
                    Size::new(false, limits.compression.height),
                    Size::new(false, limits.infinite.height),
                ),
                layout::Limits::with_flags(
                    Size::new(end_size, limits.min.height),
                    Size::new(end_size, limits.max.height),
                    Size::new(false, limits.compression.height),
                    Size::new(false, limits.infinite.height),
                ),
                Vector::new(start_size + effective_gap, 0.0),
            ),
            Axis::Vertical => (
                layout::Limits::with_flags(
                    Size::new(limits.min.width, start_size),
                    Size::new(limits.max.width, start_size),
                    Size::new(limits.compression.width, false),
                    Size::new(limits.infinite.width, false),
                ),
                layout::Limits::with_flags(
                    Size::new(limits.min.width, end_size),
                    Size::new(limits.max.width, end_size),
                    Size::new(limits.compression.width, false),
                    Size::new(limits.infinite.width, false),
                ),
                Vector::new(0.0, start_size + effective_gap),
            ),
        };

        tree.children.resize_with(2, Tree::empty);

        self.start
            .layout(&mut tree.children[0], renderer, &start_limits);
        tree.children[0].translation = Vector::ZERO;

        self.end
            .layout(&mut tree.children[1], renderer, &end_limits);
        tree.children[1].translation = end_translation;

        let intrinsic = match self.axis {
            Axis::Horizontal => Size::new(
                start_size + effective_gap + end_size,
                tree.children[0]
                    .size
                    .height
                    .max(tree.children[1].size.height),
            ),
            Axis::Vertical => Size::new(
                tree.children[0].size.width.max(tree.children[1].size.width),
                start_size + effective_gap + end_size,
            ),
        };

        tree.size = limits.resolve(size.width, size.height, intrinsic);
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
        let state = tree.state.downcast_mut::<State>();
        let hit_bounds = self.divider_hit_bounds(bounds, state);

        // Handle active dragging exclusively so child widgets do not capture pointer motion.
        if state.is_dragging && !self.disabled {
            match event {
                Event::Mouse(mouse::Event::CursorMoved { .. })
                | Event::Touch(touch::Event::FingerMoved { .. }) => {
                    if let Some(position) = cursor.observe().position() {
                        if state
                            .press_origin
                            .is_some_and(|origin| origin.distance(position) > DOUBLE_CLICK_LEEWAY)
                        {
                            state.last_click = None;
                        }

                        let pointer_axis = match self.axis {
                            Axis::Horizontal => position.x - bounds.x,
                            Axis::Vertical => position.y - bounds.y,
                        };
                        let desired_center = pointer_axis - state.drag_offset;
                        let desired_start = desired_center - state.divider_gap * 0.5;
                        let clamped_start = self.clamp_start_size(state.available, desired_start);
                        let next_position =
                            self.position_from_start(clamped_start, state.available);

                        let changed = state
                            .last_emitted
                            .is_none_or(|prev| (prev - next_position).abs() > 1e-4);

                        if self.split_at.is_none() {
                            state.position = next_position;
                        }

                        if changed {
                            state.did_drag = true;
                            state.last_emitted = Some(next_position);
                            if let Some(on_drag) = &self.on_drag {
                                shell.publish(on_drag(next_position));
                            }
                            shell.invalidate_layout();
                        }

                        shell.request_redraw();
                    }

                    shell.capture_event();
                    return;
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerLifted { .. })
                | Event::Touch(touch::Event::FingerLost { .. }) => {
                    let now = Instant::now();
                    let flat = self.is_flat();
                    let animated = self.should_animate();
                    let did_drag = state.did_drag;
                    state.did_drag = false;
                    state.press_origin = None;
                    state.set_dragging(false, animated, now);
                    let hovered = !flat && cursor.is_over(hit_bounds);
                    state.set_hovered(hovered, animated, now);

                    let final_value = state
                        .last_emitted
                        .unwrap_or_else(|| self.split_at.unwrap_or(state.position));
                    state.last_emitted = None;

                    if did_drag && let Some(on_drag_end) = &self.on_drag_end {
                        shell.publish(on_drag_end(final_value));
                    }

                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }
                Event::Window(window::Event::RedrawRequested(frame_now)) => {
                    state.now = *frame_now;
                    if state.is_animating(*frame_now) && bounds.intersection(viewport).is_some() {
                        shell.request_redraw();
                    }
                }
                _ => {}
            }
        }

        // Intercept press on the divider hit area before forwarding to children.
        if !self.disabled && !shell.is_event_captured() {
            let pressed_point = match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerPressed { .. }) => {
                    cursor.position().filter(|p| hit_bounds.contains(*p))
                }
                _ => None,
            };

            if let Some(point) = pressed_point {
                let now = Instant::now();
                let flat = self.is_flat();
                let animated = self.should_animate();
                let reset_target = self.reset_target();
                let is_double_click = state.last_click.is_some_and(|(prev_point, prev_time)| {
                    now.saturating_duration_since(prev_time) <= DOUBLE_CLICK_DURATION
                        && prev_point.distance(point) <= DOUBLE_CLICK_LEEWAY
                });

                if is_double_click && let Some(target) = reset_target {
                    state.last_click = None;
                    state.press_origin = None;
                    state.did_drag = false;

                    let clamped = self.clamp_position(state.available, target);
                    if self.split_at.is_none() {
                        state.position = target;
                    }

                    if !flat {
                        let (next_start, _) = self.resolve_pane_sizes(state.available, target);
                        let next_hit_bounds =
                            self.divider_hit_bounds_at(bounds, next_start, state.divider_gap);
                        state.set_hovered(next_hit_bounds.contains(point), animated, now);
                    }

                    if let Some(on_drag) = &self.on_drag {
                        shell.publish(on_drag(clamped));
                    }
                    if let Some(on_drag_end) = &self.on_drag_end {
                        shell.publish(on_drag_end(clamped));
                    }

                    shell.invalidate_layout();
                    shell.capture_event();
                    shell.request_redraw();
                    return;
                }

                state.last_click = reset_target.map(|_| (point, now));
                state.press_origin = Some(point);
                state.did_drag = false;

                let now = Instant::now();
                let flat = self.is_flat();
                let animated = self.should_animate();
                let pointer_axis = match self.axis {
                    Axis::Horizontal => point.x - bounds.x,
                    Axis::Vertical => point.y - bounds.y,
                };
                let divider_center = state.start_size + state.divider_gap * 0.5;
                state.drag_offset = pointer_axis - divider_center;
                state.last_emitted = Some(self.split_at.unwrap_or(state.position));
                if !flat {
                    state.set_hovered(true, animated, now);
                }
                state.set_dragging(true, animated, now);

                shell.capture_event();
                if !flat {
                    shell.request_redraw();
                }
                return;
            }
        }

        // Forward events to start and end panes, hiding the cursor while the
        // divider owns pointer interaction (dragging or hovering its hit area).
        let child_cursor = self.child_cursor(cursor, hit_bounds, state);
        let (start_bounds, end_bounds) = pane_bounds(bounds, self.axis, state);
        let [start_tree, end_tree] = &mut tree.children[..2] else {
            return;
        };

        let start_layout =
            Layout::new(start_tree.size).move_to(bounds.position() + start_tree.translation);
        let start_viewport = viewport.intersection(&start_bounds).unwrap_or_default();
        self.start.update(
            start_tree,
            event,
            start_layout,
            child_cursor,
            renderer,
            shell,
            &start_viewport,
        );

        let end_layout =
            Layout::new(end_tree.size).move_to(bounds.position() + end_tree.translation);
        let end_viewport = viewport.intersection(&end_bounds).unwrap_or_default();
        self.end.update(
            end_tree,
            event,
            end_layout,
            child_cursor,
            renderer,
            shell,
            &end_viewport,
        );

        // 4. Update hover animation when pointer enters or leaves the divider hit area.
        if !self.is_flat() {
            let hovered = !self.disabled && (state.is_dragging || cursor.is_over(hit_bounds));
            if state.is_hovered != hovered {
                let now = Instant::now();
                if state.set_hovered(hovered, self.should_animate(), now) {
                    shell.request_redraw();
                }
            }
        }

        // 5. Advance animations on RedrawRequested.
        if let Event::Window(window::Event::RedrawRequested(frame_now)) = event {
            state.now = *frame_now;
            if state.is_animating(*frame_now) && bounds.intersection(viewport).is_some() {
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
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<State>();
        let hit_bounds = self.divider_hit_bounds(bounds, state);

        if !self.disabled && (state.is_dragging || cursor.is_over(hit_bounds)) {
            return match self.axis {
                Axis::Horizontal => mouse::Interaction::ResizingHorizontally,
                Axis::Vertical => mouse::Interaction::ResizingVertically,
            };
        }

        let [start_tree, end_tree] = &tree.children[..2] else {
            return mouse::Interaction::None;
        };

        let start_layout =
            Layout::new(start_tree.size).move_to(bounds.position() + start_tree.translation);
        let start_interaction =
            self.start
                .mouse_interaction(start_tree, start_layout, cursor, viewport, renderer);
        if start_interaction != mouse::Interaction::None {
            return start_interaction;
        }

        let end_layout =
            Layout::new(end_tree.size).move_to(bounds.position() + end_tree.translation);
        self.end
            .mouse_interaction(end_tree, end_layout, cursor, viewport, renderer)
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

        let state = tree.state.downcast_ref::<State>();
        let hit_bounds = self.divider_hit_bounds(bounds, state);
        let child_cursor = self.child_cursor(cursor, hit_bounds, state);
        let (start_bounds, end_bounds) = pane_bounds(bounds, self.axis, state);
        let [start_tree, end_tree] = &tree.children[..2] else {
            return;
        };

        // 1. Draw start pane clipped to its bounds.
        if start_bounds.width > 0.0
            && start_bounds.height > 0.0
            && let Some(clip) = viewport.intersection(&start_bounds)
        {
            let start_layout =
                Layout::new(start_tree.size).move_to(bounds.position() + start_tree.translation);
            renderer.with_layer(clip, |renderer| {
                self.start.draw(
                    start_tree,
                    renderer,
                    theme,
                    defaults,
                    start_layout,
                    child_cursor,
                    &clip,
                );
            });
        }

        // 2. Draw end pane clipped to its bounds.
        if end_bounds.width > 0.0
            && end_bounds.height > 0.0
            && let Some(clip) = viewport.intersection(&end_bounds)
        {
            let end_layout =
                Layout::new(end_tree.size).move_to(bounds.position() + end_tree.translation);
            renderer.with_layer(clip, |renderer| {
                self.end.draw(
                    end_tree,
                    renderer,
                    theme,
                    defaults,
                    end_layout,
                    child_cursor,
                    &clip,
                );
            });
        }

        // 3. Resolve animated divider style and draw divider on top of the seam.
        if self.is_flat() {
            return;
        }

        let style = if self.disabled {
            theme.style(&self.class, Status::Disabled)
        } else {
            let now = state.now;
            let hover_t = state.hover.interpolate(0.0_f32, 1.0_f32, now);
            let drag_t = state.drag.interpolate(0.0_f32, 1.0_f32, now);

            let active = theme.style(&self.class, Status::Active);
            let hovered_blend = if hover_t > 0.001 {
                let hovered = theme.style(&self.class, Status::Hovered);
                blend_style(active, hovered, hover_t)
            } else {
                active
            };

            if drag_t > 0.001 {
                let dragged = theme.style(&self.class, Status::Dragged);
                blend_style(hovered_blend, dragged, drag_t)
            } else {
                hovered_blend
            }
        };

        let divider_center = state.start_size + state.divider_gap * 0.5;

        let has_background = style.background.is_some() && state.divider_gap > 0.0;
        let has_line = style.line_width > 0.0 && style.line_color.a > 0.001;
        let has_handle = style.handle_color.is_some_and(|c| c.a > 0.001)
            && style.handle_thickness > 0.0
            && style.handle_length > 0.0;

        if !has_background && !has_line && !has_handle {
            return;
        }

        let Some(divider_clip) = viewport.intersection(&bounds) else {
            return;
        };

        // Draw the divider in its own layer after the panes so it always renders
        // above both pane layers (important for `divider_gap == 0.0`, e.g. `Ghost`).
        renderer.with_layer(divider_clip, |renderer| {
            // Draw optional gutter background.
            if let Some(bg) = style.background
                && state.divider_gap > 0.0
            {
                let bg_bounds = match self.axis {
                    Axis::Horizontal => Rectangle {
                        x: bounds.x + state.start_size,
                        y: bounds.y,
                        width: state.divider_gap,
                        height: bounds.height,
                    },
                    Axis::Vertical => Rectangle {
                        x: bounds.x,
                        y: bounds.y + state.start_size,
                        width: bounds.width,
                        height: state.divider_gap,
                    },
                };

                renderer.fill_quad(
                    renderer::Quad {
                        bounds: bg_bounds,
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    bg,
                );
            }

            // Draw divider line centered on the seam.
            if has_line {
                let line_bounds = match self.axis {
                    Axis::Horizontal => {
                        let width = style.line_width.min(bounds.width);
                        let max_x = (bounds.width - width).max(0.0);
                        let x = (divider_center - width * 0.5).clamp(0.0, max_x);
                        Rectangle {
                            x: bounds.x + x,
                            y: bounds.y,
                            width,
                            height: bounds.height,
                        }
                    }
                    Axis::Vertical => {
                        let height = style.line_width.min(bounds.height);
                        let max_y = (bounds.height - height).max(0.0);
                        let y = (divider_center - height * 0.5).clamp(0.0, max_y);
                        Rectangle {
                            x: bounds.x,
                            y: bounds.y + y,
                            width: bounds.width,
                            height,
                        }
                    }
                };

                renderer.fill_quad(
                    renderer::Quad {
                        bounds: line_bounds,
                        snap: style.line_width <= 1.0,
                        ..renderer::Quad::default()
                    },
                    style.line_color,
                );
            }

            // Draw optional centered grip handle.
            if let Some(handle_color) = style.handle_color
                && has_handle
            {
                let cross_length = match self.axis {
                    Axis::Horizontal => bounds.height,
                    Axis::Vertical => bounds.width,
                };
                let length = style.handle_length.min((cross_length - 8.0).max(0.0));

                if length > 0.0 {
                    let handle_bounds = match self.axis {
                        Axis::Horizontal => Rectangle {
                            x: bounds.x + divider_center - style.handle_thickness * 0.5,
                            y: bounds.y + (bounds.height - length) * 0.5,
                            width: style.handle_thickness,
                            height: length,
                        },
                        Axis::Vertical => Rectangle {
                            x: bounds.x + (bounds.width - length) * 0.5,
                            y: bounds.y + divider_center - style.handle_thickness * 0.5,
                            width: length,
                            height: style.handle_thickness,
                        },
                    };

                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: handle_bounds,
                            border: Border {
                                radius: style.handle_radius,
                                ..Border::default()
                            },
                            snap: false,
                            ..renderer::Quad::default()
                        },
                        handle_color,
                    );
                }
            }
        });
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let bounds = layout.bounds();
        let [start_tree, end_tree] = &mut tree.children[..2] else {
            return;
        };

        let start_layout =
            Layout::new(start_tree.size).move_to(bounds.position() + start_tree.translation);
        self.start
            .operate(start_tree, start_layout, viewport, renderer, operation);

        let end_layout =
            Layout::new(end_tree.size).move_to(bounds.position() + end_tree.translation);
        self.end
            .operate(end_tree, end_layout, viewport, renderer, operation);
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
        let bounds = layout.bounds();
        let [start_tree, end_tree] = &mut tree.children[..2] else {
            return Vec::new();
        };

        let start_layout =
            Layout::new(start_tree.size).move_to(bounds.position() + start_tree.translation);
        let mut overlays = self.start.overlay(
            start_tree,
            start_layout,
            renderer,
            viewport,
            translation,
            window,
        );

        let end_layout =
            Layout::new(end_tree.size).move_to(bounds.position() + end_tree.translation);
        overlays.extend(self.end.overlay(
            end_tree,
            end_layout,
            renderer,
            viewport,
            translation,
            window,
        ));

        overlays
    }
}

fn pane_bounds(bounds: Rectangle, axis: Axis, state: &State) -> (Rectangle, Rectangle) {
    match axis {
        Axis::Horizontal => (
            Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: state.start_size,
                height: bounds.height,
            },
            Rectangle {
                x: bounds.x + state.start_size + state.divider_gap,
                y: bounds.y,
                width: state.end_size,
                height: bounds.height,
            },
        ),
        Axis::Vertical => (
            Rectangle {
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: state.start_size,
            },
            Rectangle {
                x: bounds.x,
                y: bounds.y + state.start_size + state.divider_gap,
                width: bounds.width,
                height: state.end_size,
            },
        ),
    }
}

fn blend_style(from: Style, to: Style, t: f32) -> Style {
    let t = t.clamp(0.0, 1.0);

    let background = match (from.background, to.background) {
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

    let handle_color = match (from.handle_color, to.handle_color) {
        (Some(a), Some(b)) => Some(blend_color(a, b, t)),
        (None, Some(b)) => Some(Color { a: b.a * t, ..b }),
        (Some(a), None) => Some(Color {
            a: a.a * (1.0 - t),
            ..a
        }),
        (None, None) => None,
    };

    Style {
        background,
        line_color: blend_color(from.line_color, to.line_color, t),
        line_width: lerp(from.line_width, to.line_width, t),
        handle_color,
        handle_thickness: lerp(from.handle_thickness, to.handle_thickness, t),
        handle_length: lerp(from.handle_length, to.handle_length, t),
        handle_radius: to.handle_radius,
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

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Rectangle = Rectangle {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };

    fn dispatch<Message>(
        widget: &mut Split<'_, Message, ()>,
        tree: &mut Tree,
        event: &Event,
        cursor: mouse::Cursor,
    ) -> Vec<Message> {
        let mut bus = iced_core::shell::Bus::default();
        let layout = Layout::new(tree.size);
        let mut shell =
            iced_core::Shell::new(&window::Headless, iced_core::shell::Waker::noop(), &mut bus);

        widget.update(tree, event, layout, cursor, &(), &mut shell, &VIEWPORT);
        widget.layout(tree, &(), &layout::Limits::new(Size::ZERO, VIEWPORT.size()));

        bus.drain().map(|(msg, _)| msg).collect()
    }

    #[test]
    fn appearance_resolves_all_variants_and_statuses() {
        let variants = [
            Variant::Hairline,
            Variant::Handle,
            Variant::Track,
            Variant::Ghost,
            Variant::Flat,
        ];
        let statuses = [
            Status::Active,
            Status::Hovered,
            Status::Dragged,
            Status::Disabled,
        ];

        for theme in [Theme::default_dark(), Theme::default_light()] {
            for variant in variants {
                for status in statuses {
                    let style = appearance(&theme, status, variant);
                    match (variant, status) {
                        (Variant::Flat, _)
                        | (Variant::Handle, _)
                        | (Variant::Ghost, Status::Active | Status::Disabled) => {
                            assert_eq!(style.line_width, 0.0);
                            assert_eq!(style.line_color.a, 0.0);
                        }
                        _ => {
                            assert!(style.line_width > 0.0);
                            assert!(style.line_color.a > 0.0);
                        }
                    }

                    match variant {
                        Variant::Handle => {
                            assert!(style.background.is_none());
                            assert!(style.handle_color.is_some());
                            assert!(style.handle_length > 0.0);
                            assert!(style.handle_thickness > 0.0);
                        }
                        Variant::Track => {
                            assert!(style.background.is_some());
                            assert!(style.handle_color.is_some());
                            assert!(style.handle_length > 0.0);
                            assert!(style.handle_thickness > 0.0);
                        }
                        Variant::Hairline | Variant::Ghost | Variant::Flat => {
                            assert!(style.background.is_none());
                            assert!(style.handle_color.is_none());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn horizontal_layout_respects_start_strategy_and_constraints() {
        let mut widget = horizontal::<(), ()>(iced_widget::space(), iced_widget::space())
            .strategy(Strategy::Start)
            .split_at(100.0)
            .min_start(180.0)
            .max_start(360.0)
            .divider_thickness(1.0);

        let mut tree = Tree::new(&widget);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let state = tree.state.downcast_ref::<State>();
        assert_eq!(state.start_size, 180.0);
        assert_eq!(state.end_size, 800.0 - 1.0 - 180.0);
        assert_eq!(tree.children[0].translation, Vector::ZERO);
        assert_eq!(tree.children[1].translation, Vector::new(181.0, 0.0));
    }

    #[test]
    fn vertical_layout_splits_along_y_axis() {
        let mut widget = vertical::<(), ()>(iced_widget::space(), iced_widget::space())
            .strategy(Strategy::Relative)
            .split_at(0.25)
            .divider_thickness(8.0);

        let mut tree = Tree::new(&widget);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let state = tree.state.downcast_ref::<State>();
        let expected_start = (600.0 - 8.0) * 0.25;
        assert!((state.start_size - expected_start).abs() < 0.01);
        assert_eq!(
            tree.children[1].translation,
            Vector::new(0.0, expected_start + 8.0)
        );
    }

    #[test]
    fn dragging_horizontal_divider_updates_uncontrolled_position_and_clamps() {
        let mut widget = horizontal::<f32, ()>(
            iced_widget::space().height(Length::Fill),
            iced_widget::space().height(Length::Fill),
        )
        .strategy(Strategy::Start)
        .default_split_at(240.0)
        .min_start(180.0)
        .max_start(360.0)
        .divider_thickness(1.0)
        .animated(false)
        .on_drag(|pos| pos);

        let mut tree = Tree::new(&widget);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        // Grab divider at x = 240.5
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        dispatch(
            &mut widget,
            &mut tree,
            &press,
            mouse::Cursor::Available(Point::new(240.5, 300.0)),
        );
        assert!(tree.state.downcast_ref::<State>().is_dragging);

        // Drag to x = 300.5 -> start_size should become 300.0
        let move_mid = Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(300.5, 300.0),
        });
        let emitted = dispatch(
            &mut widget,
            &mut tree,
            &move_mid,
            mouse::Cursor::Available(Point::new(300.5, 300.0)),
        );
        assert_eq!(emitted.len(), 1);
        assert!((emitted[0] - 300.0).abs() < 0.01);
        assert!((tree.state.downcast_ref::<State>().start_size - 300.0).abs() < 0.01);

        // Drag past max_start -> should clamp at 360.0
        let move_far = Event::Mouse(mouse::Event::CursorMoved {
            position: Point::new(550.0, 300.0),
        });
        let emitted = dispatch(
            &mut widget,
            &mut tree,
            &move_far,
            mouse::Cursor::Available(Point::new(550.0, 300.0)),
        );
        assert_eq!(emitted.len(), 1);
        assert!((emitted[0] - 360.0).abs() < 0.01);

        // Release
        let release = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        dispatch(
            &mut widget,
            &mut tree,
            &release,
            mouse::Cursor::Available(Point::new(550.0, 300.0)),
        );
        assert!(!tree.state.downcast_ref::<State>().is_dragging);
    }

    #[test]
    fn hover_and_drag_animations_progress_when_enabled() {
        let mut state = State::new(0.5);
        let start = Instant::now();

        assert!(state.set_hovered(true, true, start));
        assert!(state.is_animating(start + Duration::from_millis(50)));
        let mid = state
            .hover
            .interpolate(0.0_f32, 1.0_f32, start + Duration::from_millis(50));
        assert!(mid > 0.0 && mid < 1.0);
        assert_eq!(
            state.hover.interpolate(
                0.0_f32,
                1.0_f32,
                start + HOVER_DURATION + Duration::from_millis(10)
            ),
            1.0
        );

        assert!(state.set_dragging(true, true, start));
        assert!(state.is_animating(start + Duration::from_millis(40)));
        assert_eq!(
            state.drag.interpolate(
                0.0_f32,
                1.0_f32,
                start + DRAG_DURATION + Duration::from_millis(10)
            ),
            1.0
        );
    }

    #[test]
    fn mouse_interaction_uses_resize_cursor_over_divider() {
        let mut horiz = horizontal::<(), ()>(
            iced_widget::space().height(Length::Fill),
            iced_widget::space().height(Length::Fill),
        )
        .strategy(Strategy::Start)
        .split_at(200.0)
        .divider_thickness(1.0);
        let mut tree = Tree::new(&horiz);
        horiz.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let interaction = horiz.mouse_interaction(
            &tree,
            Layout::new(tree.size),
            mouse::Cursor::Available(Point::new(200.5, 100.0)),
            &VIEWPORT,
            &(),
        );
        assert_eq!(interaction, mouse::Interaction::ResizingHorizontally);

        let away = horiz.mouse_interaction(
            &tree,
            Layout::new(tree.size),
            mouse::Cursor::Available(Point::new(50.0, 100.0)),
            &VIEWPORT,
            &(),
        );
        assert_eq!(away, mouse::Interaction::None);

        let mut vert = vertical::<(), ()>(
            iced_widget::space().width(Length::Fill),
            iced_widget::space().width(Length::Fill),
        )
        .strategy(Strategy::Start)
        .split_at(200.0)
        .divider_thickness(1.0);
        let mut vtree = Tree::new(&vert);
        vert.layout(
            &mut vtree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let v_interaction = vert.mouse_interaction(
            &vtree,
            Layout::new(vtree.size),
            mouse::Cursor::Available(Point::new(100.0, 200.5)),
            &VIEWPORT,
            &(),
        );
        assert_eq!(v_interaction, mouse::Interaction::ResizingVertically);
    }

    #[test]
    fn disabled_split_ignores_drag_and_hover() {
        let mut widget = horizontal::<f32, ()>(iced_widget::space(), iced_widget::space())
            .strategy(Strategy::Start)
            .default_split_at(240.0)
            .disabled(true)
            .on_drag(|pos| pos);

        let mut tree = Tree::new(&widget);
        widget.layout(
            &mut tree,
            &(),
            &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
        );

        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        dispatch(
            &mut widget,
            &mut tree,
            &press,
            mouse::Cursor::Available(Point::new(240.5, 300.0)),
        );
        assert!(!tree.state.downcast_ref::<State>().is_dragging);

        let interaction = widget.mouse_interaction(
            &tree,
            Layout::new(tree.size),
            mouse::Cursor::Available(Point::new(240.5, 300.0)),
            &VIEWPORT,
            &(),
        );
        assert_eq!(interaction, mouse::Interaction::None);
    }

    struct Harness<'a, Message> {
        widget: Split<'a, Message, ()>,
        tree: Tree,
    }

    impl<'a, Message> Harness<'a, Message> {
        fn new(mut widget: Split<'a, Message, ()>) -> Self {
            let mut tree = Tree::new(&widget);
            widget.layout(
                &mut tree,
                &(),
                &layout::Limits::new(Size::ZERO, VIEWPORT.size()),
            );
            Self { widget, tree }
        }

        fn send(&mut self, event: Event, at: Point) -> Vec<Message> {
            dispatch(
                &mut self.widget,
                &mut self.tree,
                &event,
                mouse::Cursor::Available(at),
            )
        }

        fn press(&mut self, x: f32, y: f32) -> Vec<Message> {
            self.send(
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Point::new(x, y),
            )
        }

        fn move_to(&mut self, x: f32, y: f32) -> Vec<Message> {
            let position = Point::new(x, y);
            self.send(
                Event::Mouse(mouse::Event::CursorMoved { position }),
                position,
            )
        }

        fn release(&mut self, x: f32, y: f32) -> Vec<Message> {
            self.send(
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                Point::new(x, y),
            )
        }

        fn click(&mut self, x: f32, y: f32) {
            self.press(x, y);
            self.release(x, y);
        }

        fn state(&self) -> &State {
            self.tree.state.downcast_ref::<State>()
        }
    }

    fn start_split<Message>() -> Split<'static, Message, ()> {
        horizontal(
            iced_widget::space().height(Length::Fill),
            iced_widget::space().height(Length::Fill),
        )
        .strategy(Strategy::Start)
        .divider_thickness(1.0)
        .animated(false)
    }

    #[test]
    fn double_click_resets_uncontrolled_split_with_leeway() {
        #[derive(Debug, PartialEq)]
        enum Msg {
            Drag(f32),
            End(f32),
        }

        let mut h = Harness::new(
            start_split()
                .default_split_at(240.0)
                .min_start(180.0)
                .max_start(360.0)
                .on_drag(Msg::Drag)
                .on_drag_end(Msg::End),
        );

        // Drag to 320.0, then double-click with slight jitter and <= 3px offset.
        h.press(240.5, 300.0);
        h.move_to(320.5, 300.0);
        h.release(320.5, 300.0);

        h.press(320.5, 300.0);
        h.move_to(321.5, 301.0);
        h.release(321.5, 301.0);

        assert_eq!(
            h.press(322.5, 301.5),
            vec![Msg::Drag(240.0), Msg::End(240.0)]
        );
        assert!((h.state().start_size - 240.0).abs() < 0.01);
        assert!(!h.state().is_dragging && !h.state().is_hovered);
    }

    #[test]
    fn double_click_ignores_second_press_outside_leeway() {
        let mut h = Harness::new(start_split().default_split_at(240.0).on_drag(|pos| pos));

        h.press(240.5, 300.0);
        h.move_to(320.5, 300.0);
        h.release(320.5, 300.0);

        h.click(320.5, 300.0);
        assert!(h.press(320.5, 305.0).is_empty());
        assert!((h.state().start_size - 320.0).abs() < 0.01);
        assert!(h.state().is_dragging);
    }

    #[test]
    fn double_click_controlled_split_requires_default_split_at() {
        let mut without_default = Harness::new(start_split().split_at(320.0).on_drag(|pos| pos));
        without_default.click(320.5, 300.0);
        assert!(without_default.press(320.5, 300.0).is_empty());

        let mut with_default = Harness::new(
            start_split()
                .split_at(320.0)
                .default_split_at(120.0)
                .min_start(180.0)
                .on_drag(|pos| pos),
        );
        with_default.click(320.5, 300.0);
        assert_eq!(with_default.press(320.5, 300.0), vec![180.0]);
    }

    #[test]
    fn drag_and_double_click_use_translated_cursor_in_scrollable_viewport() {
        let mut h = Harness::new(start_split().default_split_at(240.0).on_drag(|pos| pos));

        // Simulate a scrolled viewport where the raw window event position is
        // offset from the translated `cursor` passed by `Scrollable`.
        let scroll_offset = Vector::new(0.0, 300.0);

        h.press(240.5, 300.0);
        let moved_content = Point::new(320.5, 300.0);
        h.send(
            Event::Mouse(mouse::Event::CursorMoved {
                position: moved_content - scroll_offset,
            }),
            moved_content,
        );
        h.release(320.5, 300.0);
        assert!((h.state().start_size - 320.0).abs() < 0.01);

        // First click with slight jitter; raw event position is still shifted.
        h.press(320.5, 300.0);
        let jitter_content = Point::new(321.5, 301.0);
        h.send(
            Event::Mouse(mouse::Event::CursorMoved {
                position: jitter_content - scroll_offset,
            }),
            jitter_content,
        );
        h.release(321.5, 301.0);

        // Diff between clicks should not wipe double-click tracking.
        h.widget.diff(&mut h.tree);

        assert_eq!(h.press(321.5, 301.0), vec![240.0]);
        assert!((h.state().start_size - 240.0).abs() < 0.01);
    }
}
