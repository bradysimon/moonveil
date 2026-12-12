//! Popovers show floating content anchored to a base element.
//!
//! [`popover`] draws a button-styled trigger that toggles its panel when pressed.
//! [`anchored`] creates a controlled popover with a custom trigger.
//! A press outside the panel or `Esc` closes either kind.
//!
//! A [`popover`] manages its own open state by default. Setting [`Popover::is_open`]
//! makes it controlled; listen to [`Popover::on_open`] and [`Popover::on_close`]
//! to manage the state yourself.

use crate::{
    Element, Theme, spacing,
    widget::{button, container},
};
use iced_core::{
    Background, Border, Color, Event, Layout, Length, Padding, Pixels, Point, Rectangle, Shell,
    Size, Vector, Widget,
    keyboard::{self, key},
    layout::{self, Limits},
    mouse, overlay, renderer, touch,
    widget::{Operation, Tree, tree},
    window,
};

/// The appearance of a popover panel.
pub use iced_widget::container::Style;

/// The default gap between a popover and its base.
pub const DEFAULT_GAP: Pixels = Pixels(spacing::XS);

/// The default padding around popover content.
pub const DEFAULT_PADDING: Padding = Padding::new(spacing::MD);

/// The default maximum width of a popover panel.
pub const DEFAULT_MAX_WIDTH: Pixels = Pixels(320.0);

/// The minimum distance kept between a popover and the window edges.
const EDGE_PADDING: f32 = 6.0;

/// Creates a popover with a button-styled trigger around `label` that toggles `content`.
pub fn popover<'a, Message, Renderer>(
    label: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
) -> Popover<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    Popover::new(label, content)
}

/// Creates a popover that shows `content` next to `base` while `is_open` is `true`.
///
/// The base keeps its own behavior. Use [`Anchored::on_close`] to learn when the panel is
/// dismissed with an outside press or `Esc`.
pub fn anchored<'a, Message, Renderer>(
    base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    is_open: bool,
) -> Anchored<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    Anchored::new(base, content, is_open)
}

/// Where a popover is placed relative to its base.
///
/// The first word is the side of the base the popover appears on. `Start` and `End`
/// align the popover with the leading (left or top) or trailing (right or bottom) edge
/// of the base; otherwise the popover is centered on it.
///
/// A popover flips to the opposite side when its preferred side lacks room, and it is
/// always kept inside the window.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// Above the base, centered.
    Top,
    /// Above the base, aligned to its left edge.
    TopStart,
    /// Above the base, aligned to its right edge.
    TopEnd,
    /// Below the base, centered.
    Bottom,
    /// Below the base, aligned to its left edge.
    #[default]
    BottomStart,
    /// Below the base, aligned to its right edge.
    BottomEnd,
    /// Left of the base, centered.
    Left,
    /// Left of the base, aligned to its top edge.
    LeftStart,
    /// Left of the base, aligned to its bottom edge.
    LeftEnd,
    /// Right of the base, centered.
    Right,
    /// Right of the base, aligned to its top edge.
    RightStart,
    /// Right of the base, aligned to its bottom edge.
    RightEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    Start,
    Center,
    End,
}

impl Position {
    fn side(self) -> Side {
        match self {
            Self::Top | Self::TopStart | Self::TopEnd => Side::Top,
            Self::Bottom | Self::BottomStart | Self::BottomEnd => Side::Bottom,
            Self::Left | Self::LeftStart | Self::LeftEnd => Side::Left,
            Self::Right | Self::RightStart | Self::RightEnd => Side::Right,
        }
    }

    fn align(self) -> Align {
        match self {
            Self::Top | Self::Bottom | Self::Left | Self::Right => Align::Center,
            Self::TopStart | Self::BottomStart | Self::LeftStart | Self::RightStart => Align::Start,
            Self::TopEnd | Self::BottomEnd | Self::LeftEnd | Self::RightEnd => Align::End,
        }
    }
}

/// How a popover's base behaves.
enum Trigger<'a> {
    /// The base is drawn inside a button-styled trigger that toggles the popover.
    Button(<Theme as button::Catalog>::Class<'a>),
    /// The base is an application-owned anchor that never opens the popover itself.
    Anchor,
}

