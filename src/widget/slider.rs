//! A slider between numeric values using Moonveil's theme.

use std::ops::RangeInclusive;

use crate::{
    Color as MoonveilColor, Contrast, Polarity, Theme,
    token::{Intent, Surface},
};
use iced_core::{
    Animation, Background, Border, Color, Event, Layout, Length, Pixels, Point, Rectangle, Shadow,
    Shell, Size, Vector, Widget, animation, border, keyboard,
    keyboard::key::{self, Key},
    layout, mouse, renderer,
    time::{Duration, Instant},
    touch,
    widget::{self, Tree, tree},
    window,
};

const RAIL_WIDTH: f32 = 5.0;
const HANDLE_RADIUS: f32 = 7.0;
const HANDLE_RADIUS_DRAGGED: f32 = 8.5;
const HANDLE_RADIUS_DISABLED: f32 = 6.5;

/// Duration of hover/drag visual state transitions.
const STATE_DURATION: Duration = Duration::from_millis(120);

/// Duration of non-drag thumb position transitions (e.g. click jumps, keyboard steps).
const POSITION_DURATION: Duration = Duration::from_millis(110);

/// A numeric value supported by [`Slider`] and [`VerticalSlider`].
pub trait Value: Copy + PartialOrd {
    /// Converts this value to `f64` for slider geometry and stepping calculations.
    fn to_f64(self) -> f64;

    /// Converts an `f64` back to this type, if representable.
    fn from_f64(value: f64) -> Option<Self>;
}

impl Value for f32 {
    fn to_f64(self) -> f64 {
        f64::from(self)
    }

    fn from_f64(value: f64) -> Option<Self> {
        value.is_finite().then_some(value as Self)
    }
}

impl Value for f64 {
    fn to_f64(self) -> f64 {
        self
    }

    fn from_f64(value: f64) -> Option<Self> {
        value.is_finite().then_some(value)
    }
}

macro_rules! impl_int_value {
    ($($ty:ty),* $(,)?) => {
        $(
            impl Value for $ty {
                fn to_f64(self) -> f64 {
                    self as f64
                }

                fn from_f64(value: f64) -> Option<Self> {
                    if !value.is_finite() {
                        return None;
                    }

                    let rounded = value.round();
                    let min = Self::MIN as f64;
                    let max = Self::MAX as f64;

                    if rounded < min || rounded > max {
                        None
                    } else {
                        Some(rounded as Self)
                    }
                }
            }
        )*
    };
}

impl_int_value!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

/// Creates a horizontal [`Slider`] using Moonveil's concrete theme.
pub fn slider<'a, T, Message>(
    range: RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> Slider<'a, T, Message>
where
    T: Value,
    Message: Clone,
{
    Slider::new(range, value, on_change)
}

/// Creates a [`VerticalSlider`] using Moonveil's concrete theme.
pub fn vertical_slider<'a, T, Message>(
    range: RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> VerticalSlider<'a, T, Message>
where
    T: Value,
    Message: Clone,
{
    VerticalSlider::new(range, value, on_change)
}

/// A horizontal bar and draggable handle that selects a value from a range.
pub struct Slider<'a, T, Message> {
    range: RangeInclusive<T>,
    step: f64,
    shift_step: Option<f64>,
    value: T,
    default: Option<T>,
    on_change: Box<dyn Fn(T) -> Message + 'a>,
    on_release: Option<Message>,
    width: Length,
    height: f32,
    disabled: bool,
    animated: bool,
    class: Class<'a>,
}

