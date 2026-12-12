//! Animated toggles using Moonveil's theme.

use crate::{
    Color as MoonveilColor, Polarity, Theme,
    color::Oklch,
    contrast,
    token::{Intent, Interaction, Surface},
};
use iced_core::{
    Animation, Background, Border, Color, Event, Font, Layout, Length, Pixels, Rectangle, Shadow,
    Shell, Size, Vector, Widget, alignment, animation, border, layout, mouse, renderer, text,
    time::{Duration, Instant},
    touch,
    widget::{self, Tree, tree},
    window,
};

/// Track width-to-height ratio.
const TRACK_ASPECT_RATIO: f32 = 1.75;

/// Horizontal thumb expansion ratio while pressed.
const PRESS_STRETCH_RATIO: f32 = 0.22;

/// Duration of the thumb slide and color crossfade animation.
const TOGGLE_DURATION: Duration = Duration::from_millis(200);

/// Duration of the thumb press stretch animation.
const PRESS_DURATION: Duration = Duration::from_millis(120);

/// Recommended toggle heights measured in logical pixels.
pub mod size {
    /// A compact toggle for dense interfaces (`28 × 16`).
    pub const COMPACT: f32 = 16.0;
    /// The standard Moonveil toggle size (`35 × 20`).
    pub const DEFAULT: f32 = 20.0;
    /// A larger toggle for prominent settings rows (`42 × 24`).
    pub const LARGE: f32 = 24.0;
}

/// Creates a [`Toggle`] to switch between two states.
pub fn toggle<'a, Message>(is_toggled: bool) -> Toggle<'a, Message> {
    Toggle::new(is_toggled)
}

/// A binary toggle switch.
pub struct Toggle<'a, Message> {
    is_toggled: bool,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    label: Option<text::Fragment<'a>>,
    width: Length,
    size: f32,
    text_size: Option<Pixels>,
    line_height: Option<text::LineHeight>,
    alignment: text::Alignment,
    text_shaping: text::Shaping,
    wrapping: text::Wrapping,
    spacing: f32,
    font: Option<Font>,
    animated: bool,
    class: Class<'a>,
}

impl<'a, Message> Toggle<'a, Message> {
    /// Creates a new [`Toggle`] with the given state.
    pub fn new(is_toggled: bool) -> Self {
        Self {
            is_toggled,
            on_toggle: None,
            label: None,
            width: Length::Fit,
            size: size::DEFAULT,
            text_size: None,
            line_height: None,
            alignment: text::Alignment::Default,
            text_shaping: text::Shaping::default(),
            wrapping: text::Wrapping::default(),
            spacing: size::DEFAULT / 2.0,
            font: None,
            animated: true,
            class: Class::default(),
        }
    }

    /// Sets the label displayed beside the [`Toggle`].
    #[must_use]
    pub fn label(mut self, label: impl text::IntoFragment<'a>) -> Self {
        self.label = Some(label.into_fragment());
        self
    }

    /// Sets the message produced when the user toggles the switch.
    ///
    /// If not set, the [`Toggle`] is rendered as disabled.
    #[must_use]
    pub fn on_toggle(mut self, on_toggle: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    /// Sets the message produced when the user toggles the switch, if `Some`.
    ///
    /// If `None`, the [`Toggle`] is rendered as disabled.
    #[must_use]
    pub fn on_toggle_maybe(mut self, on_toggle: Option<impl Fn(bool) -> Message + 'a>) -> Self {
        self.on_toggle = on_toggle.map(|f| Box::new(f) as _);
        self
    }

    /// Sets the track height of the [`Toggle`] in logical pixels.
    #[must_use]
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into().0;
        self
    }

    /// Sets the width of the [`Toggle`].
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the text size of the [`Toggle`] label.
    #[must_use]
    pub fn text_size(mut self, text_size: impl Into<Pixels>) -> Self {
        self.text_size = Some(text_size.into());
        self
    }

    /// Sets the [`text::LineHeight`] of the [`Toggle`] label.
    #[must_use]
    pub fn line_height(mut self, line_height: impl Into<text::LineHeight>) -> Self {
        self.line_height = Some(line_height.into());
        self
    }

