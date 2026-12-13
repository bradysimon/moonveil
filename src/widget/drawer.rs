//! A composable slide-in drawer anchored to a window edge over a base element.
//!
//! Drawers support all four window edges via [`Position`] and include
//! [`Variant::Sheet`] (rounded inner corners) and [`Variant::Floating`] (inset
//! from window edges with rounded corners on all sides).
//!
//! The drawer lifecycle is externally controlled with [`State`] and lifecycle
//! events are emitted as [`Message`] so parent state can keep content mounted
//! until close animations are fully complete.

use crate::{
    Element, Theme, icon, spacing,
    token::Surface,
    widget::{Compose, Composed, button, column, container, row, svg, text},
};
use iced_core::Widget as _;
use iced_core::{
    Alignment, Animation, Background, Border, Color, Event, Length, Padding, Rectangle, Shadow,
    Size, Vector,
    alignment::Horizontal::Right,
    animation,
    border::Radius,
    keyboard,
    layout::{Layout, Limits},
    mouse, overlay,
    renderer::{self, Quad},
    time::{Duration, Instant},
    touch,
    widget::{Operation, Tree, tree},
    window,
};
use iced_widget::space;

/// The default width used by a side drawer (`Left` or `Right`).
pub const DEFAULT_WIDTH: Length = Length::Fixed(380.0);

const FLOATING_INSET: f32 = spacing::MD;
const ANIMATION_DURATION: Duration = Duration::from_millis(500);

/// Drawer lifecycle message emitted by the drawer widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The drawer has finished opening.
    Opened,
    /// The user requested the drawer to close.
    Close,
    /// The drawer has finished closing.
    /// Primarily used for animated drawers to signal the end of the closing animation.
    Closed,
}

/// Actions that the drawer informs the main app about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The drawer has been closed and the parent app should clean up any necessary state.
    Closed,
}

/// The visual status of the drawer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    /// The drawer is fully closed.
    #[default]
    Closed,
    /// The drawer is in the process of opening and animating in.
    Opening,
    /// The drawer is open and visible.
    Open,
    /// The drawer is in the process of closing and animating out.
    Closing,
}

/// The window edge to which a [`Drawer`] is anchored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Position {
    /// Anchored to the left edge, sliding in from the left.
    Left,
    /// Anchored to the right edge, sliding in from the right.
    #[default]
    Right,
    /// Anchored to the top edge, sliding down from the top.
    Top,
    /// Anchored to the bottom edge, sliding up from the bottom.
    Bottom,
}

impl Position {
    fn is_horizontal(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// External drawer state managed by the parent app.
#[derive(Debug, Clone, Copy)]
pub struct State {
    /// The current visual status of the drawer.
    /// Animated drawers will use [`Status::Opening`] and [`Status::Closing`] states.
    status: Status,
    /// Whether the drawer should animate when opening or closing.
    is_animated: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            status: Status::Closed,
            is_animated: true,
        }
    }
}

impl State {
    /// Sets whether the drawer should animate when opening or closing.
    #[must_use]
    pub fn animated(mut self, animated: bool) -> Self {
        self.is_animated = animated;
        self
    }

    /// Sets the drawer state to open.
    pub fn open(&mut self) {
        self.status = if self.is_animated {
            Status::Opening
        } else {
            Status::Open
        };
    }

    /// Closes the drawer, either immediately closing if not animated or starting the closing animation.
    pub fn close(&mut self) {
        if self.is_animated {
            self.status = Status::Closing;
        } else {
            self.status = Status::Closed;
        }
    }

    /// Applies a drawer lifecycle message to this state.
    #[must_use]
    pub fn update(&mut self, message: Message) -> Option<Action> {
        match message {
            Message::Opened => {
                self.status = Status::Open;
                None
            }
            Message::Close => {
                if self.is_animated {
                    if self.status != Status::Closing {
                        self.status = Status::Closing;
                    }
                    None
                } else {
                    self.status = Status::Closed;
                    Some(Action::Closed)
                }
            }
            Message::Closed => {
                self.status = Status::Closed;
                Some(Action::Closed)
            }
        }
    }

    /// Returns the current status.
    pub fn status(&self) -> Status {
        self.status
    }

    /// Returns whether this drawer state is configured to animate.
    pub fn is_animated(&self) -> bool {
        self.is_animated
    }

    /// Returns true when the drawer target state is open.
    pub fn is_open(&self) -> bool {
        matches!(self.status, Status::Opening | Status::Open)
    }

    /// Returns true while drawer content should be rendered.
    pub fn is_visible(&self) -> bool {
        self.status != Status::Closed
    }
}

/// The visual style of a drawer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The color drawn behind the drawer panel.
    pub scrim: Color,
    /// The background of the drawer panel.
    pub background: Background,
    /// The default text color inside the drawer panel.
    pub text_color: Color,
    /// The border of the drawer panel.
    ///
    /// For flush variants ([`Variant::Standard`] and [`Variant::Sheet`]),
    /// borders are only shown along edges facing the underlay and corner radii
    /// are applied only to inner-facing corners. For [`Variant::Floating`],
    /// all four edges and corners are shown.
    pub border: Border,
    /// The shadow cast by the drawer panel.
    pub shadow: Shadow,
}

/// A custom drawer style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme) -> Style + 'a>;

/// A built-in Moonveil drawer style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A flush edge-anchored drawer panel, suited for side inspectors and navigation.
    #[default]
    Standard,
    /// A sheet with rounded inner corners, intended for [`Position::Bottom`] placement.
    Sheet,
    /// A floating panel inset from the window edges with rounded corners on all sides.
    Floating,
}

/// A built-in variant or downstream custom style function.
pub enum Class<'a> {
    /// A built-in style.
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