/// A floating panel of arbitrary content anchored to a base element.
pub struct Popover<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    content: Element<'a, Message, Renderer>,
    trigger: Trigger<'a>,
    trigger_padding: Padding,
    status: Option<button::Status>,
    position: Position,
    gap: f32,
    padding: Padding,
    width: Length,
    max_width: f32,
    disabled: bool,
    modal: bool,
    is_open: Option<bool>,
    on_open: Option<Message>,
    on_close: Option<Message>,
    class: <Theme as Catalog>::Class<'a>,
}

impl<'a, Message, Renderer> Popover<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    /// Creates a popover with a button-styled trigger around `label` that toggles `content`.
    pub fn new(
        label: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
        content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            base: iced_core::Widget::_boxed(label),
            content: iced_core::Widget::_boxed(content),
            trigger: Trigger::Button(button::Variant::Secondary.into()),
            trigger_padding: iced_widget::button::DEFAULT_PADDING,
            status: None,
            position: Position::default(),
            gap: DEFAULT_GAP.0,
            padding: DEFAULT_PADDING,
            width: Length::Shrink,
            max_width: DEFAULT_MAX_WIDTH.0,
            disabled: false,
            modal: false,
            is_open: None,
            on_open: None,
            on_close: None,
            class: <Theme as Catalog>::default(),
        }
    }

    /// Sets the button style of the trigger.
    #[must_use]
    pub fn trigger_class(mut self, variant: button::Variant) -> Self {
        if let Trigger::Button(class) = &mut self.trigger {
            *class = variant.into();
        }
        self
    }

    /// Sets a custom trigger style function.
    #[must_use]
    pub fn trigger_style(
        mut self,
        style: impl Fn(&Theme, button::Status) -> button::Style + 'a,
    ) -> Self {
        if let Trigger::Button(class) = &mut self.trigger {
            *class = button::Class::Custom(Box::new(style));
        }
        self
    }

    /// Sets the padding around the trigger label.
    #[must_use]
    pub fn trigger_padding(mut self, padding: impl Into<Padding>) -> Self {
        if let Trigger::Button(_) = self.trigger {
            self.trigger_padding = padding.into();
        }
        self
    }

    /// Sets where the popover is placed relative to its base.
    #[must_use]
    pub fn position(mut self, position: Position) -> Self {
        self.position = position;
        self
    }

    /// Sets the distance between the base and the popover.
    #[must_use]
    pub fn gap(mut self, gap: impl Into<Pixels>) -> Self {
        self.gap = gap.into().0.max(0.0);
        self
    }

    /// Sets the padding around the popover content.
    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets the width of the popover panel.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the maximum width of the popover panel.
    #[must_use]
    pub fn max_width(mut self, max_width: impl Into<Pixels>) -> Self {
        self.max_width = max_width.into().0.max(0.0);
        self
    }

    /// Sets whether the popover is disabled. A disabled popover stays closed.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether the popover blocks pointer and scroll interaction outside its panel
    /// while open.
    ///
    /// Defaults to `false`: pressing outside closes the popover and passes the press
    /// through to the element underneath, while scrolling outside continues to scroll the
    /// page and closes the popover if its anchor leaves the viewport.
    ///
    /// When `true`, outside presses only dismiss the popover without reaching elements
    /// underneath, and outside hover and scroll events are blocked. This does not trap
    /// keyboard focus; use [`crate::widget::dialog`] for focus-trapping modal flows.
    #[must_use]
    pub fn modal(mut self, modal: bool) -> Self {
        self.modal = modal;
        self
    }

    /// Controls the open state from the application.
    ///
    /// The popover no longer opens or closes itself; handle [`Popover::on_open`] and
    /// [`Popover::on_close`] to update it.
    #[must_use]
    pub fn is_open(mut self, is_open: bool) -> Self {
        self.is_open = Some(is_open);
        self
    }

    /// Sets the message published when the popover opens.
    #[must_use]
    pub fn on_open(mut self, message: Message) -> Self {
        self.on_open = Some(message);
        self
    }

    /// Sets the message published when the popover closes.
    #[must_use]
    pub fn on_close(mut self, message: Message) -> Self {
        self.on_close = Some(message);
        self
    }

    /// Sets a built-in Moonveil popover variant.
    #[must_use]
    pub fn class(mut self, variant: Variant) -> Self {
        self.class = Class::Variant(variant);
        self
    }

    /// Sets a custom popover style function.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    fn trigger_status(
        &self,
        is_open: bool,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> button::Status {
        if self.disabled {
            button::Status::Disabled
        } else if is_open {
            button::Status::Pressed
        } else if cursor.is_over(bounds) {
            button::Status::Hovered
        } else {
            button::Status::Active
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct State {
    is_open: bool,
    dismissed_out_of_view: bool,
    needs_relayout: bool,
    panel: Size,
}

impl<Message, Renderer> iced_core::widget::Meta for Popover<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Popover<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.state.downcast_mut::<State>().needs_relayout = true;
        tree.diff_children(&mut [&mut self.base, &mut self.content]);
    }

    fn size(&self) -> Size<Length> {
        self.base.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) {
        let state = tree.state.downcast_mut::<State>();
        if let Some(is_open) = self.is_open {
            state.is_open = is_open;
        }
        if self.disabled {
            state.is_open = false;
        }
        if !state.is_open {
            state.dismissed_out_of_view = false;
        }
        state.needs_relayout = true;

        let size = self.base.size();
        layout::padded(
            tree,
            limits,
            size.width,
            size.height,
            self.trigger_padding,
            |tree, limits| {
                self.base.layout(tree, renderer, limits);
                tree.size
            },
        );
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
        let Tree {
            state, children, ..
        } = tree;
        let (base_layout, base_tree) = layout.iter_mut(children).next().unwrap();
        self.base.update(
            base_tree,
            event,
            base_layout,
            cursor,
            renderer,
            shell,
            viewport,
        );

        let state = state.downcast_mut::<State>();
        if state.is_open {
            if layout.bounds().intersection(viewport).is_none() {
                if !state.dismissed_out_of_view {
                    state.dismissed_out_of_view = true;
                    if self.is_open.is_none() {
                        state.is_open = false;
                    }
                    if let Some(message) = &self.on_close {
                        shell.publish(message.clone());
                    }
                    shell.invalidate_overlay();
                    shell.request_redraw();
                }
            } else {
                state.dismissed_out_of_view = false;
            }
        }

        if let Trigger::Anchor = self.trigger {
            return;
        }

        let status = self.trigger_status(state.is_open, cursor, layout.bounds());
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.status = Some(status);
        } else if self.status.is_some_and(|current| current != status) {
            shell.request_redraw();
        }

        if self.disabled || state.is_open || shell.is_event_captured() {
            return;
        }

        let pressed = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                cursor.is_over(layout.bounds())
            }
            Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                layout.bounds().contains(*position)
            }
            _ => false,
        };

        if pressed {
            if self.is_open.is_none() {
                state.is_open = true;
                state.dismissed_out_of_view = false;
                state.needs_relayout = true;
            }
            if let Some(message) = &self.on_open {
                shell.publish(message.clone());
            }
            shell.capture_event();
            shell.invalidate_overlay();
            shell.request_redraw();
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
        let base_style = match &self.trigger {
            Trigger::Button(class) => {
                let is_open = tree.state.downcast_ref::<State>().is_open;
                let status = self.trigger_status(is_open, cursor, layout.bounds());
                let appearance = <Theme as button::Catalog>::style(theme, class, status);

                if appearance.background.is_some()
                    || appearance.border.width > 0.0
                    || appearance.shadow.color.a > 0.0
                {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: layout.bounds(),
                            border: appearance.border,
                            shadow: appearance.shadow,
                            snap: appearance.snap,
                        },
                        appearance
                            .background
                            .unwrap_or(Background::Color(Color::TRANSPARENT)),
                    );
                }

                renderer::Style {
                    text_color: appearance.text_color,
                }
            }
            Trigger::Anchor => *style,
        };

        let (base_layout, base_tree) = layout.iter(&tree.children).next().unwrap();
        self.base.draw(
            base_tree,
            renderer,
            theme,
            &base_style,
            base_layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if let Trigger::Button(_) = self.trigger
            && !self.disabled
            && cursor.is_over(layout.bounds())
        {
            return mouse::Interaction::Pointer;
        }

        let (base_layout, base_tree) = layout.iter(&tree.children).next().unwrap();
        self.base
            .mouse_interaction(base_tree, base_layout, cursor, viewport, renderer)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let (base_layout, base_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        self.base
            .operate(base_tree, base_layout, viewport, renderer, operation);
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
        let Tree {
            state, children, ..
        } = tree;
        let [base_tree, content_tree] = children.as_mut_slice() else {
            return Vec::new();
        };
        let base_layout =
            Layout::new(base_tree.size).move_to(layout.bounds().position() + base_tree.translation);

        let mut overlays = self.base.overlay(
            base_tree,
            base_layout,
            renderer,
            viewport,
            translation,
            window,
        );

        let state = state.downcast_mut::<State>();
        if !state.is_open || layout.bounds().intersection(viewport).is_none() {
            return overlays;
        }

        if state.needs_relayout {
            let available = Size::new(
                (window.width - EDGE_PADDING * 2.0).clamp(0.0, self.max_width),
                (window.height - EDGE_PADDING * 2.0).max(0.0),
            );
            let limits = Limits::new(Size::ZERO, available).width(self.width);

            self.content
                .layout(content_tree, renderer, &limits.shrink(self.padding));
            content_tree.translation = Vector::new(self.padding.left, self.padding.top);
            state.panel = limits.resolve(
                self.width,
                Length::Shrink,
                content_tree.size.expand(self.padding),
            );
            state.needs_relayout = false;
        }

        let base_bounds = layout.bounds() + translation;
        let panel = place(
            base_bounds,
            state.panel,
            Rectangle::with_size(window),
            self.position,
            self.gap,
        );
        let content_layout =
            Layout::new(content_tree.size).move_to(panel.position() + content_tree.translation);
        let base = match self.trigger {
            Trigger::Button(_) => Base::Button(base_bounds),
            Trigger::Anchor => Base::Anchor(base_bounds),
        };

        overlays.push(overlay::Element::new(Box::new(PopoverOverlay {
            state,
            content: &mut self.content,
            tree: content_tree,
            panel,
            content_layout,
            base,
            modal: self.modal,
            is_controlled: self.is_open.is_some(),
            on_close: self.on_close.as_ref(),
            class: &self.class,
            window,
        })));
        overlays
    }
}

