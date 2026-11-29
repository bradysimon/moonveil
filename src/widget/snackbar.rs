//! A lightweight overlay for transient in-app notices.
//!
//! Snackbars are owned by external app state and rendered relative to the
//! wrapped content bounds in one of the four corners.

use std::rc::Rc;

use crate::{
    Element, Theme, icon, spacing,
    token::{Intent, Surface},
    widget::{Compose, Composed, button, column, container, row, scrollable, svg, text},
};
use iced_core::Widget as _;
use iced_core::{
    Alignment, Animation, Background, Border, Color, Event,
    Length::{Fill, Fit, Shrink},
    Rectangle, Size, Vector, animation,
    layout::{Layout, Limits},
    mouse, overlay,
    renderer::{self, Quad},
    time::{Duration, Instant},
    touch,
    widget::{Operation, Tree, tree},
    window,
};
use iced_widget::{keyed_column, space};

const EDGE_PADDING: f32 = 20.0;
const STACK_SPACING: f32 = 12.0;
const DEFAULT_MAX_WIDTH: f32 = 380.0;
const MIN_WIDTH: f32 = 220.0;
const SLIDE_DISTANCE: f32 = 18.0;
const HEADER_SPACING: f32 = 12.0;
const ICON_SIZE: f32 = 32.0;
const INDICATOR_WIDTH: f32 = 4.0;
const ANIMATION_DURATION: Duration = Duration::from_millis(280);
const MAX_STACK_HEIGHT: f32 = 420.0;

/// A stable identifier for a snackbar entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id(u64);

/// Messages emitted by the snackbar widget itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Requests dismissal of the snackbar with the given ID.
    Dismiss(Id),
    /// Requests activation of the snackbar action and dismissal of the snackbar.
    Action(Id),
}

/// The visual variant of a snackbar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// An accent indicator for prominent application feedback.
    #[default]
    Primary,
    /// A neutral indicator for low-emphasis feedback.
    Secondary,
    /// An indicator carrying explicit semantic intent.
    Semantic(Intent),
}

/// The corner in which snackbars should appear.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl Position {
    pub const ALL: [Position; 4] = [
        Position::TopLeft,
        Position::TopRight,
        Position::BottomLeft,
        Position::BottomRight,
    ];

    fn is_top(self) -> bool {
        matches!(self, Position::TopLeft | Position::TopRight)
    }

    fn is_left(self) -> bool {
        matches!(self, Position::TopLeft | Position::BottomLeft)
    }
}

impl std::fmt::Display for Position {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Position::TopLeft => "Top Left",
            Position::TopRight => "Top Right",
            Position::BottomLeft => "Bottom Left",
            Position::BottomRight => "Bottom Right",
        })
    }
}

/// An optional action shown in a snackbar.
#[derive(Debug, Clone)]
pub struct Action<Message> {
    label: String,
    message: Message,
}

impl<Message> Action<Message> {
    pub fn new(label: impl Into<String>, message: Message) -> Self {
        Self {
            label: label.into(),
            message,
        }
    }
}

/// A single snackbar entry stored in [`State`].
#[derive(Debug, Clone)]
pub struct Entry<Message> {
    id: Id,
    title: String,
    description: Option<String>,
    variant: Variant,
    action: Option<Action<Message>>,
    created_at: Instant,
}

impl<Message> Entry<Message> {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: Id(0),
            title: title.into(),
            description: None,
            variant: Variant::Semantic(Intent::Success),
            action: None,
            created_at: Instant::now(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn action(mut self, label: impl Into<String>, message: Message) -> Self {
        self.action = Some(Action::new(label, message));
        self
    }
}

/// External snackbar state owned by the app.
#[derive(Debug, Clone)]
pub struct State<Message> {
    entries: Vec<Entry<Message>>,
    position: Position,
    next_id: u64,
    animating_id: Option<Id>,
}

impl<Message> Default for State<Message> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            position: Position::default(),
            next_id: 1,
            animating_id: None,
        }
    }
}