/// The theme catalog used to style a drawer.
pub trait Catalog {
    /// The drawer style class type.
    type Class<'a>;

    /// Returns the default drawer class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a drawer class into a style.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

impl Catalog for Theme {
    type Class<'a> = Class<'a>;

    fn default<'a>() -> Self::Class<'a> {
        Class::default()
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        match class {
            Class::Variant(variant) => appearance(self, *variant),
            Class::Custom(style) => style(self),
        }
    }
}

/// Returns the style for a built-in drawer variant.
pub fn appearance(theme: &Theme, variant: Variant) -> Style {
    match variant {
        Variant::Standard => Style {
            scrim: theme.colors().surfaces.scrim.into(),
            background: Background::Color(theme.surface(Surface::Overlay).into()),
            text_color: theme.colors().content.primary.into(),
            border: Border {
                color: theme.colors().borders.standard.into(),
                width: theme.appearance().border.hairline,
                radius: 0.0.into(),
            },
            shadow: theme.appearance().shadow.modal.into(),
        },
        Variant::Sheet => Style {
            scrim: theme.colors().surfaces.scrim.into(),
            background: Background::Color(theme.surface(Surface::Overlay).into()),
            text_color: theme.colors().content.primary.into(),
            border: Border {
                color: theme.colors().borders.standard.into(),
                width: theme.appearance().border.control,
                radius: theme.appearance().radius.xl.into(),
            },
            shadow: theme.appearance().shadow.modal.into(),
        },
        Variant::Floating => Style {
            scrim: theme.colors().surfaces.scrim.into(),
            background: Background::Color(theme.surface(Surface::Overlay).into()),
            text_color: theme.colors().content.primary.into(),
            border: Border {
                color: theme.colors().borders.standard.into(),
                width: theme.appearance().border.control,
                radius: theme.appearance().radius.lg.into(),
            },
            shadow: theme.appearance().shadow.modal.into(),
        },
    }
}

/// Creates a new [`Drawer`] wrapping the given `base` element.
///
/// The external [`State`] controls whether the drawer target is open or closing.
///
/// Wrap other layered widgets (such as a snackbar) in `base` so they render beneath the scrim.
pub fn drawer<'a, Message, Renderer>(
    base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    state: &'a State,
    config: Option<Config<'a, Message, Renderer>>,
) -> Drawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    Drawer::new(base, state, config)
}

/// Describes what to show inside a [`Drawer`] panel.
///
/// Bundles the body content, optional title, sizing, and footer action buttons
/// into a single value that can be passed as `Option<Config>` to [`drawer()`].
pub struct Config<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    /// Optional title shown in the drawer header.
    title: Option<String>,
    /// Optional close button label.
    close_label: Option<String>,
    /// Whether to show the header close button.
    show_close_button: bool,
    /// Optional explicit width of the drawer panel.
    width: Option<Length>,
    /// Optional explicit height of the drawer panel.
    height: Option<Length>,
    /// Body content shown inside the drawer panel.
    content: Element<'a, Message, Renderer>,
    /// Footer action widgets rendered at the bottom of the panel.
    actions: Vec<Element<'a, Message, Renderer>>,
}

impl<'a, Message, Renderer> Config<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    /// Creates a new [`Config`] with the given body content.
    pub fn new(content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a) -> Self {
        Self {
            title: None,
            close_label: None,
            show_close_button: true,
            width: None,
            height: None,
            content: iced_core::Widget::_boxed(content),
            actions: Vec::new(),
        }
    }

    /// Sets an optional drawer title shown in the header.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the text shown by the close button.
    #[must_use]
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// Sets whether the header close button is shown.
    #[must_use]
    pub fn show_close_button(mut self, show: bool) -> Self {
        self.show_close_button = show;
        self
    }

    /// Sets the width of the drawer panel.
    ///
    /// Defaults to [`DEFAULT_WIDTH`] for [`Position::Left`] and [`Position::Right`],
    /// and [`Length::Fill`] for [`Position::Top`] and [`Position::Bottom`].
    /// Bounded lengths such as `Length::Fill.max(560)` can be used to cap width.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Sets the height of the drawer panel.
    ///
    /// Defaults to [`Length::Fill`] for [`Position::Left`] and [`Position::Right`],
    /// and [`Length::Shrink`] for [`Position::Top`] and [`Position::Bottom`].
    /// Bounded lengths such as `Length::Fit.max(400)` can be used to cap height.
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Adds an action element to the drawer footer.
    #[must_use]
    pub fn push_action(
        mut self,
        action: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    ) -> Self {
        self.actions.push(iced_core::Widget::_boxed(action));
        self
    }

    /// Adds multiple action elements to the drawer footer.
    #[must_use]
    pub fn actions(
        mut self,
        actions: impl IntoIterator<Item = Element<'a, Message, Renderer>>,
    ) -> Self {
        self.actions.extend(actions);
        self
    }
}

/// A composable slide-in drawer wrapper anchored to a window edge.
///
/// Use [`drawer()`] to create a `Drawer`, passing `Some(config)` while
/// `state.is_visible()` is `true` and `None` once closed.
pub struct Drawer<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    inner: Composed<Settings<'a, Message, Renderer>>,
}

struct Settings<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    content: Element<'a, Message, Renderer>,
    open: bool,
    on_update: Option<Box<dyn Fn(self::Message) -> Message + 'a>>,
    title: Option<String>,
    close_label: Option<String>,
    show_close_button: bool,
    width: Option<Length>,
    height: Option<Length>,
    position: Position,
    backdrop_close: bool,
    esc_close: bool,
    animate: bool,
    actions: Vec<Element<'a, Message, Renderer>>,
    class: <Theme as Catalog>::Class<'a>,
}