    /// Sets the horizontal alignment of the [`Toggle`] label.
    #[must_use]
    pub fn alignment(mut self, alignment: impl Into<text::Alignment>) -> Self {
        self.alignment = alignment.into();
        self
    }

    /// Sets the [`text::Shaping`] strategy of the [`Toggle`] label.
    #[must_use]
    pub fn shaping(mut self, shaping: text::Shaping) -> Self {
        self.text_shaping = shaping;
        self
    }

    /// Sets the [`text::Wrapping`] strategy of the [`Toggle`] label.
    #[must_use]
    pub fn wrapping(mut self, wrapping: text::Wrapping) -> Self {
        self.wrapping = wrapping;
        self
    }

    /// Sets the spacing between the [`Toggle`] track and its label.
    #[must_use]
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = spacing.into().0;
        self
    }

    /// Sets the [`Font`] of the [`Toggle`] label.
    #[must_use]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    /// Enables or disables built-in thumb slide, color, and press animations.
    ///
    /// Animations are enabled by default.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = animated;
        self
    }

    /// Sets a custom style function for the [`Toggle`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the style class of the [`Toggle`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    fn status(&self, is_hovered: bool, is_pressed: bool) -> Status {
        if self.on_toggle.is_none() {
            Status::Disabled {
                is_toggled: self.is_toggled,
            }
        } else if is_pressed && is_hovered {
            Status::Pressed {
                is_toggled: self.is_toggled,
            }
        } else if is_hovered {
            Status::Hovered {
                is_toggled: self.is_toggled,
            }
        } else {
            Status::Active {
                is_toggled: self.is_toggled,
            }
        }
    }
}

/// The possible interaction status of a [`Toggle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The [`Toggle`] is idle and can be interacted with.
    Active {
        /// Whether the [`Toggle`] is on.
        is_toggled: bool,
    },
    /// The pointer is hovering over the [`Toggle`].
    Hovered {
        /// Whether the [`Toggle`] is on.
        is_toggled: bool,
    },
    /// The [`Toggle`] is currently being pressed.
    Pressed {
        /// Whether the [`Toggle`] is on.
        is_toggled: bool,
    },
    /// The [`Toggle`] is disabled and cannot be interacted with.
    Disabled {
        /// Whether the [`Toggle`] is on.
        is_toggled: bool,
    },
}

impl Status {
    fn with_toggled(self, is_toggled: bool) -> Self {
        match self {
            Self::Active { .. } => Self::Active { is_toggled },
            Self::Hovered { .. } => Self::Hovered { is_toggled },
            Self::Pressed { .. } => Self::Pressed { is_toggled },
            Self::Disabled { .. } => Self::Disabled { is_toggled },
        }
    }
}

/// The visual appearance of a [`Toggle`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The track background of the toggle.
    pub background: Background,
    /// The width of the track border.
    pub background_border_width: f32,
    /// The color of the track border.
    pub background_border_color: Color,
    /// The thumb background of the toggle.
    pub foreground: Background,
    /// The width of the thumb border.
    pub foreground_border_width: f32,
    /// The color of the thumb border.
    pub foreground_border_color: Color,
    /// The drop shadow cast by the thumb onto the track.
    pub thumb_shadow: Shadow,
    /// The label text color.
    pub text_color: Option<Color>,
    /// The corner radius of the track and thumb.
    ///
    /// If `None`, the track and thumb are fully rounded.
    pub border_radius: Option<border::Radius>,
    /// The ratio of inset padding between the track and thumb relative to track height.
    pub padding_ratio: f32,
}

/// A custom toggle style function using Moonveil's concrete theme.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A built-in Moonveil toggle style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A standard binary preference.
    #[default]
    Standard,
    /// A control whose value is invalid.
    Invalid,
    /// A toggled state carrying explicit semantic intent.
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

/// The theme catalog used to style a [`Toggle`].
pub trait Catalog: Sized {
    /// The toggle style class type.
    type Class<'a>;