/// A controlled popover with a custom trigger. Create with [`anchored`].
pub struct Anchored<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    inner: Popover<'a, Message, Renderer>,
}

impl<'a, Message, Renderer> Anchored<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    /// Creates a popover that shows `content` next to `base` while `is_open` is `true`.
    pub fn new(
        base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
        content: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
        is_open: bool,
    ) -> Self {
        Self {
            inner: Popover {
                trigger: Trigger::Anchor,
                trigger_padding: Padding::ZERO,
                is_open: Some(is_open),
                ..Popover::new(base, content)
            },
        }
    }

    /// Sets where the popover is placed relative to its base.
    #[must_use]
    pub fn position(self, position: Position) -> Self {
        Self {
            inner: self.inner.position(position),
        }
    }

    /// Sets the distance between the base and the popover.
    #[must_use]
    pub fn gap(self, gap: impl Into<Pixels>) -> Self {
        Self {
            inner: self.inner.gap(gap),
        }
    }

    /// Sets whether the popover blocks pointer and scroll interaction outside its panel
    /// while open. Defaults to `false`.
    #[must_use]
    pub fn modal(self, modal: bool) -> Self {
        Self {
            inner: self.inner.modal(modal),
        }
    }

    /// Sets the padding around the popover content.
    #[must_use]
    pub fn padding(self, padding: impl Into<Padding>) -> Self {
        Self {
            inner: self.inner.padding(padding),
        }
    }

    /// Sets the width of the popover panel.
    #[must_use]
    pub fn width(self, width: impl Into<Length>) -> Self {
        Self {
            inner: self.inner.width(width),
        }
    }

    /// Sets the maximum width of the popover panel.
    #[must_use]
    pub fn max_width(self, max_width: impl Into<Pixels>) -> Self {
        Self {
            inner: self.inner.max_width(max_width),
        }
    }

    /// Sets the message published when an outside press or `Esc` dismisses the popover.
    #[must_use]
    pub fn on_close(self, message: Message) -> Self {
        Self {
            inner: self.inner.on_close(message),
        }
    }

    /// Sets a built-in Moonveil popover variant.
    #[must_use]
    pub fn class(self, variant: Variant) -> Self {
        Self {
            inner: self.inner.class(variant),
        }
    }

    /// Sets a custom popover style function.
    #[must_use]
    pub fn style(self, style: impl Fn(&Theme) -> Style + 'a) -> Self {
        Self {
            inner: self.inner.style(style),
        }
    }
}