impl<AppMessage> State<AppMessage> {
    #[must_use]
    pub fn with_position(mut self, position: Position) -> Self {
        self.position = position;
        self
    }

    pub fn set_position(&mut self, position: Position) {
        self.position = position;
    }

    pub fn position(&self) -> Position {
        self.position
    }

    pub fn update(&mut self, message: Message) -> Option<AppMessage> {
        match message {
            Message::Dismiss(id) => {
                _ = self.remove(id);
                None
            }
            Message::Action(id) => {
                let index = self.entries.iter().position(|entry| entry.id == id)?;
                let entry = self.entries.remove(index);
                entry.action.map(|action| action.message)
            }
        }
    }

    pub fn push(&mut self, mut entry: Entry<AppMessage>) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        entry.id = id;
        entry.created_at = Instant::now();
        self.entries.push(entry);
        self.animating_id = Some(id);
        id
    }

    pub fn remove(&mut self, id: Id) -> Option<Entry<AppMessage>> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        let removed = self.entries.remove(index);

        if self.animating_id == Some(id) {
            self.animating_id = None;
        }

        Some(removed)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.animating_id = None;
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[Entry<AppMessage>] {
        &self.entries
    }
}

/// The resolved visual style of a snackbar card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// The resolved card container style.
    pub card: iced_widget::container::Style,
    /// The snackbar title color.
    pub title: Color,
    /// The snackbar description color.
    pub description: Color,
    /// The leading indicator color.
    pub indicator: Color,
}

/// A custom snackbar style function using Moonveil's concrete theme.
pub type StyleFn<'a> = Box<dyn Fn(&Theme) -> Style + 'a>;

/// A built-in variant or downstream custom style function.
pub enum Class<'a> {
    /// A built-in, allocation-free Moonveil variant.
    Variant(Variant),
    /// A downstream custom style function.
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

/// The theme catalog used to style snackbar cards.
pub trait Catalog {
    /// The snackbar style class type.
    type Class<'a>;

    /// Returns the default snackbar class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a snackbar class into a style.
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

#[derive(Clone)]
enum SharedClass<'a> {
    Variant(Variant),
    Custom(Rc<dyn Fn(&Theme) -> Style + 'a>),
}

impl<'a> From<Class<'a>> for SharedClass<'a> {
    fn from(class: Class<'a>) -> Self {
        match class {
            Class::Variant(variant) => Self::Variant(variant),
            Class::Custom(style) => Self::Custom(style.into()),
        }
    }
}

impl SharedClass<'_> {
    fn style(&self, theme: &Theme) -> Style {
        match self {
            Self::Variant(variant) => appearance(theme, *variant),
            Self::Custom(style) => style(theme),
        }
    }
}

/// Returns the resolved style for a built-in snackbar variant.
pub fn appearance(theme: &Theme, variant: Variant) -> Style {
    let indicator = match variant {
        Variant::Primary => theme.colors().accent.indicator,
        Variant::Secondary => theme.colors().content.secondary,
        Variant::Semantic(intent) => match intent {
            Intent::Accent => theme.colors().accent.indicator,
            Intent::Success => theme.colors().success.indicator,
            Intent::Warning => theme.colors().warning.indicator,
            Intent::Danger => theme.colors().danger.indicator,
        },
    };

    Style {
        card: iced_widget::container::Style {
            text_color: Some(theme.colors().content.primary.into()),
            background: Some(Background::Color(theme.surface(Surface::Overlay).into())),
            border: Border {
                color: theme.colors().borders.standard.into(),
                width: theme.appearance().border.hairline,
                radius: theme.appearance().radius.md.into(),
            },
            shadow: theme.appearance().shadow.popover.into(),
            ..iced_widget::container::Style::default()
        },
        title: theme.colors().content.primary.into(),
        description: theme.colors().content.muted.into(),
        indicator: indicator.into(),
    }
}