impl<'a, Message, Renderer> Drawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    /// Creates a new [`Drawer`] with the given base element, state, and optional config.
    pub fn new(
        base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
        state: &State,
        config: Option<Config<'a, Message, Renderer>>,
    ) -> Self {
        let (content, title, close_label, show_close_button, width, height, actions, open) =
            match config {
                Some(config) => (
                    config.content,
                    config.title,
                    config.close_label,
                    config.show_close_button,
                    config.width,
                    config.height,
                    config.actions,
                    state.is_open(),
                ),
                None => (
                    iced_core::Widget::_boxed(space()),
                    None,
                    None,
                    true,
                    None,
                    None,
                    Vec::new(),
                    false,
                ),
            };

        Self {
            inner: Settings {
                base: iced_core::Widget::_boxed(base),
                content,
                open,
                on_update: None,
                title,
                close_label,
                show_close_button,
                width,
                height,
                position: Position::default(),
                backdrop_close: true,
                esc_close: true,
                animate: state.is_animated(),
                actions,
                class: <Theme as Catalog>::default(),
            }
            .into(),
        }
    }

    /// Sets the window edge where the drawer is anchored.
    #[must_use]
    pub fn position(mut self, position: Position) -> Self {
        self.inner
            .configure(|settings| settings.position = position);
        self
    }

    /// Sets the app message mapper for drawer lifecycle events.
    #[must_use]
    pub fn on_update(mut self, mapper: impl Fn(self::Message) -> Message + 'a) -> Self {
        self.inner
            .configure(|settings| settings.on_update = Some(Box::new(mapper)));
        self
    }

    /// Sets whether clicking the backdrop will close the drawer.
    #[must_use]
    pub fn backdrop_close(mut self, enabled: bool) -> Self {
        self.inner
            .configure(|settings| settings.backdrop_close = enabled);
        self
    }

    /// Sets whether pressing `Esc` will close the drawer.
    #[must_use]
    pub fn esc_close(mut self, enabled: bool) -> Self {
        self.inner
            .configure(|settings| settings.esc_close = enabled);
        self
    }

    /// Sets a built-in Moonveil drawer variant.
    #[must_use]
    pub fn class(mut self, variant: Variant) -> Self {
        self.inner
            .configure(|settings| settings.class = Class::Variant(variant));
        self
    }

    /// Sets a custom drawer style function.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self {
        self.inner
            .configure(|settings| settings.class = Class::Custom(Box::new(style)));
        self
    }

    #[allow(clippy::too_many_arguments)]
    fn build_overlay_parts(
        content: Element<'a, Message, Renderer>,
        title_text: Option<String>,
        close_label: Option<String>,
        show_close_button: bool,
        width: Length,
        height: Length,
        padding: Padding,
        actions: Vec<Element<'a, Message, Renderer>>,
        close_message: Option<Message>,
        backdrop_close: bool,
    ) -> (
        Element<'a, Message, Renderer>,
        Element<'a, Message, Renderer>,
    )
    where
        Renderer: iced_core::svg::Renderer + iced_core::text::Renderer,
    {
        let header: Option<Element<'a, Message, Renderer>> =
            if title_text.is_some() || show_close_button {
                let title: Element<'a, Message, Renderer> = title_text
                    .map(|title| text(title).size(text::Size::Title)._boxed())
                    .unwrap_or_else(|| space()._boxed());

                let close_button: Option<Element<'a, Message, Renderer>> =
                    show_close_button.then(|| {
                        let close_content: Element<'a, Message, Renderer> =
                            if let Some(label) = close_label {
                                row([
                                    svg(icon::close())
                                        .width(14)
                                        .height(14)
                                        .class(svg::Variant::Primary)
                                        ._boxed(),
                                    text(label).size(14)._boxed(),
                                ])
                                .spacing(6)
                                .align_y(Alignment::Center)
                                ._boxed()
                            } else {
                                svg(icon::close())
                                    .width(16)
                                    .height(16)
                                    .class(svg::Variant::Primary)
                                    ._boxed()
                            };

                        let control = button(close_content)
                            .padding(6)
                            .class(button::Variant::Ghost);

                        if let Some(message) = close_message.clone() {
                            control.on_press(message)._boxed()
                        } else {
                            control._boxed()
                        }
                    });

                let mut items = vec![title, space::horizontal()._boxed()];
                if let Some(close_button) = close_button {
                    items.push(close_button);
                }

                Some(row(items).align_y(Alignment::Center)._boxed())
            } else {
                None
            };

        let expand_body = height.is_fill() || matches!(height, Length::Fixed(_));
        let body_content: Element<'a, Message, Renderer> = if expand_body {
            container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                ._boxed()
        } else {
            content
        };

        let body = column![
            header,
            body_content,
            (!actions.is_empty()).then(move || {
                container(row(actions).spacing(spacing::SM).align_y(Alignment::Center))
                    .width(Length::Fill)
                    .align_x(Right)
                    ._boxed()
            })
        ]
        .spacing(spacing::MD);

        let panel: Element<'a, Message, Renderer> = container(body)
            .padding(padding)
            .width(width)
            .height(height)
            ._boxed();

        let backdrop_target = if backdrop_close {
            if let Some(message) = close_message {
                iced_widget::mouse_area(space().width(Length::Fill).height(Length::Fill))
                    .on_press(message)
                    ._boxed()
            } else {
                space().width(Length::Fill).height(Length::Fill)._boxed()
            }
        } else {
            space().width(Length::Fill).height(Length::Fill)._boxed()
        };

        (backdrop_target, panel)
    }
}

impl<'a, Message, Renderer> iced_core::widget::Meta for Drawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    super::delegate::meta!(inner);
}

impl<'a, Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for Drawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    super::delegate::widget!(inner);
}

impl<'a, Message, Renderer> Compose for Settings<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::text::Renderer + iced_core::svg::Renderer + 'a,
{
    type View = ResolvedDrawer<'a, Message, Renderer>;