impl<'a, Message, Renderer> iced_core::widget::Meta for Anchored<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    super::delegate::meta!(inner);
}

impl<'a, Message, Renderer> Widget<Message, Theme, Renderer> for Anchored<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: iced_core::Renderer + 'a,
{
    super::delegate::widget!(inner);
}

#[derive(Debug, Clone, Copy)]
enum Base {
    /// Bounds of a built-in trigger button, whose primary press toggles the popover closed.
    Button(Rectangle),
    /// Bounds of an application-owned anchor, whose presses pass through.
    Anchor(Rectangle),
}

struct PopoverOverlay<'a, 'b, Message, Renderer> {
    state: &'b mut State,
    content: &'b mut Element<'a, Message, Renderer>,
    tree: &'b mut Tree,
    panel: Rectangle,
    content_layout: Layout,
    base: Base,
    modal: bool,
    is_controlled: bool,
    on_close: Option<&'b Message>,
    class: &'b <Theme as Catalog>::Class<'a>,
    window: Size,
}

impl<Message: Clone, Renderer> PopoverOverlay<'_, '_, Message, Renderer> {
    fn close(&mut self, shell: &mut Shell<'_, Message>, capture: bool) {
        if !self.is_controlled {
            self.state.is_open = false;
        }
        if let Some(message) = self.on_close {
            shell.publish(message.clone());
        }
        if capture {
            shell.capture_event();
        }
        shell.invalidate_overlay();
        shell.request_redraw();
    }