/// Creates a new [`Snackbar`] overlay wrapping the given content.
pub fn snackbar<'a, Message, Renderer>(
    state: &'a State<Message>,
    base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
) -> Snackbar<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    Snackbar::new(state, base)
}

/// A composable snackbar overlay that renders notices over a base element.
pub struct Snackbar<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    inner: Composed<Settings<'a, Message, Renderer>>,
}

struct Settings<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    state: &'a State<Message>,
    on_update: Option<Box<dyn Fn(self::Message) -> Message + 'a>>,
    max_width: f32,
    class: Option<SharedClass<'a>>,
}

impl<'a, Message, Renderer> Snackbar<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    pub fn new(
        state: &'a State<Message>,
        base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            inner: Settings {
                base: iced_core::Widget::_boxed(base),
                state,
                on_update: None,
                max_width: DEFAULT_MAX_WIDTH,
                class: None,
            }
            .into(),
        }
    }

    #[must_use]
    pub fn on_update(mut self, mapper: impl Fn(self::Message) -> Message + 'a) -> Self {
        self.inner
            .configure(|settings| settings.on_update = Some(Box::new(mapper)));
        self
    }

    #[must_use]
    pub fn max_width(mut self, width: f32) -> Self {
        self.inner
            .configure(|settings| settings.max_width = width.max(MIN_WIDTH));
        self
    }

    /// Overrides every entry's built-in visual variant.
    #[must_use]
    pub fn class(mut self, variant: Variant) -> Self {
        self.inner
            .configure(|settings| settings.class = Some(SharedClass::Variant(variant)));
        self
    }

    /// Overrides every entry with a custom resolved style.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self {
        self.inner
            .configure(|settings| settings.class = Some(SharedClass::Custom(Rc::new(style))));
        self
    }
}

impl<'a, Message, Renderer> iced_core::widget::Meta for Snackbar<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    super::delegate::meta!(inner);
}

impl<'a, Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for Snackbar<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    super::delegate::widget!(inner);
}

impl<'a, Message, Renderer> Compose for Settings<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    type View = ResolvedSnackbar<'a, Message, Renderer>;

    fn view(self) -> Self::View {
        let stack = build_stack(
            self.state,
            self.on_update.as_deref(),
            self.max_width,
            self.class.as_ref(),
        );

        ResolvedSnackbar {
            base: self.base,
            stack,
            position: self.state.position(),
            has_entries: !self.state.is_empty(),
        }
    }
}

struct ResolvedSnackbar<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    stack: Element<'a, Message, Renderer>,
    position: Position,
    has_entries: bool,
}

fn build_stack<'a, Message, Renderer>(
    state: &'a State<Message>,
    on_update: Option<&dyn Fn(self::Message) -> Message>,
    max_width: f32,
    class: Option<&SharedClass<'a>>,
) -> Element<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    if state.is_empty() {
        return space()._boxed();
    }

    let position = state.position();
    let entries = if position.is_top() {
        state.entries().iter().collect::<Vec<_>>()
    } else {
        state.entries().iter().rev().collect::<Vec<_>>()
    };

    let cards = entries.into_iter().map(|entry| {
        let dismiss_message = on_update.map(|map| map(self::Message::Dismiss(entry.id)));
        let action_message = entry
            .action
            .as_ref()
            .and_then(|_| on_update.map(|map| map(self::Message::Action(entry.id))));
        let class = class
            .cloned()
            .unwrap_or(SharedClass::Variant(entry.variant));

        (
            entry.id,
            snackbar_card(
                entry,
                dismiss_message,
                action_message,
                state.animating_id,
                position,
                max_width,
                class,
            ),
        )
    });

    let slide_padding = if position.is_top() {
        iced_core::padding::top(SLIDE_DISTANCE)
    } else {
        iced_core::padding::bottom(SLIDE_DISTANCE)
    };
    let content = container(keyed_column(cards).spacing(STACK_SPACING)).padding(slide_padding);

    container(scrollable(content).spacing(spacing::XS).width(max_width))
        .height(Fit.max(MAX_STACK_HEIGHT + SLIDE_DISTANCE))
        ._boxed()
}