    fn view(self) -> Self::View {
        build(self)
    }
}

fn position_radius(radius: Radius, position: Position) -> Radius {
    match position {
        Position::Bottom => Radius {
            top_left: radius.top_left,
            top_right: radius.top_right,
            bottom_right: 0.0,
            bottom_left: 0.0,
        },
        Position::Top => Radius {
            top_left: 0.0,
            top_right: 0.0,
            bottom_right: radius.bottom_right,
            bottom_left: radius.bottom_left,
        },
        Position::Right => Radius {
            top_left: radius.top_left,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: radius.bottom_left,
        },
        Position::Left => Radius {
            top_left: 0.0,
            top_right: radius.top_right,
            bottom_right: radius.bottom_right,
            bottom_left: 0.0,
        },
    }
}

fn panel_quad_bounds(
    panel_bounds: Rectangle,
    container_bounds: Rectangle,
    position: Position,
    border_width: f32,
) -> Rectangle {
    const EDGE_EPSILON: f32 = 0.5;

    let flush_left = match position {
        Position::Left => true,
        Position::Right => false,
        Position::Top | Position::Bottom => panel_bounds.x <= container_bounds.x + EDGE_EPSILON,
    };
    let flush_right = match position {
        Position::Right => true,
        Position::Left => false,
        Position::Top | Position::Bottom => {
            panel_bounds.x + panel_bounds.width
                >= container_bounds.x + container_bounds.width - EDGE_EPSILON
        }
    };
    let flush_top = match position {
        Position::Top => true,
        Position::Bottom => false,
        Position::Left | Position::Right => panel_bounds.y <= container_bounds.y + EDGE_EPSILON,
    };
    let flush_bottom = match position {
        Position::Bottom => true,
        Position::Top => false,
        Position::Left | Position::Right => {
            panel_bounds.y + panel_bounds.height
                >= container_bounds.y + container_bounds.height - EDGE_EPSILON
        }
    };

    let left = if flush_left { border_width } else { 0.0 };
    let right = if flush_right { border_width } else { 0.0 };
    let top = if flush_top { border_width } else { 0.0 };
    let bottom = if flush_bottom { border_width } else { 0.0 };

    Rectangle {
        x: panel_bounds.x - left,
        y: panel_bounds.y - top,
        width: panel_bounds.width + left + right,
        height: panel_bounds.height + top + bottom,
    }
}

fn build<'a, Message, Renderer>(
    drawer: Settings<'a, Message, Renderer>,
) -> ResolvedDrawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    let Settings {
        base,
        content,
        open,
        on_update,
        title,
        close_label,
        show_close_button,
        width,
        height,
        position,
        backdrop_close,
        esc_close,
        animate,
        actions,
        class,
    } = drawer;

    let close_intent_message = on_update.as_ref().map(|map| map(self::Message::Close));
    let on_opened = on_update.as_ref().map(|map| map(self::Message::Opened));
    let on_closed = on_update.as_ref().map(|map| map(self::Message::Closed));

    let resolved_width = width.unwrap_or(if position.is_horizontal() {
        Length::Fill
    } else {
        DEFAULT_WIDTH
    });
    let resolved_height = height.unwrap_or(if position.is_horizontal() {
        Length::Shrink
    } else {
        Length::Fill
    });
    let padding = Padding::new(spacing::LG);

    let (backdrop_target, panel) = Drawer::build_overlay_parts(
        content,
        title,
        close_label,
        show_close_button,
        resolved_width,
        resolved_height,
        padding,
        actions,
        close_intent_message.clone(),
        backdrop_close,
    );

    let floating = matches!(class, Class::Variant(Variant::Floating));

    ResolvedDrawer {
        base,
        backdrop_target,
        panel,
        position,
        floating,
        open,
        on_opened,
        on_close_intent: close_intent_message,
        on_closed,
        esc_close,
        animate,
        class,
    }
}

struct ResolvedDrawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    backdrop_target: Element<'a, Message, Renderer>,
    panel: Element<'a, Message, Renderer>,
    position: Position,
    floating: bool,
    open: bool,
    on_opened: Option<Message>,
    on_close_intent: Option<Message>,
    on_closed: Option<Message>,
    esc_close: bool,
    animate: bool,
    class: <Theme as Catalog>::Class<'a>,
}

struct WidgetState {
    panel: Animation<bool>,
    underlay: Animation<bool>,
    now: Instant,
    was_open: bool,
    opened_emitted: bool,
    closed_emitted: bool,
}