impl<'a, T, Message> Slider<'a, T, Message>
where
    T: Value,
    Message: Clone,
{
    /// The default height of a [`Slider`].
    pub const DEFAULT_HEIGHT: f32 = 20.0;

    /// Creates a new [`Slider`].
    pub fn new(range: RangeInclusive<T>, value: T, on_change: impl Fn(T) -> Message + 'a) -> Self {
        let value = clamp_value(&range, value);

        Self {
            range,
            step: 1.0,
            shift_step: None,
            value,
            default: None,
            on_change: Box::new(on_change),
            on_release: None,
            width: Length::Fill,
            height: Self::DEFAULT_HEIGHT,
            disabled: false,
            animated: true,
            class: Class::default(),
        }
    }

    /// Sets the optional default value for the [`Slider`].
    ///
    /// If set, ctrl-clicking or command-clicking resets the slider to this value.
    #[must_use]
    pub fn default(mut self, default: impl Into<T>) -> Self {
        self.default = Some(default.into());
        self
    }

    /// Sets the message produced when the user finishes dragging the [`Slider`].
    #[must_use]
    pub fn on_release(mut self, on_release: Message) -> Self {
        self.on_release = Some(on_release);
        self
    }

    /// Sets the width of the [`Slider`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the [`Slider`].
    #[must_use]
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = height.into().0;
        self
    }

    /// Sets the step size of the [`Slider`].
    #[must_use]
    pub fn step(mut self, step: impl Value) -> Self {
        self.step = step.to_f64();
        self
    }

    /// Sets the optional step size used while the shift key is held.
    #[must_use]
    pub fn shift_step(mut self, shift_step: impl Value) -> Self {
        self.shift_step = Some(shift_step.to_f64());
        self
    }

    /// Disables or enables interaction with the [`Slider`].
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Enables or disables built-in drag and value-jump animations.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets a custom style function for the [`Slider`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the style class of the [`Slider`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

/// A vertical bar and draggable handle that selects a value from a range.
pub struct VerticalSlider<'a, T, Message> {
    range: RangeInclusive<T>,
    step: f64,
    shift_step: Option<f64>,
    value: T,
    default: Option<T>,
    on_change: Box<dyn Fn(T) -> Message + 'a>,
    on_release: Option<Message>,
    width: f32,
    height: Length,
    disabled: bool,
    animated: bool,
    class: Class<'a>,
}

impl<'a, T, Message> VerticalSlider<'a, T, Message>
where
    T: Value,
    Message: Clone,
{
    /// The default width of a [`VerticalSlider`].
    pub const DEFAULT_WIDTH: f32 = 20.0;

    /// Creates a new [`VerticalSlider`].
    pub fn new(range: RangeInclusive<T>, value: T, on_change: impl Fn(T) -> Message + 'a) -> Self {
        let value = clamp_value(&range, value);

        Self {
            range,
            step: 1.0,
            shift_step: None,
            value,
            default: None,
            on_change: Box::new(on_change),
            on_release: None,
            width: Self::DEFAULT_WIDTH,
            height: Length::Fill,
            disabled: false,
            animated: true,
            class: Class::default(),
        }
    }

    /// Sets the optional default value for the [`VerticalSlider`].
    ///
    /// If set, ctrl-clicking or command-clicking resets the slider to this value.
    #[must_use]
    pub fn default(mut self, default: impl Into<T>) -> Self {
        self.default = Some(default.into());
        self
    }

    /// Sets the message produced when the user finishes dragging the [`VerticalSlider`].
    #[must_use]
    pub fn on_release(mut self, on_release: Message) -> Self {
        self.on_release = Some(on_release);
        self
    }

    /// Sets the width of the [`VerticalSlider`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into().0;
        self
    }

    /// Sets the height of the [`VerticalSlider`].
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the step size of the [`VerticalSlider`].
    #[must_use]
    pub fn step(mut self, step: impl Value) -> Self {
        self.step = step.to_f64();
        self
    }

    /// Sets the optional step size used while the shift key is held.
    #[must_use]
    pub fn shift_step(mut self, shift_step: impl Value) -> Self {
        self.shift_step = Some(shift_step.to_f64());
        self
    }

    /// Disables or enables interaction with the [`VerticalSlider`].
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Enables or disables built-in drag and value-jump animations.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets a custom style function for the [`VerticalSlider`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the style class of the [`VerticalSlider`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

/// The possible interaction status of a [`Slider`] or [`VerticalSlider`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The slider is idle and can be interacted with.
    Active,
    /// The pointer is hovering over the slider.
    Hovered,
    /// The slider handle is currently being dragged.
    Dragged,
    /// The slider is disabled and cannot be interacted with.
    Disabled,
}

/// The visual appearance of a [`Slider`] or [`VerticalSlider`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The appearance of the slider rail.
    pub rail: Rail,
    /// The appearance of the slider handle.
    pub handle: Handle,
}

impl Style {
    /// Changes the [`HandleShape`] of the [`Style`] to a circle with the given radius.
    #[must_use]
    pub fn with_circular_handle(mut self, radius: impl Into<Pixels>) -> Self {
        self.handle.shape = HandleShape::Circle {
            radius: radius.into().0,
        };
        self
    }
}

/// The appearance of a slider rail.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rail {
    /// The filled and unfilled backgrounds of the rail, in `(filled, unfilled)` order.
    pub backgrounds: (Background, Background),
    /// The thickness of the slider rail in logical pixels.
    pub width: f32,
    /// The border of the unfilled rail and corner radius of both segments.
    pub border: Border,
}