    fn handle_press(&mut self, position: Point, is_primary: bool, shell: &mut Shell<'_, Message>) {
        if self.panel.contains(position) {
            shell.capture_event();
            return;
        }

        match self.base {
            Base::Anchor(bounds) if bounds.contains(position) => {}
            Base::Button(bounds) if bounds.contains(position) => {
                self.close(shell, self.modal || is_primary);
            }
            Base::Anchor(_) | Base::Button(_) => {
                self.close(shell, self.modal);
            }
        }
    }
}

impl<Message, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for PopoverOverlay<'_, '_, Message, Renderer>
where
    Message: Clone,
    Renderer: iced_core::Renderer,
{
    fn update(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
    ) {
        self.content.update(
            self.tree,
            event,
            self.content_layout,
            cursor,
            renderer,
            shell,
            &Rectangle::with_size(self.window),
        );

        if shell.is_event_captured() {
            return;
        }

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. })
            | Event::Mouse(mouse::Event::WheelScrolled { .. }) => {
                if self.modal || cursor.is_over(self.panel) {
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                if matches!(key.as_ref(), keyboard::Key::Named(key::Named::Escape)) =>
            {
                self.close(shell, true);
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                if let Some(position) = cursor.position() {
                    self.handle_press(position, *button == mouse::Button::Left, shell);
                }
            }
            Event::Touch(touch::Event::FingerPressed { position, .. }) => {
                self.handle_press(*position, true, shell);
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        if !cursor.is_over(self.panel) {
            return if self.modal {
                mouse::Interaction::Idle
            } else {
                mouse::Interaction::None
            };
        }

        self.content
            .mouse_interaction(
                self.tree,
                self.content_layout,
                cursor,
                &Rectangle::with_size(self.window),
                renderer,
            )
            .max(mouse::Interaction::Idle)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        cursor: mouse::Cursor,
    ) {
        let viewport = Rectangle::with_size(self.window);
        let style = <Theme as Catalog>::style(theme, self.class);

        renderer.with_layer(viewport, |renderer| {
            iced_widget::container::draw_background(renderer, &style, self.panel);
            self.content.draw(
                self.tree,
                renderer,
                theme,
                &renderer::Style {
                    text_color: style.text_color.unwrap_or(defaults.text_color),
                },
                self.content_layout,
                cursor,
                &viewport,
            );
        });
    }

    fn operate(&mut self, renderer: &Renderer, operation: &mut dyn Operation) {
        operation.container(None, self.panel, &self.panel);
        operation.traverse(&mut |operation| {
            self.content.operate(
                self.tree,
                self.content_layout,
                &Rectangle::with_size(self.window),
                renderer,
                operation,
            );
        });
    }

    fn overlay<'c>(
        &'c mut self,
        renderer: &Renderer,
    ) -> Vec<overlay::Element<'c, Message, Theme, Renderer>> {
        self.content.overlay(
            self.tree,
            self.content_layout,
            renderer,
            &Rectangle::with_size(self.window),
            Vector::ZERO,
            self.window,
        )
    }
}