fn snackbar_card<'a, Message, Renderer>(
    entry: &'a Entry<Message>,
    dismiss_message: Option<Message>,
    action_message: Option<Message>,
    animating_id: Option<Id>,
    position: Position,
    max_width: f32,
    class: SharedClass<'a>,
) -> impl iced_core::Widget<Message, Theme, Renderer> + 'a
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    let action_button: Option<Element<'a, Message, Renderer>> =
        entry.action.as_ref().map(|action| {
            button(text(&action.label).size(13))
                .padding([6, 10])
                .class(button::Variant::Secondary)
                .on_press_maybe(action_message.clone())
                ._boxed()
        });

    let dismiss_button: Option<Element<'a, Message, Renderer>> = dismiss_message.map(|message| {
        button(
            svg(icon::close())
                .width(14)
                .height(14)
                .class(svg::Variant::Primary),
        )
        .padding(6)
        .class(button::Variant::Ghost)
        .on_press(message)
        ._boxed()
    });

    let title_class = class.clone();
    // Fill defers the title to the second layout pass so the dismiss button keeps its size.
    let title: Element<'a, Message, Renderer> = text(&entry.title)
        .size(16)
        .width(Fill)
        .style(move |theme| iced_widget::text::Style {
            color: Some(title_class.style(theme).title),
            ..Default::default()
        })
        ._boxed();

    let description_class = class.clone();
    let description: Option<Element<'a, Message, Renderer>> =
        entry.description.as_ref().map(|description| {
            text(description)
                .size(14)
                .style(move |theme| iced_widget::text::Style {
                    color: Some(description_class.style(theme).description),
                    ..Default::default()
                })
                ._boxed()
        });

    let header = row([
        icon_badge(entry.variant, class.clone())._boxed(),
        title,
        dismiss_button.unwrap_or_else(|| space()._boxed()),
    ])
    .spacing(HEADER_SPACING)
    .align_y(Alignment::Center);

    let description: Option<Element<'a, Message, Renderer>> = description.map(|description| {
        container(description)
            .padding(iced_core::padding::left(ICON_SIZE - INDICATOR_WIDTH))
            ._boxed()
    });

    let footer: Option<Element<'a, Message, Renderer>> = action_button.map(|action_button| {
        container(action_button)
            .width(Fill)
            .align_x(iced_core::alignment::Horizontal::Right)
            .padding(iced_core::padding::left(ICON_SIZE + HEADER_SPACING))
            ._boxed()
    });

    let mut content = column([header._boxed()]).spacing(4);
    if let Some(description) = description {
        content = content.push(description);
    }
    if let Some(footer) = footer {
        content = content.push(footer);
    }

    let card_class = class.clone();
    let card = container(content)
        .padding([12, 14])
        .width(max_width)
        .style(move |theme| {
            let mut style = card_class.style(theme).card;
            style.background = None;
            style.border = Border::default();
            style.shadow = Default::default();
            style
        });

    animated_card(
        accented_card(card, class),
        animating_id == Some(entry.id),
        position,
        entry.created_at,
    )
}

fn icon_badge<'a, Message, Renderer>(
    variant: Variant,
    class: SharedClass<'a>,
) -> impl iced_core::Widget<Message, Theme, Renderer> + 'a
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + iced_core::svg::Renderer + iced_core::text::Renderer + 'a,
{
    let handle = match variant {
        Variant::Primary | Variant::Secondary => icon::info(),
        Variant::Semantic(Intent::Accent) => icon::info(),
        Variant::Semantic(Intent::Success) => icon::check(),
        Variant::Semantic(Intent::Warning) => icon::triangle_alert(),
        Variant::Semantic(Intent::Danger) => icon::circle_alert(),
    };

    container(
        svg(handle)
            .width(16)
            .height(16)
            .style(move |theme, _status| iced_widget::svg::Style {
                color: Some(class.style(theme).indicator),
            }),
    )
    .width(ICON_SIZE)
    .height(ICON_SIZE)
    .center_x(Shrink)
    .center_y(Shrink)
}