/// The appearance of the handle of a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Handle {
    /// The shape of the handle.
    pub shape: HandleShape,
    /// The fill [`Background`] of the handle.
    pub background: Background,
    /// The border width of the handle.
    pub border_width: f32,
    /// The border [`Color`] of the handle.
    pub border_color: Color,
    /// The drop shadow cast by the handle.
    pub shadow: Shadow,
}

/// The shape of the handle of a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HandleShape {
    /// A circular handle.
    Circle {
        /// The radius of the circle in logical pixels.
        radius: f32,
    },
    /// A rectangular handle.
    Rectangle {
        /// The width (horizontal) or height (vertical) of the rectangle.
        width: u16,
        /// The corner radius of the rectangle.
        border_radius: border::Radius,
    },
}

/// A custom slider style function using Moonveil's concrete theme.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A built-in Moonveil slider style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A neutral track with the accent indicator.
    #[default]
    Standard,
    /// A range control carrying explicit semantic intent.
    Semantic(Intent),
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

/// The theme catalog used to style a [`Slider`] or [`VerticalSlider`].
pub trait Catalog: Sized {
    /// The slider style class type.
    type Class<'a>;

    /// Returns the default slider class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a slider class into a [`Style`] for the given [`Status`].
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

/// Returns the style for a built-in slider variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    let is_high_contrast = theme.definition().contrast == Contrast::High;
    let rail_border = Border {
        color: if is_high_contrast {
            theme.colors().borders.standard.into()
        } else {
            Color::TRANSPARENT
        },
        width: if is_high_contrast {
            theme.appearance().border.hairline
        } else {
            0.0
        },
        radius: theme.appearance().radius.full.into(),
    };
    let unfilled_rail = Background::Color(theme.colors().interaction.pressed.into());

    if status == Status::Disabled {
        return Style {
            rail: Rail {
                backgrounds: (
                    Background::Color(theme.colors().content.disabled.into()),
                    unfilled_rail,
                ),
                width: RAIL_WIDTH,
                border: rail_border,
            },
            handle: Handle {
                shape: HandleShape::Circle {
                    radius: HANDLE_RADIUS_DISABLED,
                },
                background: Background::Color(theme.colors().content.disabled.into()),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
                shadow: Shadow::default(),
            },
        };
    }

    let semantic = match variant {
        Variant::Standard => theme.colors().accent,
        Variant::Semantic(intent) => theme.colors().semantic(intent),
    };

    let thumb = match theme.definition().polarity {
        Polarity::Light => theme.surface(Surface::Overlay),
        Polarity::Dark => theme.colors().content.primary,
    };

    let (border_width, border_color) = match theme.definition().polarity {
        Polarity::Light => (
            theme.appearance().border.control,
            theme.colors().borders.strong.into(),
        ),
        Polarity::Dark => (0.0, Color::TRANSPARENT),
    };

    let (radius, shadow) = match status {
        Status::Active => (HANDLE_RADIUS, thumb_shadow(theme, ThumbShadow::Rest)),
        Status::Hovered => (HANDLE_RADIUS, thumb_shadow(theme, ThumbShadow::Hovered)),
        Status::Dragged => (
            HANDLE_RADIUS_DRAGGED,
            thumb_shadow(theme, ThumbShadow::Dragged),
        ),
        Status::Disabled => unreachable!(),
    };

    Style {
        rail: Rail {
            backgrounds: (Background::Color(semantic.indicator.into()), unfilled_rail),
            width: RAIL_WIDTH,
            border: rail_border,
        },
        handle: Handle {
            shape: HandleShape::Circle { radius },
            background: Background::Color(thumb.into()),
            border_width,
            border_color,
            shadow,
        },
    }
}

#[derive(Debug, Clone, Copy)]
enum ThumbShadow {
    Rest,
    Hovered,
    Dragged,
}