/// Places a panel of `size` next to `anchor`, flipping sides and clamping to stay within `viewport`.
fn place(
    anchor: Rectangle,
    size: Size,
    viewport: Rectangle,
    position: Position,
    gap: f32,
) -> Rectangle {
    let bounds = viewport.shrink(EDGE_PADDING);
    let side = flip(position.side(), anchor, size, bounds, gap);
    let align = |start: f32, length: f32, extent: f32| match position.align() {
        Align::Start => start,
        Align::Center => start + (length - extent) / 2.0,
        Align::End => start + length - extent,
    };

    let (x, y) = match side {
        Side::Top => (
            align(anchor.x, anchor.width, size.width),
            anchor.y - gap - size.height,
        ),
        Side::Bottom => (
            align(anchor.x, anchor.width, size.width),
            anchor.y + anchor.height + gap,
        ),
        Side::Left => (
            anchor.x - gap - size.width,
            align(anchor.y, anchor.height, size.height),
        ),
        Side::Right => (
            anchor.x + anchor.width + gap,
            align(anchor.y, anchor.height, size.height),
        ),
    };

    Rectangle {
        x: x.min(bounds.x + bounds.width - size.width).max(bounds.x),
        y: y.min(bounds.y + bounds.height - size.height).max(bounds.y),
        width: size.width,
        height: size.height,
    }
}

/// Returns the opposite side when `side` cannot fit the panel and the opposite side has more room.
fn flip(side: Side, anchor: Rectangle, size: Size, bounds: Rectangle, gap: f32) -> Side {
    let above = anchor.y - gap - bounds.y;
    let below = bounds.y + bounds.height - (anchor.y + anchor.height + gap);
    let before = anchor.x - gap - bounds.x;
    let after = bounds.x + bounds.width - (anchor.x + anchor.width + gap);

    let (space, opposite_space, needed, opposite) = match side {
        Side::Top => (above, below, size.height, Side::Bottom),
        Side::Bottom => (below, above, size.height, Side::Top),
        Side::Left => (before, after, size.width, Side::Right),
        Side::Right => (after, before, size.width, Side::Left),
    };

    if space < needed && opposite_space > space {
        opposite
    } else {
        side
    }
}

/// The theme catalog of a popover.
pub trait Catalog {
    /// The popover style class type.
    type Class<'a>;

    /// Returns the default popover class.
    fn default<'a>() -> Self::Class<'a>;