fn animated_card<'a, Message, Renderer>(
    content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    animate: bool,
    position: Position,
    created_at: Instant,
) -> AnimatedCard<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    AnimatedCard {
        content: iced_core::Widget::_boxed(content),
        animate,
        position,
        created_at,
    }
}

struct AnimatedCard<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    content: Element<'a, Message, Renderer>,
    animate: bool,
    position: Position,
    created_at: Instant,
}

struct AnimatedCardState {
    visibility: Animation<bool>,
    created_at: Option<Instant>,
    now: Instant,
}

impl AnimatedCardState {
    fn new() -> Self {
        Self {
            visibility: Animation::new(false)
                .duration(ANIMATION_DURATION)
                .easing(animation::Easing::EaseOut),
            created_at: None,
            now: Instant::now(),
        }
    }
}

impl<Message, Renderer> iced_core::widget::Meta for AnimatedCard<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
}

impl<Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for AnimatedCard<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<AnimatedCardState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(AnimatedCardState::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<iced_core::Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) {
        self.content.layout(&mut tree.children[0], renderer, limits);
        tree.size = tree.children[0].size;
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
        let state = tree.state.downcast_mut::<AnimatedCardState>();
        let pending_entrance = self.animate && state.created_at != Some(self.created_at);

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.now = *now;
            if pending_entrance {
                state.created_at = Some(self.created_at);
                state.visibility = Animation::new(false)
                    .duration(ANIMATION_DURATION)
                    .easing(animation::Easing::EaseOut);
                state.visibility.go_mut(true, state.now);
            }

            if self.animate && state.visibility.is_animating(state.now) {
                shell.request_redraw();
            }
        } else if pending_entrance {
            shell.request_redraw();
        }

        self.content.update(
            &mut tree.children[0],
            event,
            layout,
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
        let state = tree.state.downcast_ref::<AnimatedCardState>();
        let progress = if self.animate {
            state.visibility.interpolate(0.0, 1.0, state.now)
        } else {
            1.0
        };

        let translation = Vector::new(0.0, slide_offset(self.position, progress));
        renderer.with_translation(translation, |renderer| {
            self.content.draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                &(*viewport - translation),
            );
        });
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .operate(&mut tree.children[0], layout, viewport, renderer, operation);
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
        self.content.overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
            window,
        )
    }
}

fn accented_card<'a, Message, Renderer>(
    content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    class: SharedClass<'a>,
) -> AccentedCard<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    AccentedCard {
        content: iced_core::Widget::_boxed(content),
        class,
    }
}

struct AccentedCard<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    content: Element<'a, Message, Renderer>,
    class: SharedClass<'a>,
}

impl<Message, Renderer> iced_core::widget::Meta for AccentedCard<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
}