    /// Returns the default toggle class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a toggle class into a [`Style`] for the given [`Status`].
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

/// Returns the style for a built-in toggle variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    enum EnabledStatus {
        Active,
        Hovered,
        Pressed,
    }

    let (enabled, is_toggled) = match status {
        Status::Active { is_toggled } => (EnabledStatus::Active, is_toggled),
        Status::Hovered { is_toggled } => (EnabledStatus::Hovered, is_toggled),
        Status::Pressed { is_toggled } => (EnabledStatus::Pressed, is_toggled),
        Status::Disabled { .. } => {
            return Style {
                background: Background::Color(theme.surface(Surface::Inset).into()),
                background_border_width: theme.appearance().border.control,
                background_border_color: theme.colors().borders.subtle.into(),
                foreground: Background::Color(theme.colors().content.disabled.into()),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                thumb_shadow: Shadow::default(),
                text_color: Some(theme.colors().content.disabled.into()),
                border_radius: Some(theme.appearance().radius.full.into()),
                padding_ratio: 0.10,
            };
        }
    };

    let semantic = match variant {
        Variant::Standard => theme.colors().accent,
        Variant::Invalid => theme.colors().danger,
        Variant::Semantic(intent) => theme.colors().semantic(intent),
    };

    let (thumb, thumb_border_width, thumb_border_color) = match theme.definition().polarity {
        Polarity::Light => (
            theme.surface(Surface::Overlay),
            if is_toggled {
                0.0
            } else {
                theme.appearance().border.hairline
            },
            if is_toggled {
                Color::TRANSPARENT
            } else {
                theme.colors().borders.subtle.into()
            },
        ),
        Polarity::Dark => (theme.colors().content.primary, 0.0, Color::TRANSPARENT),
    };

    let track = if is_toggled {
        let target = theme.definition().contrast.targets().boundary;
        let base = contrast::adjust_foreground(semantic.solid.active.color, &[thumb], target)
            .unwrap_or(semantic.solid.active.color);

        if base == semantic.solid.active.color {
            match enabled {
                EnabledStatus::Active => semantic.solid.active.color,
                EnabledStatus::Hovered => semantic.solid.hovered.color,
                EnabledStatus::Pressed => semantic.solid.pressed.color,
            }
        } else {
            let delta = match enabled {
                EnabledStatus::Active => 0.0,
                EnabledStatus::Hovered => -0.035,
                EnabledStatus::Pressed => -0.07,
            };
            shift_lightness(base, delta)
        }
    } else {
        match enabled {
            EnabledStatus::Active => theme.surface(Surface::Inset),
            EnabledStatus::Hovered => theme.interaction_on(Surface::Inset, Interaction::Hover),
            EnabledStatus::Pressed => theme.interaction_on(Surface::Inset, Interaction::Pressed),
        }
    };

    let border = match variant {
        Variant::Invalid => semantic.border,
        Variant::Standard | Variant::Semantic(_) if is_toggled => track,
        Variant::Standard | Variant::Semantic(_) => theme.colors().borders.strong,
    };

    Style {
        background: Background::Color(track.into()),
        background_border_width: theme.appearance().border.control,
        background_border_color: border.into(),
        foreground: Background::Color(thumb.into()),
        foreground_border_width: thumb_border_width,
        foreground_border_color: thumb_border_color,
        thumb_shadow: thumb_shadow(theme),
        text_color: Some(theme.colors().content.secondary.into()),
        border_radius: Some(theme.appearance().radius.full.into()),
        padding_ratio: 0.10,
    }
}