impl WidgetState {
    fn new() -> Self {
        Self {
            panel: Animation::new(false)
                .duration(ANIMATION_DURATION)
                .easing(animation::Easing::EaseOutQuart),
            underlay: Animation::new(false)
                .duration(ANIMATION_DURATION)
                .easing(animation::Easing::EaseOutCubic),
            now: Instant::now(),
            was_open: false,
            opened_emitted: false,
            closed_emitted: false,
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.panel.is_animating(now) || self.underlay.is_animating(now)
    }
}

impl<'a, Message, Renderer> ResolvedDrawer<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    fn panel_progress(&self, state: &WidgetState) -> f32 {
        if self.animate {
            state.panel.interpolate(0.0, 1.0, state.now).clamp(0.0, 1.0)
        } else if self.open {
            1.0
        } else {
            0.0
        }
    }

    fn underlay_progress(&self, state: &WidgetState) -> f32 {
        if self.animate {
            state
                .underlay
                .interpolate(0.0, 1.0, state.now)
                .clamp(0.0, 1.0)
        } else if self.open {
            1.0
        } else {
            0.0
        }
    }

    fn is_showing(&self, state: &WidgetState) -> bool {
        self.underlay_progress(state) > 0.0
            || self.panel_progress(state) > 0.0
            || self.open
            || (self.animate && state.is_animating(state.now))
    }

    fn is_transitioning(&self, state: &WidgetState) -> bool {
        self.animate && (state.panel.value() != self.open || state.is_animating(state.now))
    }

    fn did_close(&self, state: &WidgetState) -> bool {
        self.animate
            && !self.open
            && state.was_open
            && !self.is_transitioning(state)
            && self.underlay_progress(state) <= f32::EPSILON
            && self.panel_progress(state) <= f32::EPSILON
    }

    fn did_open(&self, state: &WidgetState) -> bool {
        self.open
            && (!self.animate
                || (!self.is_transitioning(state)
                    && self.underlay_progress(state) >= 1.0 - f32::EPSILON
                    && self.panel_progress(state) >= 1.0 - f32::EPSILON))
    }

    fn inset(&self) -> f32 {
        if self.floating { FLOATING_INSET } else { 0.0 }
    }

    fn slide_offset(&self, panel_bounds: Rectangle, progress: f32) -> Vector {
        let remaining = 1.0 - progress;
        let inset = self.inset();
        match self.position {
            Position::Right => Vector::new(remaining * (panel_bounds.width + inset), 0.0),
            Position::Left => Vector::new(-remaining * (panel_bounds.width + inset), 0.0),
            Position::Bottom => Vector::new(0.0, remaining * (panel_bounds.height + inset)),
            Position::Top => Vector::new(0.0, -remaining * (panel_bounds.height + inset)),
        }
    }
}

impl<Message, Renderer> iced_core::widget::Meta for ResolvedDrawer<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
}