impl<Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for AccentedCard<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<iced_core::Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) {
        self.content.layout(&mut tree.children[0], renderer, limits);
        tree.size = tree.children[0].size;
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
        self.content.update(
            &mut tree.children[0],
            event,
            layout,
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
        let snackbar_style = self.class.style(theme);
        let bounds = layout.bounds();
        let quad = Quad {
            bounds,
            border: snackbar_style.card.border,
            shadow: snackbar_style.card.shadow,
            snap: snackbar_style.card.snap,
        };
        let draw_content = |renderer: &mut Renderer| {
            self.content.draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        };

        match snackbar_style.card.background {
            Some(background @ Background::Color(_)) if bounds.width > INDICATOR_WIDTH => {
                if quad.shadow.color.a > 0.0 {
                    renderer.fill_quad(
                        Quad {
                            border: quad.border.width(0),
                            ..quad
                        },
                        Color::TRANSPARENT,
                    );
                }

                let Some(paint_bounds) = bounds.expand(1.0).intersection(viewport) else {
                    return;
                };
                let paint_end = paint_bounds.x + paint_bounds.width;
                let indicator_end = (bounds.x + INDICATOR_WIDTH).clamp(paint_bounds.x, paint_end);
                let indicator_clip = Rectangle {
                    width: indicator_end - paint_bounds.x,
                    ..paint_bounds
                };
                let body_clip = Rectangle {
                    x: indicator_end,
                    width: paint_end - indicator_end,
                    ..paint_bounds
                };
                let quad = Quad {
                    shadow: Default::default(),
                    ..quad
                };

                if indicator_clip.width > 0.0 {
                    renderer.with_layer(indicator_clip, |renderer| {
                        renderer.fill_quad(quad, snackbar_style.indicator);
                    });
                }
                if body_clip.width > 0.0 {
                    renderer.with_layer(body_clip, |renderer| {
                        renderer.fill_quad(quad, background);
                    });
                }
                renderer.with_layer(paint_bounds, draw_content);
            }
            Some(Background::Color(_)) => {
                renderer.fill_quad(quad, snackbar_style.indicator);
                draw_content(renderer);
            }
            background => {
                renderer.fill_quad(
                    quad,
                    background.unwrap_or(Background::Color(Color::TRANSPARENT)),
                );
                draw_content(renderer);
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
        self.content
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .operate(&mut tree.children[0], layout, viewport, renderer, operation);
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
        self.content.overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
            window,
        )
    }
}

fn slide_offset(position: Position, progress: f32) -> f32 {
    let distance = (1.0 - progress.clamp(0.0, 1.0)) * SLIDE_DISTANCE;
    if position.is_top() {
        -distance
    } else {
        distance
    }
}

impl<Message, Renderer> ResolvedSnackbar<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn base_cursor(&self, cursor: mouse::Cursor, stack_bounds: Rectangle) -> mouse::Cursor {
        if self.has_entries && cursor.is_over(stack_bounds) {
            cursor.levitate()
        } else {
            cursor
        }
    }

    fn stack_position(&self, content_size: Size, stack_size: Size) -> Vector {
        let x = if self.position.is_left() {
            EDGE_PADDING
        } else {
            (content_size.width - stack_size.width - EDGE_PADDING).max(EDGE_PADDING)
        };
        let slide_margin = EDGE_PADDING - SLIDE_DISTANCE;
        let y = if self.position.is_top() {
            slide_margin
        } else {
            (content_size.height - stack_size.height - slide_margin).max(slide_margin)
        };

        Vector::new(x, y)
    }
}

impl<Message, Renderer> iced_core::widget::Meta for ResolvedSnackbar<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
}