fn thumb_shadow(theme: &Theme, level: ThumbShadow) -> Shadow {
    let popover = theme.appearance().shadow.popover;

    if popover.blur_radius <= 0.0 || popover.color.components()[3] <= 0.0 {
        return Shadow::default();
    }

    let (offset_y, blur_radius) = match level {
        ThumbShadow::Rest => (1.0, 3.0),
        ThumbShadow::Hovered => (1.5, 4.0),
        ThumbShadow::Dragged => (2.0, 5.5),
    };

    Shadow {
        color: popover.color.into(),
        offset: Vector::new(0.0, offset_y),
        blur_radius,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orientation {
    Horizontal,
    Vertical,
}

struct State {
    is_dragging: bool,
    keyboard_modifiers: keyboard::Modifiers,
    position: Animation<f32>,
    status_transition: Option<(Status, Status)>,
    status_anim: Animation<f32>,
    last_status: Option<Status>,
    now: Instant,
}

impl State {
    fn new(normalized: f32) -> Self {
        Self {
            is_dragging: false,
            keyboard_modifiers: keyboard::Modifiers::default(),
            position: new_position_animation(normalized),
            status_transition: None,
            status_anim: new_status_animation(1.0),
            last_status: None,
            now: Instant::now(),
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.position.is_animating(now) || self.status_anim.is_animating(now)
    }

    fn transition_status(&mut self, next: Status, animated: bool, now: Instant) {
        if let Some(prev) = self.last_status {
            if prev != next {
                if animated {
                    self.status_transition = Some((prev, next));
                    self.status_anim = new_status_animation(0.0);
                    self.status_anim.go_mut(1.0, now);
                } else {
                    self.status_transition = None;
                    self.status_anim = new_status_animation(1.0);
                }
            }
        }
        self.last_status = Some(next);
    }

    fn set_position(&mut self, target: f32, animated: bool, now: Instant) {
        if (self.position.value() - target).abs() <= f32::EPSILON {
            return;
        }

        if animated {
            self.position.go_mut(target, now);
        } else {
            self.position = new_position_animation(target);
        }
    }
}

fn new_position_animation(value: f32) -> Animation<f32> {
    Animation::new(value)
        .duration(POSITION_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn new_status_animation(value: f32) -> Animation<f32> {
    Animation::new(value)
        .duration(STATE_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn clamp_value<T: Value>(range: &RangeInclusive<T>, value: T) -> T {
    let value = if value >= *range.start() {
        value
    } else {
        *range.start()
    };

    if value <= *range.end() {
        value
    } else {
        *range.end()
    }
}

fn normalize<T: Value>(range: &RangeInclusive<T>, value: T) -> f32 {
    let start = range.start().to_f64();
    let end = range.end().to_f64();

    if start >= end {
        0.0
    } else {
        ((value.to_f64() - start) / (end - start)).clamp(0.0, 1.0) as f32
    }
}

#[allow(clippy::too_many_arguments)]
fn update_slider<T, Message>(
    orientation: Orientation,
    range: &RangeInclusive<T>,
    value: &mut T,
    default: Option<T>,
    step: f64,
    shift_step: Option<f64>,
    disabled: bool,
    animated: bool,
    on_change: &dyn Fn(T) -> Message,
    on_release: &Option<Message>,
    tree: &mut Tree,
    event: &Event,
    layout: Layout,
    cursor: mouse::Cursor,
    shell: &mut Shell<'_, Message>,
    viewport: &Rectangle,
) where
    T: Value,
    Message: Clone,
{
    let state = tree.state.downcast_mut::<State>();

    if disabled {
        if state.is_dragging {
            state.is_dragging = false;
        }
    } else {
        let current_value = *value;
        let modifiers = state.keyboard_modifiers;

        let active_step = {
            let s = if modifiers.shift() {
                shift_step.unwrap_or(step)
            } else {
                step
            };
            if s > 0.0 { s } else { 1.0 }
        };

        let locate = |cursor_position: Point| -> Option<T> {
            let bounds = layout.bounds();
            let percent = match orientation {
                Orientation::Horizontal => {
                    if cursor_position.x <= bounds.x {
                        return Some(*range.start());
                    } else if cursor_position.x >= bounds.x + bounds.width {
                        return Some(*range.end());
                    }
                    f64::from(cursor_position.x - bounds.x) / f64::from(bounds.width)
                }
                Orientation::Vertical => {
                    if cursor_position.y <= bounds.y {
                        return Some(*range.end());
                    } else if cursor_position.y >= bounds.y + bounds.height {
                        return Some(*range.start());
                    }
                    1.0 - f64::from(cursor_position.y - bounds.y) / f64::from(bounds.height)
                }
            };

            let start = range.start().to_f64();
            let end = range.end().to_f64();

            let steps = (percent * (end - start) / active_step).round();
            let raw = (steps * active_step + start).clamp(start, end);

            T::from_f64(raw)
        };

        let increment = |current: T| -> Option<T> {
            let steps = (current.to_f64() / active_step).round();
            let next = active_step * (steps + 1.0);

            if next > range.end().to_f64() {
                Some(*range.end())
            } else {
                T::from_f64(next)
            }
        };

        let decrement = |current: T| -> Option<T> {
            let steps = (current.to_f64() / active_step).round();
            let next = active_step * (steps - 1.0);

            if next < range.start().to_f64() {
                Some(*range.start())
            } else {
                T::from_f64(next)
            }
        };

        let mut pending_change: Option<(T, bool)> = None;

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(cursor_position) = cursor.position_over(layout.bounds()) {
                    if modifiers.command() {
                        if let Some(default_value) = default {
                            pending_change = Some((default_value, true));
                        }
                        state.is_dragging = false;
                    } else {
                        if let Some(new_value) = locate(cursor_position) {
                            pending_change = Some((new_value, true));
                        }
                        state.is_dragging = true;
                    }

                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. })
            | Event::Touch(touch::Event::FingerLost { .. })
                if state.is_dragging =>
            {
                if let Some(release_msg) = on_release.clone() {
                    shell.publish(release_msg);
                }
                state.is_dragging = false;
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Touch(touch::Event::FingerMoved { .. })
                if state.is_dragging =>
            {
                if let Some(new_value) = cursor.observe().position().and_then(locate) {
                    pending_change = Some((new_value, false));
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if modifiers.control() && cursor.is_over(layout.bounds()) =>
            {
                let delta = match delta {
                    mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => {
                        *y
                    }
                };

                let next = if delta < 0.0 {
                    decrement(current_value)
                } else {
                    increment(current_value)
                };

                if let Some(new_value) = next {
                    pending_change = Some((new_value, true));
                }

                shell.capture_event();
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                if cursor.is_over(layout.bounds()) =>
            {
                let next = match (orientation, key) {
                    (_, Key::Named(key::Named::ArrowUp))
                    | (Orientation::Horizontal, Key::Named(key::Named::ArrowRight)) => {
                        increment(current_value)
                    }
                    (_, Key::Named(key::Named::ArrowDown))
                    | (Orientation::Horizontal, Key::Named(key::Named::ArrowLeft)) => {
                        decrement(current_value)
                    }
                    _ => None,
                };

                if let Some(new_value) = next {
                    pending_change = Some((new_value, true));
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.keyboard_modifiers = *modifiers;
            }
            _ => {}
        }

        if let Some((new_value, animate_position)) = pending_change {
            if (value.to_f64() - new_value.to_f64()).abs() > f64::EPSILON {
                shell.publish(on_change(new_value));
                *value = new_value;
                let now = Instant::now();
                state.now = now;
                state.set_position(
                    normalize(range, new_value),
                    animated && animate_position,
                    now,
                );
                shell.request_redraw();
            }
        }
    }

    let current_status = if disabled {
        Status::Disabled
    } else if state.is_dragging {
        Status::Dragged
    } else if cursor.is_over(layout.bounds()) {
        Status::Hovered
    } else {
        Status::Active
    };

    if let Event::Window(window::Event::RedrawRequested(now)) = event {
        state.now = *now;
        state.transition_status(current_status, animated, *now);

        let target = normalize(range, *value);
        if !state.is_dragging {
            state.set_position(target, animated, *now);
        }

        if state.is_animating(*now) && layout.bounds().intersection(viewport).is_some() {
            shell.request_redraw();
        }
    } else if state.last_status != Some(current_status) {
        let now = Instant::now();
        state.now = now;
        state.transition_status(current_status, animated, now);
        shell.request_redraw();
    }
}

fn mouse_interaction_slider(
    disabled: bool,
    bounds: Rectangle,
    cursor: mouse::Cursor,
) -> mouse::Interaction {
    if disabled && cursor.is_over(bounds) {
        mouse::Interaction::NotAllowed
    } else {
        mouse::Interaction::default()
    }
}

fn draw_slider<Renderer: iced_core::Renderer>(
    orientation: Orientation,
    class: &Class<'_>,
    disabled: bool,
    tree: &Tree,
    renderer: &mut Renderer,
    theme: &Theme,
    layout: Layout,
) {
    let state = tree.state.downcast_ref::<State>();
    let bounds = layout.bounds();

    let active_status = state.last_status.unwrap_or(if disabled {
        Status::Disabled
    } else {
        Status::Active
    });

    let style = match state.status_transition {
        Some((from, to)) if state.status_anim.is_animating(state.now) => {
            let t = state.status_anim.interpolate(state.now);
            blend_style(theme.style(class, from), theme.style(class, to), t)
        }
        _ => theme.style(class, active_status),
    };

    let position = state.position.interpolate(state.now).clamp(0.0, 1.0);

    let (handle_width, handle_height, handle_border_radius) = match style.handle.shape {
        HandleShape::Circle { radius } => (radius * 2.0, radius * 2.0, radius.into()),
        HandleShape::Rectangle {
            width,
            border_radius,
        } => match orientation {
            Orientation::Horizontal => (f32::from(width), bounds.height, border_radius),
            Orientation::Vertical => (bounds.width, f32::from(width), border_radius),
        },
    };

    let filled_border = Border {
        radius: style.rail.border.radius,
        ..Border::default()
    };

    match orientation {
        Orientation::Horizontal => {
            let offset = (bounds.width - handle_width).max(0.0) * position;
            let rail_y = bounds.y + (bounds.height - style.rail.width) / 2.0;

            // Unfilled full rail
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x,
                        y: rail_y,
                        width: bounds.width,
                        height: style.rail.width,
                    },
                    border: style.rail.border,
                    ..renderer::Quad::default()
                },
                style.rail.backgrounds.1,
            );

            // Filled rail segment
            let filled_width = (offset + handle_width / 2.0).min(bounds.width);
            if filled_width > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x,
                            y: rail_y,
                            width: filled_width,
                            height: style.rail.width,
                        },
                        border: filled_border,
                        ..renderer::Quad::default()
                    },
                    style.rail.backgrounds.0,
                );
            }

            // Handle
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + offset,
                        y: bounds.y + (bounds.height - handle_height) / 2.0,
                        width: handle_width,
                        height: handle_height,
                    },
                    border: Border {
                        radius: handle_border_radius,
                        width: style.handle.border_width,
                        color: style.handle.border_color,
                    },
                    shadow: style.handle.shadow,
                    ..renderer::Quad::default()
                },
                style.handle.background,
            );
        }
        Orientation::Vertical => {
            let travel = (bounds.height - handle_height).max(0.0);
            let offset_from_bottom = travel * position;
            let handle_y = bounds.y + travel - offset_from_bottom;
            let rail_x = bounds.x + (bounds.width - style.rail.width) / 2.0;

            // Unfilled full rail
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: rail_x,
                        y: bounds.y,
                        width: style.rail.width,
                        height: bounds.height,
                    },
                    border: style.rail.border,
                    ..renderer::Quad::default()
                },
                style.rail.backgrounds.1,
            );

            // Filled rail segment (from bottom up to handle center)
            let filled_height = (offset_from_bottom + handle_height / 2.0).min(bounds.height);
            if filled_height > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: rail_x,
                            y: bounds.y + bounds.height - filled_height,
                            width: style.rail.width,
                            height: filled_height,
                        },
                        border: filled_border,
                        ..renderer::Quad::default()
                    },
                    style.rail.backgrounds.0,
                );
            }

            // Handle
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: bounds.x + (bounds.width - handle_width) / 2.0,
                        y: handle_y,
                        width: handle_width,
                        height: handle_height,
                    },
                    border: Border {
                        radius: handle_border_radius,
                        width: style.handle.border_width,
                        color: style.handle.border_color,
                    },
                    shadow: style.handle.shadow,
                    ..renderer::Quad::default()
                },
                style.handle.background,
            );
        }
    }
}