impl<Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for ResolvedDrawer<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<WidgetState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(WidgetState::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.base, &mut self.backdrop_target, &mut self.panel]);
    }

    fn size(&self) -> Size<Length> {
        self.base.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) {
        self.base.layout(&mut tree.children[0], renderer, limits);
        let size = tree.children[0].size;
        let overlay_limits = Limits::new(Size::ZERO, size);
        self.backdrop_target.layout(
            &mut tree.children[1],
            renderer,
            &overlay_limits.width(Length::Fill).height(Length::Fill),
        );

        let inset = self.inset();
        let available_width = (size.width - 2.0 * inset).max(0.0);
        let available_height = (size.height - 2.0 * inset).max(0.0);
        let panel_limits = Limits::new(Size::ZERO, Size::new(available_width, available_height));

        self.panel
            .layout(&mut tree.children[2], renderer, &panel_limits);

        let panel = tree.children[2].size;
        tree.size = size;
        tree.children[0].translation = Vector::ZERO;
        tree.children[1].translation = Vector::ZERO;
        tree.children[2].translation = match self.position {
            Position::Right => Vector::new(
                (size.width - panel.width - inset).max(0.0),
                (size.height - panel.height) / 2.0,
            ),
            Position::Left => Vector::new(
                inset.min((size.width - panel.width).max(0.0)),
                (size.height - panel.height) / 2.0,
            ),
            Position::Bottom => Vector::new(
                (size.width - panel.width) / 2.0,
                (size.height - panel.height - inset).max(0.0),
            ),
            Position::Top => Vector::new(
                (size.width - panel.width) / 2.0,
                inset.min((size.height - panel.height).max(0.0)),
            ),
        };
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut iced_core::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<WidgetState>();

        if self.open {
            state.was_open = true;
            state.closed_emitted = false;
        } else {
            state.opened_emitted = false;
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = *now;
            if self.animate {
                state.panel.go_mut(self.open, state.now);
                state.underlay.go_mut(self.open, state.now);
                if state.is_animating(state.now) {
                    shell.request_redraw();
                }
            }
        } else if self.animate && state.panel.value() != self.open {
            shell.request_redraw();
        }

        if self.did_open(state) && !state.opened_emitted {
            if let Some(message) = &self.on_opened {
                shell.publish(message.clone());
            }
            state.opened_emitted = true;
        }

        if self.did_close(state) && !state.closed_emitted {
            if let Some(message) = &self.on_closed {
                shell.publish(message.clone());
            }
            state.closed_emitted = true;
            state.was_open = false;
            state.opened_emitted = false;
        }

        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return;
        };
        let Some(backdrop_layout) = children.next() else {
            return;
        };
        let Some(panel_layout) = children.next() else {
            return;
        };
        drop(children);

        if self.is_showing(state) {
            let is_transitioning = self.is_transitioning(state);
            let panel_press = matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    | Event::Touch(touch::Event::FingerPressed { .. })
            ) && cursor.is_over(panel_layout.bounds());

            if !is_transitioning {
                if !panel_press {
                    self.backdrop_target.update(
                        &mut tree.children[1],
                        event,
                        backdrop_layout,
                        cursor,
                        renderer,
                        shell,
                        viewport,
                    );
                }

                self.panel.update(
                    &mut tree.children[2],
                    event,
                    panel_layout,
                    cursor,
                    renderer,
                    shell,
                    viewport,
                );

                if self.esc_close
                    && let Some(message) = &self.on_close_intent
                    && let Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) = event
                    && matches!(
                        key.as_ref(),
                        keyboard::Key::Named(keyboard::key::Named::Escape)
                    )
                    && !shell.is_event_captured()
                {
                    shell.publish(message.clone());
                    shell.capture_event();
                }
            }

            let in_bounds = match event {
                Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                    cursor.is_over(backdrop_layout.bounds())
                }
                Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                    backdrop_layout.bounds().contains(*position)
                }
                _ => false,
            };

            if in_bounds && !shell.is_event_captured() {
                shell.capture_event();
            }

            // Keep base animations (e.g. snackbars) ticking without exposing input.
            if let Event::Window(_) = event {
                self.base.update(
                    &mut tree.children[0],
                    event,
                    base_layout,
                    mouse::Cursor::Unavailable,
                    renderer,
                    shell,
                    viewport,
                );
            }

            return;
        }

        self.base.update(
            &mut tree.children[0],
            event,
            base_layout,
            cursor,
            renderer,
            shell,
            viewport,
        );
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<WidgetState>();
        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return;
        };
        let base_cursor = if self.is_showing(state) {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };

        self.base.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            base_layout,
            base_cursor,
            viewport,
        );

        let underlay_progress = self.underlay_progress(state);
        let panel_progress = self.panel_progress(state);
        if underlay_progress <= 0.0 && panel_progress <= 0.0 {
            return;
        }

        let Some(_backdrop_layout) = children.next() else {
            return;
        };
        let Some(panel_layout) = children.next() else {
            return;
        };
        let appearance = <Theme as Catalog>::style(theme, &self.class);

        renderer.start_layer(layout.bounds());
        if underlay_progress > 0.0 {
            renderer.fill_quad(
                Quad {
                    bounds: layout.bounds(),
                    ..Quad::default()
                },
                appearance.scrim.scale_alpha(underlay_progress),
            );
        }

        if panel_progress > 0.0 {
            let panel_bounds = panel_layout.bounds();
            let quad_bounds = if self.floating {
                panel_bounds
            } else {
                panel_quad_bounds(
                    panel_bounds,
                    layout.bounds(),
                    self.position,
                    appearance.border.width,
                )
            };
            let radius = if self.floating {
                appearance.border.radius
            } else {
                position_radius(appearance.border.radius, self.position)
            };
            let offset = self.slide_offset(panel_bounds, panel_progress);
            let panel_style = renderer::Style {
                text_color: appearance.text_color,
            };

            renderer.with_translation(offset, |renderer| {
                renderer.fill_quad(
                    Quad {
                        bounds: quad_bounds,
                        border: Border {
                            color: appearance.border.color,
                            width: appearance.border.width,
                            radius,
                        },
                        shadow: appearance.shadow,
                        ..Quad::default()
                    },
                    appearance.background,
                );

                self.panel.draw(
                    &tree.children[2],
                    renderer,
                    theme,
                    &panel_style,
                    panel_layout,
                    cursor,
                    viewport,
                );
            });
        }
        renderer.end_layer();
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<WidgetState>();
        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return mouse::Interaction::None;
        };
        let Some(backdrop_layout) = children.next() else {
            return mouse::Interaction::None;
        };
        let Some(panel_layout) = children.next() else {
            return mouse::Interaction::None;
        };

        if self.is_showing(state) {
            if self.is_transitioning(state) {
                return mouse::Interaction::None;
            }

            let panel_interaction = self.panel.mouse_interaction(
                &tree.children[2],
                panel_layout,
                cursor,
                viewport,
                renderer,
            );

            if panel_interaction != mouse::Interaction::None {
                panel_interaction
            } else {
                self.backdrop_target.mouse_interaction(
                    &tree.children[1],
                    backdrop_layout,
                    cursor,
                    viewport,
                    renderer,
                )
            }
        } else {
            self.base
                .mouse_interaction(&tree.children[0], base_layout, cursor, viewport, renderer)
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
        let is_showing = self.is_showing(tree.state.downcast_ref::<WidgetState>());
        let mut children = layout.iter_mut(&mut tree.children);
        let base = children.next();
        let _backdrop = children.next();
        let panel = children.next();

        if is_showing {
            // Don't forward operations to the base while the drawer is showing (focus trapping)
            if let Some((panel_layout, panel_tree)) = panel {
                self.panel
                    .operate(panel_tree, panel_layout, viewport, renderer, operation);
            }
        } else if let Some((base_layout, base_tree)) = base {
            self.base
                .operate(base_tree, base_layout, viewport, renderer, operation);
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
        let show_panel_overlay = {
            let state = tree.state.downcast_ref::<WidgetState>();
            self.is_showing(state) && !self.is_transitioning(state)
        };

        let mut children = layout.iter_mut(&mut tree.children);
        let (Some((base_layout, base_tree)), Some(_), Some((panel_layout, panel_tree))) =
            (children.next(), children.next(), children.next())
        else {
            return Vec::new();
        };

        let mut overlays = self.base.overlay(
            base_tree,
            base_layout,
            renderer,
            viewport,
            translation,
            window,
        );

        if show_panel_overlay {
            overlays.extend(self.panel.overlay(
                panel_tree,
                panel_layout,
                renderer,
                viewport,
                translation,
                window,
            ));
        }

        overlays
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::{Point, Shell, shell, window};

    #[test]
    fn open_no_animation() {
        let mut state = State::default().animated(false);
        state.open();
        assert_eq!(state.status, Status::Open);
        assert!(state.is_open());
        assert!(state.is_visible());
    }

    #[test]
    fn open_animated() {
        let mut state = State::default().animated(true);
        state.open();
        assert_eq!(state.status, Status::Opening);
        assert!(state.is_open());
        assert!(state.is_visible());
    }

    #[test]
    fn update_close_no_animation() {
        let mut state = State {
            status: Status::Open,
            is_animated: false,
        };
        let action = state.update(Message::Close);
        assert_eq!(state.status, Status::Closed);
        assert_eq!(action, Some(Action::Closed));
        assert!(!state.is_open());
        assert!(!state.is_visible());
    }

    #[test]
    fn update_close_animated() {
        let mut state = State {
            status: Status::Open,
            is_animated: true,
        };
        let action = state.update(Message::Close);
        assert_eq!(state.status, Status::Closing);
        assert_eq!(action, None);
        assert!(!state.is_open());
        assert!(state.is_visible());

        let action = state.update(Message::Closed);
        assert_eq!(state.status, Status::Closed);
        assert_eq!(action, Some(Action::Closed));
        assert!(!state.is_visible());
    }

    #[test]
    fn position_radius_masks_anchored_edge() {
        let r = Radius::from(16.0);

        let bottom = position_radius(r, Position::Bottom);
        assert_eq!(bottom.top_left, 16.0);
        assert_eq!(bottom.top_right, 16.0);
        assert_eq!(bottom.bottom_left, 0.0);
        assert_eq!(bottom.bottom_right, 0.0);

        let top = position_radius(r, Position::Top);
        assert_eq!(top.top_left, 0.0);
        assert_eq!(top.top_right, 0.0);
        assert_eq!(top.bottom_left, 16.0);
        assert_eq!(top.bottom_right, 16.0);

        let right = position_radius(r, Position::Right);
        assert_eq!(right.top_left, 16.0);
        assert_eq!(right.top_right, 0.0);
        assert_eq!(right.bottom_left, 16.0);
        assert_eq!(right.bottom_right, 0.0);

        let left = position_radius(r, Position::Left);
        assert_eq!(left.top_left, 0.0);
        assert_eq!(left.top_right, 16.0);
        assert_eq!(left.bottom_left, 0.0);
        assert_eq!(left.bottom_right, 16.0);
    }

    #[test]
    fn sheet_variant_has_radius() {
        let theme = Theme::new(crate::Definition::default_for(crate::Polarity::Dark))
            .expect("valid dark theme");
        let standard = appearance(&theme, Variant::Standard);
        assert_eq!(standard.border.radius, Radius::from(0.0));

        let sheet = appearance(&theme, Variant::Sheet);
        assert_eq!(
            sheet.border.radius,
            Radius::from(theme.appearance().radius.xl)
        );

        let floating = appearance(&theme, Variant::Floating);
        assert_eq!(
            floating.border.radius,
            Radius::from(theme.appearance().radius.lg)
        );
    }

    fn layout_drawer<'a, M: Clone + 'a>(
        widget: &mut Drawer<'a, M, ()>,
        viewport: Size,
    ) -> (Tree, Rectangle) {
        let mut tree = Tree::new(widget);
        widget.diff(&mut tree);
        let limits = Limits::new(viewport, viewport);
        widget.layout(&mut tree, &(), &limits);
        (tree, Rectangle::with_size(viewport))
    }

    #[test]
    fn layout_anchors_each_edge() {
        let viewport = Size::new(1000.0, 800.0);
        let mut state = State::default().animated(false);
        state.open();

        // Right drawer: anchored to right edge, full height
        let mut right_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(320.0)),
        )
        .position(Position::Right);
        let (tree, _) = layout_drawer(&mut right_drawer, viewport);
        assert_eq!(tree.children[2].size, Size::new(320.0, 800.0));
        assert_eq!(tree.children[2].translation, Vector::new(680.0, 0.0));

        // Left drawer: anchored to left edge, full height
        let mut left_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(280.0)),
        )
        .position(Position::Left);
        let (tree, _) = layout_drawer(&mut left_drawer, viewport);
        assert_eq!(tree.children[2].size, Size::new(280.0, 800.0));
        assert_eq!(tree.children[2].translation, Vector::new(0.0, 0.0));

        // Bottom sheet with bounded width: centered horizontally, anchored to bottom edge
        let mut bottom_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(
                Config::new(space())
                    .width(Length::Fill.max(600))
                    .height(240.0),
            ),
        )
        .position(Position::Bottom)
        .class(Variant::Sheet);
        let (tree, _) = layout_drawer(&mut bottom_drawer, viewport);
        assert_eq!(tree.children[2].size, Size::new(600.0, 240.0));
        assert_eq!(tree.children[2].translation, Vector::new(200.0, 560.0));

        // Bottom sheet with bounded Fit height fits content instead of expanding to the cap
        let mut fit_bottom_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(
                Config::new(space().height(80))
                    .show_close_button(false)
                    .width(Length::Fill.max(600))
                    .height(Length::Fit.max(400)),
            ),
        )
        .position(Position::Bottom)
        .class(Variant::Sheet);
        let (tree, _) = layout_drawer(&mut fit_bottom_drawer, viewport);
        assert_eq!(
            tree.children[2].size,
            Size::new(600.0, 80.0 + 2.0 * spacing::LG)
        );

        // Top drawer: full width, anchored to top edge
        let mut top_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).height(200.0)),
        )
        .position(Position::Top);
        let (tree, _) = layout_drawer(&mut top_drawer, viewport);
        assert_eq!(tree.children[2].size, Size::new(1000.0, 200.0));
        assert_eq!(tree.children[2].translation, Vector::new(0.0, 0.0));
    }

    #[test]
    fn backdrop_click_and_escape_emit_close() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum Msg {
            Drawer(Message),
        }

        let viewport = Size::new(1000.0, 800.0);
        let mut state = State::default().animated(false);
        state.open();

        let mut widget = drawer::<Msg, ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(320.0)),
        )
        .position(Position::Right)
        .on_update(Msg::Drawer);

        let (mut tree, bounds) = layout_drawer(&mut widget, viewport);
        let layout = Layout::new(tree.size);
        let mut bus = shell::Bus::default();

        // Click on the backdrop (x = 100, outside the 680..1000 right drawer)
        let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
        widget.update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            layout,
            mouse::Cursor::Available(Point::new(100.0, 400.0)),
            &(),
            &mut shell,
            &bounds,
        );
        let messages: Vec<Msg> = bus.drain().map(|(msg, _)| msg).collect();
        assert!(messages.contains(&Msg::Drawer(Message::Close)));

        // Escape key also emits Close
        let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
        widget.update(
            &mut tree,
            &Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                modified_key: keyboard::Key::Named(keyboard::key::Named::Escape),
                physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: None,
                repeat: false,
            }),
            layout,
            mouse::Cursor::Unavailable,
            &(),
            &mut shell,
            &bounds,
        );
        let messages: Vec<Msg> = bus.drain().map(|(msg, _)| msg).collect();
        assert!(messages.contains(&Msg::Drawer(Message::Close)));
    }

    #[test]
    fn panel_quad_bounds_hides_flush_edge_borders() {
        let container = Rectangle::with_size(Size::new(1000.0, 800.0));
        let bw = 1.0;

        // Full-height right drawer: only left edge faces underlay
        let right = panel_quad_bounds(
            Rectangle::new(Point::new(680.0, 0.0), Size::new(320.0, 800.0)),
            container,
            Position::Right,
            bw,
        );
        assert_eq!(
            right,
            Rectangle::new(Point::new(680.0, -1.0), Size::new(321.0, 802.0))
        );

        // Full-height left drawer: only right edge faces underlay
        let left = panel_quad_bounds(
            Rectangle::new(Point::new(0.0, 0.0), Size::new(280.0, 800.0)),
            container,
            Position::Left,
            bw,
        );
        assert_eq!(
            left,
            Rectangle::new(Point::new(-1.0, -1.0), Size::new(281.0, 802.0))
        );

        // Narrower-than-window bottom sheet: left, top, right face underlay; only bottom is hidden
        let centered_sheet = panel_quad_bounds(
            Rectangle::new(Point::new(220.0, 560.0), Size::new(560.0, 240.0)),
            container,
            Position::Bottom,
            bw,
        );
        assert_eq!(
            centered_sheet,
            Rectangle::new(Point::new(220.0, 560.0), Size::new(560.0, 241.0))
        );

        // Full-width bottom sheet: only top edge faces underlay; left, right, bottom are hidden
        let full_width_sheet = panel_quad_bounds(
            Rectangle::new(Point::new(0.0, 560.0), Size::new(1000.0, 240.0)),
            container,
            Position::Bottom,
            bw,
        );
        assert_eq!(
            full_width_sheet,
            Rectangle::new(Point::new(-1.0, 560.0), Size::new(1002.0, 241.0))
        );

        // Shorter-than-window right drawer: top, left, bottom face underlay; only right is hidden
        let short_right = panel_quad_bounds(
            Rectangle::new(Point::new(680.0, 100.0), Size::new(320.0, 600.0)),
            container,
            Position::Right,
            bw,
        );
        assert_eq!(
            short_right,
            Rectangle::new(Point::new(680.0, 100.0), Size::new(321.0, 600.0))
        );
    }

    #[test]
    fn layout_insets_floating_drawer_from_each_edge() {
        let viewport = Size::new(1000.0, 800.0);
        let inset = FLOATING_INSET;
        let mut state = State::default().animated(false);
        state.open();

        // Floating right drawer: inset from right, top, and bottom
        let mut right_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(320.0)),
        )
        .position(Position::Right)
        .class(Variant::Floating);
        let (tree, _) = layout_drawer(&mut right_drawer, viewport);
        assert_eq!(
            tree.children[2].size,
            Size::new(320.0, viewport.height - 2.0 * inset)
        );
        assert_eq!(
            tree.children[2].translation,
            Vector::new(viewport.width - 320.0 - inset, inset)
        );

        // Floating left drawer: inset from left, top, and bottom
        let mut left_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(280.0)),
        )
        .position(Position::Left)
        .class(Variant::Floating);
        let (tree, _) = layout_drawer(&mut left_drawer, viewport);
        assert_eq!(
            tree.children[2].size,
            Size::new(280.0, viewport.height - 2.0 * inset)
        );
        assert_eq!(tree.children[2].translation, Vector::new(inset, inset));

        // Floating bottom drawer: inset from bottom, left, and right
        let mut bottom_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).height(240.0)),
        )
        .position(Position::Bottom)
        .class(Variant::Floating);
        let (tree, _) = layout_drawer(&mut bottom_drawer, viewport);
        assert_eq!(
            tree.children[2].size,
            Size::new(viewport.width - 2.0 * inset, 240.0)
        );
        assert_eq!(
            tree.children[2].translation,
            Vector::new(inset, viewport.height - 240.0 - inset)
        );

        // Floating top drawer: inset from top, left, and right
        let mut top_drawer = drawer::<(), ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).height(200.0)),
        )
        .position(Position::Top)
        .class(Variant::Floating);
        let (tree, _) = layout_drawer(&mut top_drawer, viewport);
        assert_eq!(
            tree.children[2].size,
            Size::new(viewport.width - 2.0 * inset, 200.0)
        );
        assert_eq!(tree.children[2].translation, Vector::new(inset, inset));
    }

    #[test]
    fn floating_edge_gap_click_emits_close() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        enum Msg {
            Drawer(Message),
        }

        let viewport = Size::new(1000.0, 800.0);
        let mut state = State::default().animated(false);
        state.open();

        let mut widget = drawer::<Msg, ()>(
            space().width(Length::Fill).height(Length::Fill),
            &state,
            Some(Config::new(space()).width(320.0)),
        )
        .position(Position::Right)
        .class(Variant::Floating)
        .on_update(Msg::Drawer);

        let (mut tree, bounds) = layout_drawer(&mut widget, viewport);
        let layout = Layout::new(tree.size);
        let mut bus = shell::Bus::default();

        // Click inside the right-edge inset gap (x = 996, past the floating panel's right edge at 988)
        let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
        widget.update(
            &mut tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            layout,
            mouse::Cursor::Available(Point::new(viewport.width - 4.0, 400.0)),
            &(),
            &mut shell,
            &bounds,
        );
        let messages: Vec<Msg> = bus.drain().map(|(msg, _)| msg).collect();
        assert!(messages.contains(&Msg::Drawer(Message::Close)));
    }
}