fn shift_lightness(color: MoonveilColor, delta: f32) -> MoonveilColor {
    if delta == 0.0 {
        return color;
    }

    let [lightness, chroma, hue, alpha] = Oklch::from(color).components();
    Oklch::new((lightness + delta).clamp(0.08, 0.98), chroma, hue, alpha).into()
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

struct State<P: text::Paragraph> {
    paragraph: text::paragraph::Plain<P>,
    position: Animation<bool>,
    press: Animation<bool>,
    is_pressed: bool,
    now: Instant,
    last_status: Option<Status>,
}

impl<P: text::Paragraph> State<P> {
    fn new(is_toggled: bool) -> Self {
        Self {
            paragraph: text::paragraph::Plain::default(),
            position: new_position_animation(is_toggled),
            press: new_press_animation(false),
            is_pressed: false,
            now: Instant::now(),
            last_status: None,
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.position.is_animating(now) || self.press.is_animating(now)
    }
}

fn new_position_animation(is_toggled: bool) -> Animation<bool> {
    Animation::new(is_toggled)
        .duration(TOGGLE_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

fn new_press_animation(is_pressed: bool) -> Animation<bool> {
    Animation::new(is_pressed)
        .duration(PRESS_DURATION)
        .easing(animation::Easing::EaseOutCubic)
}

impl<Message> widget::Meta for Toggle<'_, Message> {}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Toggle<'_, Message>
where
    Renderer: text::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph>::new(self.is_toggled))
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Fit,
        }
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.children.resize_with(2, Tree::empty);

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if state.position.value() != self.is_toggled {
            if self.animated {
                let now = Instant::now();
                state.position.go_mut(self.is_toggled, now);
                state.now = now;
            } else {
                state.position = new_position_animation(self.is_toggled);
            }
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        tree.children.resize_with(2, Tree::empty);
        let limits = limits.width(self.width);

        let size = if renderer::CRISP {
            let scale_factor = renderer.hint_factor().unwrap_or(1.0);

            (self.size * scale_factor).round() / scale_factor
        } else {
            self.size
        };

        let track_width = if renderer::CRISP {
            let scale_factor = renderer.hint_factor().unwrap_or(1.0);

            (size * TRACK_ASPECT_RATIO * scale_factor).round() / scale_factor
        } else {
            size * TRACK_ASPECT_RATIO
        };

        let track = Size::new(track_width, size);

        let label = if let Some(label) = self.label.as_deref() {
            let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

            widget::text::layout(
                &mut state.paragraph,
                renderer,
                &limits.shrink(Size::new(track.width + self.spacing, 0.0)),
                label,
                widget::text::Format {
                    width: self.width,
                    height: Length::Fit,
                    line_height: self.line_height,
                    size: self.text_size,
                    font: self.font,
                    align_x: self.alignment,
                    align_y: alignment::Vertical::Top,
                    shaping: self.text_shaping,
                    wrapping: self.wrapping,
                    ellipsis: text::Ellipsis::None,
                },
            )
        } else {
            Size::ZERO
        };

        let spacing = if self.label.is_some() {
            self.spacing
        } else {
            0.0
        };

        layout::next_to_each_other(tree, track, label, spacing);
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
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if let Some(on_toggle) = &self.on_toggle {
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerPressed { .. }) => {
                    if cursor.is_over(layout.bounds()) {
                        state.is_pressed = true;
                        let now = Instant::now();
                        state.now = now;

                        if self.animated {
                            state.press.go_mut(true, now);
                        } else {
                            state.press = new_press_animation(true);
                        }

                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerLifted { .. }) => {
                    if state.is_pressed {
                        state.is_pressed = false;
                        let now = Instant::now();
                        state.now = now;

                        if self.animated {
                            state.press.go_mut(false, now);
                        } else {
                            state.press = new_press_animation(false);
                        }

                        if cursor.is_over(layout.bounds()) {
                            shell.publish(on_toggle(!self.is_toggled));
                        }

                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
                Event::Touch(touch::Event::FingerLost { .. }) => {
                    if state.is_pressed {
                        state.is_pressed = false;
                        let now = Instant::now();
                        state.now = now;

                        if self.animated {
                            state.press.go_mut(false, now);
                        } else {
                            state.press = new_press_animation(false);
                        }

                        shell.request_redraw();
                    }
                }
                _ => {}
            }
        } else if state.is_pressed {
            state.is_pressed = false;
            let now = Instant::now();
            state.now = now;
            state.press = new_press_animation(false);
        }

        let current_status = self.status(cursor.is_over(layout.bounds()), state.is_pressed);

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = *now;
            state.last_status = Some(current_status);

            if state.position.value() != self.is_toggled {
                if self.animated {
                    state.position.go_mut(self.is_toggled, *now);
                } else {
                    state.position = new_position_animation(self.is_toggled);
                }
            }

            if state.is_animating(*now) && layout.bounds().intersection(viewport).is_some() {
                shell.request_redraw();
            }
        } else if state
            .last_status
            .is_some_and(|status| status != current_status)
        {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            if self.on_toggle.is_some() {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::NotAllowed
            }
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();

        let position_t = state.position.interpolate(0.0_f32, 1.0_f32, state.now);
        let press_t = if self.on_toggle.is_some() {
            state.press.interpolate(0.0_f32, 1.0_f32, state.now)
        } else {
            0.0
        };

        let status = state
            .last_status
            .unwrap_or_else(|| self.status(false, state.is_pressed));

        let style = if position_t <= 0.001 {
            theme.style(&self.class, status.with_toggled(false))
        } else if position_t >= 0.999 {
            theme.style(&self.class, status.with_toggled(true))
        } else {
            let off = theme.style(&self.class, status.with_toggled(false));
            let on = theme.style(&self.class, status.with_toggled(true));
            blend_style(off, on, position_t)
        };

        let mut children = layout.iter(&tree.children);
        let (track_layout, _) = children.next().unwrap();

        if self.label.is_some() {
            let (label_layout, _) = children.next().unwrap();

            widget::text::draw(
                renderer,
                defaults,
                label_layout.bounds(),
                state.paragraph.raw(),
                widget::text::Style {
                    color: style.text_color,
                    selection: None,
                },
                theme.selection(),
                viewport,
            );
        }

        let bounds = track_layout.bounds();
        let border_radius = style
            .border_radius
            .unwrap_or_else(|| border::Radius::new(bounds.height / 2.0));

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    radius: border_radius,
                    width: style.background_border_width,
                    color: style.background_border_color,
                },
                ..renderer::Quad::default()
            },
            style.background,
        );

        let thumb_bounds = thumb_geometry(
            if renderer::CRISP {
                let scale_factor = renderer.hint_factor().unwrap_or(1.0);
                bounds.hint(scale_factor)
            } else {
                bounds
            },
            style.padding_ratio,
            position_t,
            press_t,
        );

        renderer.fill_quad(
            renderer::Quad {
                bounds: thumb_bounds,
                border: Border {
                    radius: border_radius,
                    width: style.foreground_border_width,
                    color: style.foreground_border_color,
                },
                shadow: style.thumb_shadow,
                ..renderer::Quad::default()
            },
            style.foreground,
        );
    }
}