fn blend_style(from: Style, to: Style, t: f32) -> Style {
    let shape = match (from.handle.shape, to.handle.shape) {
        (HandleShape::Circle { radius: a }, HandleShape::Circle { radius: b }) => {
            HandleShape::Circle {
                radius: lerp(a, b, t),
            }
        }
        (a, b) => {
            if t < 0.5 {
                a
            } else {
                b
            }
        }
    };

    Style {
        rail: Rail {
            backgrounds: (
                blend_background(from.rail.backgrounds.0, to.rail.backgrounds.0, t),
                blend_background(from.rail.backgrounds.1, to.rail.backgrounds.1, t),
            ),
            width: lerp(from.rail.width, to.rail.width, t),
            border: Border {
                color: blend_color(from.rail.border.color, to.rail.border.color, t),
                width: lerp(from.rail.border.width, to.rail.border.width, t),
                radius: if t < 0.5 {
                    from.rail.border.radius
                } else {
                    to.rail.border.radius
                },
            },
        },
        handle: Handle {
            shape,
            background: blend_background(from.handle.background, to.handle.background, t),
            border_width: lerp(from.handle.border_width, to.handle.border_width, t),
            border_color: blend_color(from.handle.border_color, to.handle.border_color, t),
            shadow: Shadow {
                color: blend_color(from.handle.shadow.color, to.handle.shadow.color, t),
                offset: Vector::new(
                    lerp(from.handle.shadow.offset.x, to.handle.shadow.offset.x, t),
                    lerp(from.handle.shadow.offset.y, to.handle.shadow.offset.y, t),
                ),
                blur_radius: lerp(
                    from.handle.shadow.blur_radius,
                    to.handle.shadow.blur_radius,
                    t,
                ),
            },
        },
    }
}