impl<Message, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for ResolvedSnackbar<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.base, &mut self.stack]);
    }

    fn size(&self) -> Size<iced_core::Length> {
        self.base.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) {
        self.base.layout(&mut tree.children[0], renderer, limits);
        let size = tree.children[0].size;
        let overlay_limits = Limits::new(Size::ZERO, size);
        self.stack
            .layout(&mut tree.children[1], renderer, &overlay_limits);

        tree.size = size;
        tree.children[0].translation = Vector::ZERO;
        tree.children[1].translation = self.stack_position(size, tree.children[1].size);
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
        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return;
        };
        let Some(stack_layout) = children.next() else {
            return;
        };
        drop(children);

        if self.has_entries {
            self.stack.update(
                &mut tree.children[1],
                event,
                stack_layout,
                cursor,
                renderer,
                shell,
                viewport,
            );

            let in_stack_bounds = match event {
                Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                    cursor.is_over(stack_layout.bounds())
                }
                Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                    stack_layout.bounds().contains(*position)
                }
                _ => false,
            };

            if in_stack_bounds && !shell.is_event_captured() {
                shell.capture_event();
            }
        }

        let base_cursor = self.base_cursor(cursor, stack_layout.bounds());

        if !shell.is_event_captured() {
            self.base.update(
                &mut tree.children[0],
                event,
                base_layout,
                base_cursor,
                renderer,
                shell,
                viewport,
            );
        }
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
        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return;
        };
        let stack_layout = children.next();
        let base_cursor = stack_layout
            .map(|stack_layout| self.base_cursor(cursor, stack_layout.bounds()))
            .unwrap_or(cursor);

        self.base.draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            base_layout,
            base_cursor,
            viewport,
        );

        if !self.has_entries {
            return;
        }

        let Some(stack_layout) = stack_layout else {
            return;
        };

        renderer.start_layer(layout.bounds());
        self.stack.draw(
            &tree.children[1],
            renderer,
            theme,
            style,
            stack_layout,
            cursor,
            viewport,
        );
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
        let mut children = layout.iter(&tree.children).map(|(layout, _)| layout);
        let Some(base_layout) = children.next() else {
            return mouse::Interaction::None;
        };
        let Some(stack_layout) = children.next() else {
            return mouse::Interaction::None;
        };

        let base_cursor = self.base_cursor(cursor, stack_layout.bounds());

        if self.has_entries {
            let interaction = self.stack.mouse_interaction(
                &tree.children[1],
                stack_layout,
                cursor,
                viewport,
                renderer,
            );
            if interaction != mouse::Interaction::None {
                return interaction;
            }

            if cursor.is_over(stack_layout.bounds()) {
                return mouse::Interaction::Idle;
            }
        }

        self.base.mouse_interaction(
            &tree.children[0],
            base_layout,
            base_cursor,
            viewport,
            renderer,
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let mut children = layout.iter_mut(&mut tree.children);

        if let Some((base_layout, base_tree)) = children.next() {
            self.base
                .operate(base_tree, base_layout, viewport, renderer, operation);
        }

        if let Some((stack_layout, stack_tree)) = children.next() {
            self.stack
                .operate(stack_tree, stack_layout, viewport, renderer, operation);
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
        let mut children = layout.iter_mut(&mut tree.children);
        let (Some((base_layout, base_tree)), Some((stack_layout, stack_tree))) =
            (children.next(), children.next())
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

        if self.has_entries {
            overlays.extend(self.stack.overlay(
                stack_tree,
                stack_layout,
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

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TestMessage {
        Retry,
    }

    #[test]
    fn push_assigns_unique_ids() {
        let mut state = State::<()>::default();

        let first = state.push(Entry::new("First"));
        let second = state.push(Entry::new("Second"));

        assert_ne!(first, second);
        assert_eq!(state.entries.len(), 2);
        assert_eq!(state.entries[0].id, first);
        assert_eq!(state.entries[1].id, second);
    }

    #[test]
    fn remove_deletes_only_matching_entry() {
        let mut state = State::<()>::default();

        let first = state.push(Entry::new("First"));
        let second = state.push(Entry::new("Second"));
        let removed = state.remove(first);

        assert!(removed.is_some());
        assert_eq!(state.entries.len(), 1);
        assert_eq!(state.entries[0].id, second);
    }

    #[test]
    fn slide_offset_comes_from_edge() {
        assert!(slide_offset(Position::TopRight, 0.5) < 0.0);
        assert!(slide_offset(Position::BottomLeft, 0.5) > 0.0);
        assert_eq!(slide_offset(Position::BottomRight, 1.0), 0.0);
    }

    #[test]
    fn update_action_dismisses_and_returns_message() {
        let mut state = State::<TestMessage>::default();
        let id = state.push(Entry::new("Retry").action("Retry", TestMessage::Retry));

        let message = state.update(Message::Action(id));

        assert_eq!(message, Some(TestMessage::Retry));
        assert!(state.is_empty());
    }

    #[test]
    fn removing_newest_does_not_retarget_animation_to_older_entry() {
        let mut state = State::<()>::default().with_position(Position::TopRight);

        let first = state.push(Entry::new("First"));
        let second = state.push(Entry::new("Second"));

        assert_eq!(state.animating_id, Some(second));

        state.remove(second);

        assert_eq!(state.animating_id, None);
        assert_eq!(state.entries[0].id, first);
    }
}