fn thumb_geometry(
    bounds: Rectangle,
    padding_ratio: f32,
    position_t: f32,
    press_t: f32,
) -> Rectangle {
    let padding = (padding_ratio * bounds.height).round();
    let inner_x = bounds.x + padding;
    let inner_width = (bounds.width - 2.0 * padding).max(0.0);
    let thumb_diameter = (bounds.height - 2.0 * padding).max(0.0);

    let max_stretch =
        (thumb_diameter * PRESS_STRETCH_RATIO).min((inner_width - thumb_diameter).max(0.0));
    let thumb_width = thumb_diameter + max_stretch * press_t.clamp(0.0, 1.0);
    let travel = (inner_width - thumb_width).max(0.0);

    Rectangle {
        x: inner_x + travel * position_t.clamp(0.0, 1.0),
        y: bounds.y + padding,
        width: thumb_width,
        height: thumb_diameter,
    }
}

fn blend_style(off: Style, on: Style, t: f32) -> Style {
    Style {
        background: blend_background(off.background, on.background, t),
        background_border_width: lerp(off.background_border_width, on.background_border_width, t),
        background_border_color: blend_color(
            off.background_border_color,
            on.background_border_color,
            t,
        ),
        foreground: blend_background(off.foreground, on.foreground, t),
        foreground_border_width: lerp(off.foreground_border_width, on.foreground_border_width, t),
        foreground_border_color: blend_color(
            off.foreground_border_color,
            on.foreground_border_color,
            t,
        ),
        thumb_shadow: Shadow {
            color: blend_color(off.thumb_shadow.color, on.thumb_shadow.color, t),
            offset: Vector::new(
                lerp(off.thumb_shadow.offset.x, on.thumb_shadow.offset.x, t),
                lerp(off.thumb_shadow.offset.y, on.thumb_shadow.offset.y, t),
            ),
            blur_radius: lerp(off.thumb_shadow.blur_radius, on.thumb_shadow.blur_radius, t),
        },
        text_color: match (off.text_color, on.text_color) {
            (Some(a), Some(b)) => Some(blend_color(a, b, t)),
            (a, b) => {
                if t < 0.5 {
                    a
                } else {
                    b
                }
            }
        },
        border_radius: if t < 0.5 {
            off.border_radius
        } else {
            on.border_radius
        },
        padding_ratio: lerp(off.padding_ratio, on.padding_ratio, t),
    }
}