    /// Resolves a popover class into a style.
    fn style(&self, class: &Self::Class<'_>) -> Style;
}

/// A custom popover style function using Moonveil's concrete theme.
pub type StyleFn<'a> = Box<dyn Fn(&Theme) -> Style + 'a>;

/// A built-in Moonveil popover style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A floating overlay surface with a standard edge and popover elevation.
    #[default]
    Standard,
    /// A floating overlay surface with a quieter edge.
    Subtle,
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

/// Returns the style for a built-in popover variant.
pub fn appearance(theme: &Theme, variant: Variant) -> Style {
    let standard = container::appearance(theme, container::Variant::Popover);

    match variant {
        Variant::Standard => standard,
        Variant::Subtle => Style {
            border: Border {
                color: theme.colors().borders.subtle.into(),
                ..standard.border
            },
            ..standard
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::{Point, shell};
    use iced_widget::space;

    const VIEWPORT: Rectangle = Rectangle {
        x: 0.0,
        y: 0.0,
        width: 800.0,
        height: 600.0,
    };
    const ANCHOR: Rectangle = Rectangle {
        x: 300.0,
        y: 280.0,
        width: 100.0,
        height: 40.0,
    };
    const SIZE: Size = Size::new(200.0, 120.0);

    fn origin(anchor: Rectangle, position: Position) -> (f32, f32) {
        let bounds = place(anchor, SIZE, VIEWPORT, position, 4.0);
        assert_eq!(bounds.size(), SIZE);
        (bounds.x, bounds.y)
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Msg {
        Opened,
        Closed,
    }

    fn make_popover(modal: bool) -> (Popover<'static, Msg, ()>, Tree) {
        let mut widget = popover(
            space().width(100.0).height(40.0),
            space().width(200.0).height(120.0),
        )
        .trigger_padding(Padding::ZERO)
        .padding(Padding::ZERO)
        .gap(4.0)
        .modal(modal)
        .on_open(Msg::Opened)
        .on_close(Msg::Closed);
        let mut tree = Tree::new(&widget);
        widget.diff(&mut tree);
        widget.layout(&mut tree, &(), &Limits::new(Size::ZERO, VIEWPORT.size()));
        (widget, tree)
    }

    fn open_popover(widget: &mut Popover<'static, Msg, ()>, tree: &mut Tree) {
        let mut bus = shell::Bus::default();
        let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
        let layout = Layout::new(tree.size).move_to(ANCHOR.position());
        widget.update(
            tree,
            &Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            layout,
            mouse::Cursor::Available(Point::new(ANCHOR.x + 10.0, ANCHOR.y + 10.0)),
            &(),
            &mut shell,
            &VIEWPORT,
        );
        assert!(tree.state.downcast_ref::<State>().is_open);
    }

    fn send_overlay_event(
        widget: &mut Popover<'static, Msg, ()>,
        tree: &mut Tree,
        event: Event,
        cursor: mouse::Cursor,
    ) -> (Vec<Msg>, bool) {
        let mut bus = shell::Bus::default();
        let layout = Layout::new(tree.size).move_to(ANCHOR.position());
        let captured = {
            let mut overlays =
                widget.overlay(tree, layout, &(), &VIEWPORT, Vector::ZERO, VIEWPORT.size());
            assert_eq!(overlays.len(), 1);
            let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
            overlays[0]
                .as_overlay_mut()
                .update(&event, cursor, &(), &mut shell);
            shell.is_event_captured()
        };
        (bus.drain().map(|(msg, _)| msg).collect(), captured)
    }

    #[test]
    fn places_on_each_side_with_alignment() {
        assert_eq!(origin(ANCHOR, Position::Top), (250.0, 156.0));
        assert_eq!(origin(ANCHOR, Position::TopStart), (300.0, 156.0));
        assert_eq!(origin(ANCHOR, Position::TopEnd), (200.0, 156.0));
        assert_eq!(origin(ANCHOR, Position::Bottom), (250.0, 324.0));
        assert_eq!(origin(ANCHOR, Position::BottomStart), (300.0, 324.0));
        assert_eq!(origin(ANCHOR, Position::BottomEnd), (200.0, 324.0));
        assert_eq!(origin(ANCHOR, Position::Left), (96.0, 240.0));
        assert_eq!(origin(ANCHOR, Position::LeftStart), (96.0, 280.0));
        assert_eq!(origin(ANCHOR, Position::LeftEnd), (96.0, 200.0));
        assert_eq!(origin(ANCHOR, Position::Right), (404.0, 240.0));
        assert_eq!(origin(ANCHOR, Position::RightStart), (404.0, 280.0));
        assert_eq!(origin(ANCHOR, Position::RightEnd), (404.0, 200.0));
    }

    #[test]
    fn flips_when_preferred_side_lacks_room() {
        let near_bottom = Rectangle { y: 540.0, ..ANCHOR };
        assert_eq!(origin(near_bottom, Position::BottomStart), (300.0, 416.0));

        let near_top = Rectangle { y: 20.0, ..ANCHOR };
        assert_eq!(origin(near_top, Position::Top), (250.0, 64.0));

        let near_left = Rectangle { x: 20.0, ..ANCHOR };
        assert_eq!(origin(near_left, Position::LeftStart), (124.0, 280.0));
    }

    #[test]
    fn keeps_preferred_side_when_opposite_is_tighter() {
        let tall = Size::new(200.0, 400.0);
        let bounds = place(ANCHOR, tall, VIEWPORT, Position::BottomStart, 4.0);
        assert_eq!(bounds.y, VIEWPORT.height - EDGE_PADDING - tall.height);
    }

    #[test]
    fn clamps_cross_axis_inside_viewport() {
        let near_right = Rectangle { x: 740.0, ..ANCHOR };
        assert_eq!(
            origin(near_right, Position::BottomStart),
            (800.0 - EDGE_PADDING - SIZE.width, 324.0)
        );

        let near_left = Rectangle { x: 0.0, ..ANCHOR };
        assert_eq!(
            origin(near_left, Position::BottomEnd),
            (EDGE_PADDING, 324.0)
        );
    }

    #[test]
    fn non_modal_passes_outside_press_and_scroll_through() {
        let (mut widget, mut tree) = make_popover(false);
        open_popover(&mut widget, &mut tree);

        // Outside scroll passes through.
        let outside = mouse::Cursor::Available(Point::new(10.0, 10.0));
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            }),
            outside,
        );
        assert!(msgs.is_empty());
        assert!(!captured);
        assert!(tree.state.downcast_ref::<State>().is_open);

        // Inside scroll is captured to prevent scroll bleed.
        let inside_panel = mouse::Cursor::Available(Point::new(ANCHOR.x + 20.0, ANCHOR.y + 60.0));
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            }),
            inside_panel,
        );
        assert!(msgs.is_empty());
        assert!(captured);

        // Outside hover passes through.
        let (_, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(10.0, 10.0),
            }),
            outside,
        );
        assert!(!captured);

        // Outside mouse_interaction is None.
        let layout = Layout::new(tree.size).move_to(ANCHOR.position());
        {
            let overlays = widget.overlay(
                &mut tree,
                layout,
                &(),
                &VIEWPORT,
                Vector::ZERO,
                VIEWPORT.size(),
            );
            assert_eq!(
                overlays[0].as_overlay().mouse_interaction(outside, &()),
                mouse::Interaction::None
            );
        }

        // Outside press closes without capturing so underlying widgets receive the press.
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            outside,
        );
        assert_eq!(msgs, vec![Msg::Closed]);
        assert!(!captured);
        assert!(!tree.state.downcast_ref::<State>().is_open);
    }

    #[test]
    fn non_modal_trigger_press_closes_and_captures() {
        let (mut widget, mut tree) = make_popover(false);
        open_popover(&mut widget, &mut tree);

        let on_trigger = mouse::Cursor::Available(Point::new(ANCHOR.x + 10.0, ANCHOR.y + 10.0));
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            on_trigger,
        );
        assert_eq!(msgs, vec![Msg::Closed]);
        assert!(captured);
        assert!(!tree.state.downcast_ref::<State>().is_open);
    }

    #[test]
    fn modal_blocks_outside_press_scroll_and_hover() {
        let (mut widget, mut tree) = make_popover(true);
        open_popover(&mut widget, &mut tree);

        let outside = mouse::Cursor::Available(Point::new(10.0, 10.0));

        // Outside scroll is captured.
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            }),
            outside,
        );
        assert!(msgs.is_empty());
        assert!(captured);
        assert!(tree.state.downcast_ref::<State>().is_open);

        // Outside hover is captured.
        let (_, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(10.0, 10.0),
            }),
            outside,
        );
        assert!(captured);

        // Outside mouse_interaction is Idle (blocks underlying cursors).
        let layout = Layout::new(tree.size).move_to(ANCHOR.position());
        {
            let overlays = widget.overlay(
                &mut tree,
                layout,
                &(),
                &VIEWPORT,
                Vector::ZERO,
                VIEWPORT.size(),
            );
            assert_eq!(
                overlays[0].as_overlay().mouse_interaction(outside, &()),
                mouse::Interaction::Idle
            );
        }

        // Outside press closes AND captures.
        let (msgs, captured) = send_overlay_event(
            &mut widget,
            &mut tree,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            outside,
        );
        assert_eq!(msgs, vec![Msg::Closed]);
        assert!(captured);
        assert!(!tree.state.downcast_ref::<State>().is_open);
    }

    #[test]
    fn closes_when_anchor_scrolls_out_of_viewport() {
        let (mut widget, mut tree) = make_popover(false);
        open_popover(&mut widget, &mut tree);

        let layout = Layout::new(tree.size).move_to(ANCHOR.position());
        let scrolled_viewport = Rectangle {
            x: 0.0,
            y: 400.0,
            width: 800.0,
            height: 600.0,
        };

        // Overlay is immediately suppressed when anchor is out of viewport.
        assert!(
            widget
                .overlay(
                    &mut tree,
                    layout,
                    &(),
                    &scrolled_viewport,
                    Vector::ZERO,
                    VIEWPORT.size(),
                )
                .is_empty()
        );

        // Update closes the popover and publishes on_close.
        let mut bus = shell::Bus::default();
        {
            let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
            widget.update(
                &mut tree,
                &Event::Mouse(mouse::Event::CursorMoved {
                    position: Point::new(10.0, 10.0),
                }),
                layout,
                mouse::Cursor::Available(Point::new(10.0, 10.0)),
                &(),
                &mut shell,
                &scrolled_viewport,
            );
        }
        let msgs: Vec<Msg> = bus.drain().map(|(msg, _)| msg).collect();
        assert_eq!(msgs, vec![Msg::Closed]);
        assert!(!tree.state.downcast_ref::<State>().is_open);
    }
}