fn blend_background(from: Background, to: Background, t: f32) -> Background {
    match (from, to) {
        (Background::Color(a), Background::Color(b)) => Background::Color(blend_color(a, b, t)),
        _ => {
            if t < 0.5 {
                from
            } else {
                to
            }
        }
    }
}

fn blend_color(from: Color, to: Color, t: f32) -> Color {
    let a = MoonveilColor::from_rgba(
        from.r.clamp(0.0, 1.0),
        from.g.clamp(0.0, 1.0),
        from.b.clamp(0.0, 1.0),
        from.a.clamp(0.0, 1.0),
    );
    let b = MoonveilColor::from_rgba(
        to.r.clamp(0.0, 1.0),
        to.g.clamp(0.0, 1.0),
        to.b.clamp(0.0, 1.0),
        to.a.clamp(0.0, 1.0),
    );

    a.mix_oklab(b, t).into()
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl<T, Message> widget::Meta for Slider<'_, T, Message> {}

impl<T, Message, Renderer> Widget<Message, Theme, Renderer> for Slider<'_, T, Message>
where
    T: Value,
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(normalize(&self.range, self.value)))
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Fit,
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();

        if !state.is_dragging {
            let target = normalize(&self.range, self.value);
            let now = Instant::now();
            state.now = now;
            state.set_position(target, self.animated, now);
        }
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) {
        tree.size = layout::atomic(limits, self.width, self.height);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        update_slider(
            Orientation::Horizontal,
            &self.range,
            &mut self.value,
            self.default,
            self.step,
            self.shift_step,
            self.disabled,
            self.animated,
            self.on_change.as_ref(),
            &self.on_release,
            tree,
            event,
            layout,
            cursor,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        mouse_interaction_slider(self.disabled, layout.bounds(), cursor)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _defaults: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        draw_slider(
            Orientation::Horizontal,
            &self.class,
            self.disabled,
            tree,
            renderer,
            theme,
            layout,
        );
    }
}