fn blend_background(off: Background, on: Background, t: f32) -> Background {
    match (off, on) {
        (Background::Color(a), Background::Color(b)) => Background::Color(blend_color(a, b, t)),
        _ => {
            if t < 0.5 {
                off
            } else {
                on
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Definition, Elevation, Radii};
    use iced_core::{Point, Shell, shell, window};

    fn layout_toggle<Message>(widget: &mut Toggle<'_, Message>) -> Tree {
        let mut tree = Tree::new::<Message, Theme, ()>(widget);
        tree.diff::<Message, Theme, ()>(widget);
        let limits = layout::Limits::new(Size::ZERO, Size::new(400.0, 200.0));
        <Toggle<'_, Message> as Widget<Message, Theme, ()>>::layout(
            widget,
            &mut tree,
            &(),
            &limits,
        );
        tree
    }

    fn send_event<Message>(
        widget: &mut Toggle<'_, Message>,
        tree: &mut Tree,
        event: Event,
        cursor: mouse::Cursor,
    ) -> (Vec<Message>, bool) {
        let mut bus = shell::Bus::default();
        let viewport = Rectangle::with_size(Size::new(400.0, 200.0));
        let layout = Layout::new(tree.size);
        let redraw_requested = {
            let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
            <Toggle<'_, Message> as Widget<Message, Theme, ()>>::update(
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
    fn thumb_anchors_to_active_side_when_pressed() {
        let bounds = Rectangle::with_size(Size::new(35.0, 20.0));

        let off_idle = thumb_geometry(bounds, 0.10, 0.0, 0.0);
        let off_pressed = thumb_geometry(bounds, 0.10, 0.0, 1.0);
        assert_eq!(off_idle.x, 2.0);
        assert_eq!(off_idle.width, 16.0);
        assert_eq!(off_pressed.x, off_idle.x);
        assert!(off_pressed.width > off_idle.width);

        let on_idle = thumb_geometry(bounds, 0.10, 1.0, 0.0);
        let on_pressed = thumb_geometry(bounds, 0.10, 1.0, 1.0);
        assert_eq!(on_idle.x + on_idle.width, bounds.width - 2.0);
        assert_eq!(on_pressed.x + on_pressed.width, bounds.width - 2.0);
        assert!(on_pressed.width > on_idle.width);
    }

    #[test]
    fn press_and_release_inside_emits_toggled_value() {
        let mut widget = toggle(false).on_toggle(|next| next);
        let mut tree = layout_toggle(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(10.0, 10.0));

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        assert!(messages.is_empty());

        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            inside,
        );
        assert_eq!(messages, vec![true]);
    }

    #[test]
    fn releasing_outside_cancels_toggle() {
        let mut widget = toggle(false).on_toggle(|next| next);
        let mut tree = layout_toggle(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(10.0, 10.0));
        let outside = mouse::Cursor::Available(Point::new(200.0, 100.0));

        send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            outside,
        );
        assert!(messages.is_empty());
    }

    #[test]
    fn disabled_toggle_ignores_input() {
        let mut widget = toggle::<bool>(false);
        let mut tree = layout_toggle(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(10.0, 10.0));

        send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        let (messages, _) = send_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            inside,
        );
        assert!(messages.is_empty());
    }

    #[test]
    fn external_state_change_triggers_animation_and_redraw() {
        let mut widget = toggle::<bool>(false).on_toggle(|next| next);
        let mut tree = layout_toggle(&mut widget);

        let mut next = toggle::<bool>(true).on_toggle(|next| next);
        <Toggle<'_, bool> as Widget<bool, Theme, ()>>::diff(&mut next, &mut tree);

        let now = Instant::now();
        let (_, redraw_requested) = send_event(
            &mut next,
            &mut tree,
            Event::Window(window::Event::RedrawRequested(now)),
            mouse::Cursor::Unavailable,
        );
        assert!(redraw_requested);

        let finished = now + TOGGLE_DURATION + Duration::from_millis(50);
        let (_, redraw_after_done) = send_event(
            &mut next,
            &mut tree,
            Event::Window(window::Event::RedrawRequested(finished)),
            mouse::Cursor::Unavailable,
        );
        assert!(!redraw_after_done);
    }

    #[test]
    fn appearance_respects_polarity_and_flat_sharp_themes() {
        let light = Theme::default_light();
        let dark = Theme::default_dark();

        let light_off = appearance(
            &light,
            Status::Active { is_toggled: false },
            Variant::Standard,
        );
        assert_eq!(
            light_off.foreground,
            Background::Color(light.surface(Surface::Overlay).into())
        );
        assert!(light_off.thumb_shadow.blur_radius > 0.0);

        let dark_off = appearance(
            &dark,
            Status::Active { is_toggled: false },
            Variant::Standard,
        );
        assert_eq!(
            dark_off.foreground,
            Background::Color(dark.colors().content.primary.into())
        );
        assert!(dark_off.thumb_shadow.blur_radius > 0.0);

        let flat_sharp = Theme::new(
            Definition::default_for(Polarity::Dark)
                .with_elevation(Elevation::FLAT)
                .with_radius(Radii::SHARP),
        )
        .expect("flat sharp theme resolves");
        let style = appearance(
            &flat_sharp,
            Status::Active { is_toggled: true },
            Variant::Standard,
        );
        assert_eq!(style.thumb_shadow, Shadow::default());
        assert_eq!(style.border_radius, Some(0.0.into()));
    }

    #[test]
    fn on_track_contrasts_with_consistent_light_thumb() {
        let themes = [
            Theme::default_light(),
            Theme::default_dark(),
            Theme::default_high_contrast(),
        ];
        let variants = [
            Variant::Standard,
            Variant::Invalid,
            Variant::Semantic(Intent::Accent),
            Variant::Semantic(Intent::Success),
            Variant::Semantic(Intent::Warning),
            Variant::Semantic(Intent::Danger),
        ];

        for theme in &themes {
            let target = theme.definition().contrast.targets().boundary;

            for variant in variants {
                let off = appearance(theme, Status::Active { is_toggled: false }, variant);
                let active = appearance(theme, Status::Active { is_toggled: true }, variant);
                let hovered = appearance(theme, Status::Hovered { is_toggled: true }, variant);
                let pressed = appearance(theme, Status::Pressed { is_toggled: true }, variant);

                assert_eq!(off.foreground, active.foreground);
                assert_ne!(active.background, hovered.background);
                assert_ne!(hovered.background, pressed.background);

                for style in [active, hovered, pressed] {
                    let (Background::Color(track), Background::Color(thumb)) =
                        (style.background, style.foreground)
                    else {
                        panic!("expected solid track and thumb colors");
                    };
                    let ratio = contrast::contrast_ratio(
                        MoonveilColor::from_rgba(thumb.r, thumb.g, thumb.b, thumb.a),
                        MoonveilColor::from_rgba(track.r, track.g, track.b, track.a),
                    );
                    assert!(
                        ratio >= target,
                        "theme {} variant {variant:?} contrast {ratio:.2} < {target:.2}",
                        theme.definition().metadata.name,
                    );
                }
            }
        }
    }
}