impl<T, Message> widget::Meta for VerticalSlider<'_, T, Message> {}

impl<T, Message, Renderer> Widget<Message, Theme, Renderer> for VerticalSlider<'_, T, Message>
where
    T: Value,
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(normalize(&self.range, self.value)))
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: Length::Fit,
            height: self.height,
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();

        if !state.is_dragging {
            let target = normalize(&self.range, self.value);
            let now = Instant::now();
            state.now = now;
            state.set_position(target, self.animated, now);
        }
    }

    fn layout(&mut self, tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) {
        tree.size = layout::atomic(limits, self.width, self.height);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        update_slider(
            Orientation::Vertical,
            &self.range,
            &mut self.value,
            self.default,
            self.step,
            self.shift_step,
            self.disabled,
            self.animated,
            self.on_change.as_ref(),
            &self.on_release,
            tree,
            event,
            layout,
            cursor,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        mouse_interaction_slider(self.disabled, layout.bounds(), cursor)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _defaults: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        draw_slider(
            Orientation::Vertical,
            &self.class,
            self.disabled,
            tree,
            renderer,
            theme,
            layout,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Definition, Elevation};
    use iced_core::{Shell, shell};

    fn layout_slider<T: Value, Message: Clone>(widget: &mut Slider<'_, T, Message>) -> Tree {
        let mut tree = Tree::new::<Message, Theme, ()>(widget);
        tree.diff::<Message, Theme, ()>(widget);
        let limits = layout::Limits::new(Size::ZERO, Size::new(200.0, 40.0));
        <Slider<'_, T, Message> as Widget<Message, Theme, ()>>::layout(
            widget,
            &mut tree,
            &(),
            &limits,
        );
        tree
    }

    fn send_event<T: Value, Message: Clone>(
        widget: &mut Slider<'_, T, Message>,
        tree: &mut Tree,
        event: Event,
        cursor: mouse::Cursor,
    ) -> (Vec<Message>, bool) {
        let mut bus = shell::Bus::default();
        let viewport = Rectangle::with_size(Size::new(200.0, 40.0));
        let layout = Layout::new(tree.size);
        let redraw_requested = {
            let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
            <Slider<'_, T, Message> as Widget<Message, Theme, ()>>::update(
                widget,
                tree,
                &event,
                layout,
                cursor,
                &(),
                &mut shell,
                &viewport,
            );
            shell.redraw_request() != window::RedrawRequest::Wait
        };

        (bus.drain().map(|(msg, _)| msg).collect(), redraw_requested)
    }

    #[test]
    fn drag_emits_changes_and_release() {
        let mut widget = slider(0.0..=100.0_f32, 0.0, |v| v).on_release(-1.0);
        let mut tree = layout_slider(&mut widget);

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            mouse::Cursor::Available(Point::new(100.0, 10.0)),
        );
        assert_eq!(messages, vec![50.0]);

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(150.0, 10.0),
            }),
            mouse::Cursor::Available(Point::new(150.0, 10.0)),
        );
        assert_eq!(messages, vec![75.0]);

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            mouse::Cursor::Available(Point::new(150.0, 10.0)),
        );
        assert_eq!(messages, vec![-1.0]);
    }

    #[test]
    fn disabled_slider_ignores_input_and_shows_not_allowed() {
        let mut widget = slider(0.0..=100.0_f32, 25.0, |v| v).disabled(true);
        let mut tree = layout_slider(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(100.0, 10.0));

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        assert!(messages.is_empty());

        let interaction = <Slider<'_, f32, f32> as Widget<f32, Theme, ()>>::mouse_interaction(
            &widget,
            &tree,
            Layout::new(tree.size),
            inside,
            &Rectangle::with_size(Size::new(200.0, 40.0)),
            &(),
        );
        assert_eq!(interaction, mouse::Interaction::NotAllowed);
    }

    #[test]
    fn appearance_distinguishes_thumb_from_filled_rail_and_states() {
        let dark = Theme::new(Definition::default_for(Polarity::Dark)).expect("valid dark theme");
        let active = appearance(&dark, Status::Active, Variant::Standard);
        let hovered = appearance(&dark, Status::Hovered, Variant::Standard);
        let dragged = appearance(&dark, Status::Dragged, Variant::Standard);
        let disabled = appearance(&dark, Status::Disabled, Variant::Standard);

        assert_ne!(active.handle.background, active.rail.backgrounds.0);
        assert_eq!(active.rail.border.width, 0.0);
        assert!(active.handle.shadow.blur_radius > 0.0);
        assert!(hovered.handle.shadow.blur_radius > active.handle.shadow.blur_radius);
        assert!(dragged.handle.shadow.blur_radius > hovered.handle.shadow.blur_radius);
        assert_eq!(disabled.handle.shadow, Shadow::default());

        let HandleShape::Circle { radius: r_active } = active.handle.shape else {
            panic!("expected circular active handle");
        };
        let HandleShape::Circle { radius: r_hovered } = hovered.handle.shape else {
            panic!("expected circular hovered handle");
        };
        let HandleShape::Circle { radius: r_dragged } = dragged.handle.shape else {
            panic!("expected circular dragged handle");
        };
        assert_eq!(r_active, r_hovered);
        assert!(r_dragged > r_active);
        assert_eq!(hovered.handle.border_width, active.handle.border_width);
        assert_eq!(dragged.handle.border_width, active.handle.border_width);
        assert_eq!(dragged.handle.border_color, active.handle.border_color);

        let light =
            Theme::new(Definition::default_for(Polarity::Light)).expect("valid light theme");
        let light_active = appearance(&light, Status::Active, Variant::Standard);
        assert!(light_active.handle.border_width > 0.0);
        assert_eq!(light_active.rail.border.width, 0.0);

        let high_contrast =
            Theme::new(Definition::high_contrast()).expect("valid high-contrast theme");
        let hc_active = appearance(&high_contrast, Status::Active, Variant::Standard);
        assert!(hc_active.rail.border.width > 0.0);

        let flat =
            Theme::new(Definition::default_for(Polarity::Dark).with_elevation(Elevation::FLAT))
                .expect("valid flat theme");
        let flat_active = appearance(&flat, Status::Active, Variant::Standard);
        assert_eq!(flat_active.handle.shadow, Shadow::default());
    }

    #[test]
    fn integer_slider_steps_cleanly() {
        let mut widget = slider(0..=10_i32, 4, |v| v).step(2);
        let mut tree = layout_slider(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(100.0, 10.0));

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(key::Named::ArrowRight),
                modified_key: Key::Named(key::Named::ArrowRight),
                physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowRight),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::default(),
                text: None,
                repeat: false,
            }),
            inside,
        );
        assert_eq!(messages, vec![6]);
    }
}
