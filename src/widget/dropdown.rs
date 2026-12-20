//! A custom dropdown wrapper for selectable action menus.

mod defaults;
mod item;
pub mod menu;
#[cfg(test)]
mod tests;
mod trigger;

use std::borrow::{Borrow, Cow};

use super::typeahead::{self, Typeahead};
use crate::{
    Element, Radii, Theme, icon,
    token::{Interaction, Surface},
};
use defaults::*;
use iced_core::{
    Background, Border, Color, Event, Font, Layout, Length, Padding, Pixels, Point, Rectangle,
    Shadow, Shell, Size, Vector, Widget,
    keyboard::{self, key},
    layout::{self},
    mouse, overlay,
    renderer::{self, Quad},
    svg,
    text::{self, IntoFragment, Text},
    time::Instant,
    touch,
    widget::{Operation, Tree, tree},
    window,
};
pub use item::{Item, Leading};
use menu::Hit;
pub use menu::Width as MenuWidth;
pub use trigger::trigger;

/// The default padding applied around dropdown content.
pub const PADDING: Padding = Padding {
    top: 4.0,
    bottom: 4.0,
    left: 8.0,
    right: 8.0,
};

/// Creates a dropdown around a base element and lazily built menu items.
///
/// The `items` closure is only evaluated when the menu opens or while it is open.
pub fn dropdown<'a, Items, Message, Renderer>(
    base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
    items: impl FnOnce() -> Items + 'a,
) -> Dropdown<'a, Message, Renderer>
where
    Items: IntoIterator<Item = Item<'a, Message>>,
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    Dropdown::new(base, items)
}

/// Creates a single-select dropdown whose trigger displays the selected option.
///
/// Menu items are built lazily when the dropdown opens. Use [`select_maybe`]
/// when there can initially be no selection.
pub fn select<'a, T, Label, Message, Renderer>(
    selected: impl Borrow<T> + 'a,
    options: impl IntoIterator<Item = T> + 'a,
    label: impl Fn(&T) -> Label + 'a,
    on_select: impl Fn(T) -> Message + 'a,
) -> Dropdown<'a, Message, Renderer>
where
    T: PartialEq + 'a,
    Label: IntoFragment<'a>,
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    select_maybe(Some(selected), "", options, label, on_select)
}

/// Creates a single-select dropdown whose trigger displays the `selected` option,
/// or a muted `placeholder` when no option is selected.
///
/// Menu items are built lazily when the dropdown opens. Use [`select`] when an
/// option is always selected.
pub fn select_maybe<'a, T, Label, Message, Renderer>(
    selected: Option<impl Borrow<T> + 'a>,
    placeholder: impl IntoFragment<'a>,
    options: impl IntoIterator<Item = T> + 'a,
    label: impl Fn(&T) -> Label + 'a,
    on_select: impl Fn(T) -> Message + 'a,
) -> Dropdown<'a, Message, Renderer>
where
    T: PartialEq + 'a,
    Label: IntoFragment<'a>,
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    let (content, is_placeholder) = match selected.as_ref() {
        Some(selected) => (label(selected.borrow()).into_fragment(), false),
        None => (placeholder.into_fragment(), true),
    };
    let trigger = trigger::build(content, is_placeholder);

    dropdown(trigger, move || {
        options.into_iter().map(move |option| {
            let is_selected = selected
                .as_ref()
                .is_some_and(|selected| &option == selected.borrow());
            item(label(&option).into_fragment(), on_select(option)).selected(is_selected)
        })
    })
}

/// Creates an enabled action item.
pub fn item<'a, Message>(title: impl Into<Cow<'a, str>>, message: Message) -> Item<'a, Message> {
    Item::Action {
        title: title.into(),
        on_press: Some(message),
        leading: None,
        selected: false,
    }
}
/// Creates an action item with an optional message.
pub fn item_maybe<'a, Message>(
    title: impl Into<Cow<'a, str>>,
    message: Option<Message>,
) -> Item<'a, Message> {
    Item::Action {
        title: title.into(),
        on_press: message,
        leading: None,
        selected: false,
    }
}
/// Creates a non-action section heading.
pub fn section<'a, Message>(title: impl Into<Cow<'a, str>>) -> Item<'a, Message> {
    Item::Section {
        title: title.into(),
    }
}
/// Creates a separator item.
pub fn separator<Message>() -> Item<'static, Message> {
    Item::Separator
}

enum MenuItems<'a, Message> {
    Ready(Vec<Item<'a, Message>>),
    Lazy(Option<Box<dyn FnOnce() -> Vec<Item<'a, Message>> + 'a>>),
}

impl<'a, Message> MenuItems<'a, Message> {
    fn resolve(&mut self) -> &[Item<'a, Message>] {
        if let Self::Lazy(builder) = self {
            let items = builder.take().map_or_else(Vec::new, |build| build());
            *self = Self::Ready(items);
        }
        match self {
            Self::Ready(items) => items,
            Self::Lazy(_) => unreachable!(),
        }
    }
}

pub struct Dropdown<'a, Message, Renderer = iced_widget::Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    base: Element<'a, Message, Renderer>,
    items: MenuItems<'a, Message>,
    padding: Padding,
    width: Option<Length>,
    menu_width: MenuWidth,
    max_height: f32,
    offset: f32,
    disabled: bool,
    is_open: Option<bool>,
    on_open: Option<Message>,
    on_close: Option<Message>,
    class: <Theme as Catalog>::Class<'a>,
    menu_class: <Theme as menu::Catalog>::Class<'a>,
    status: Option<Status>,
}

impl<'a, Message, Renderer> Dropdown<'a, Message, Renderer>
where
    Message: Clone + 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    /// Creates a dropdown around a base element and lazily built menu items.
    ///
    /// The `items` closure is only evaluated when the menu opens or while it is open.
    pub fn new<Items>(
        base: impl iced_core::Widget<Message, crate::Theme, Renderer> + 'a,
        items: impl FnOnce() -> Items + 'a,
    ) -> Self
    where
        Items: IntoIterator<Item = Item<'a, Message>>,
    {
        Self {
            base: iced_core::Widget::_boxed(base),
            items: MenuItems::Lazy(Some(Box::new(move || items().into_iter().collect()))),
            padding: PADDING,
            width: None,
            menu_width: MenuWidth::default(),
            max_height: MAX_HEIGHT,
            offset: 4.0,
            disabled: false,
            is_open: None,
            on_open: None,
            on_close: None,
            class: <Theme as Catalog>::default(),
            menu_class: <Theme as menu::Catalog>::default(),
            status: None,
        }
    }

    /// Sets the trigger width.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Sets how the dropdown menu determines its width.
    #[must_use]
    pub fn menu_width(mut self, width: impl Into<MenuWidth>) -> Self {
        self.menu_width = width.into();
        self
    }

    #[must_use]
    /// Sets the dropdown menu maximum height.
    pub fn max_height(mut self, height: impl Into<Pixels>) -> Self {
        self.max_height = height.into().0.max(ITEM_HEIGHT * 2.0);
        self
    }

    /// Sets the distance between the trigger and menu.
    #[must_use]
    pub fn offset(mut self, offset: impl Into<Pixels>) -> Self {
        self.offset = offset.into().0.max(0.0);
        self
    }

    /// Sets the padding around the trigger content.
    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets whether the dropdown is disabled.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the externally controlled open state.
    #[must_use]
    pub fn is_open(mut self, is_open: bool) -> Self {
        self.is_open = Some(is_open);
        self
    }

    /// Sets the message published when the dropdown opens.
    #[must_use]
    pub fn on_open(mut self, message: Message) -> Self {
        self.on_open = Some(message);
        self
    }

    /// Sets the message published when the dropdown closes.
    #[must_use]
    pub fn on_close(mut self, message: Message) -> Self {
        self.on_close = Some(message);
        self
    }

    /// Sets a custom trigger style function.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the trigger style variant.
    #[must_use]
    pub fn class(mut self, variant: Variant) -> Self {
        self.class = Class::Variant(variant);
        self
    }

    /// Sets a custom menu style function.
    #[must_use]
    pub fn menu_style(mut self, style: impl Fn(&Theme) -> menu::Style + 'a) -> Self
    where
        <Theme as menu::Catalog>::Class<'a>: From<menu::StyleFn<'a>>,
    {
        self.menu_class = (Box::new(style) as menu::StyleFn<'a>).into();
        self
    }

    /// Sets the menu style variant.
    #[must_use]
    pub fn menu_class(mut self, variant: menu::Variant) -> Self {
        self.menu_class = menu::Class::Variant(variant);
        self
    }
}

#[derive(Debug, Clone)]
struct State {
    is_open: bool,
    active_index: Option<usize>,
    scroll_offset: f32,
    scroll_drag: Option<ScrollDrag>,
    /// Whether the overlay still needs to reveal the initial active item.
    needs_initial_scroll: bool,
    /// Whether the pointer has entered the menu since opening or last leaving.
    pointer_in_menu: bool,
    /// Cached cumulative item offsets and row flags for the open menu.
    metrics: menu::Metrics,
    metrics_dirty: bool,
    typeahead: Typeahead,
}
#[derive(Debug, Clone, Copy)]
struct ScrollDrag {
    cursor_offset: f32,
}
impl State {
    fn new() -> Self {
        Self {
            is_open: false,
            active_index: None,
            scroll_offset: 0.0,
            scroll_drag: None,
            needs_initial_scroll: false,
            pointer_in_menu: false,
            metrics: menu::Metrics::default(),
            metrics_dirty: true,
            typeahead: Typeahead::default(),
        }
    }

    fn open<Message, Font>(&mut self, items: &[Item<'_, Message, Font>]) {
        self.is_open = true;
        self.active_index = item::selected_index(items).filter(|&index| items[index].is_enabled());
        self.scroll_offset = 0.0;
        self.scroll_drag = None;
        self.needs_initial_scroll = true;
        self.pointer_in_menu = false;
        self.metrics_dirty = true;
        self.typeahead.clear();
    }

    fn close(&mut self) {
        self.is_open = false;
        self.active_index = None;
        self.scroll_offset = 0.0;
        self.scroll_drag = None;
        self.needs_initial_scroll = false;
        self.pointer_in_menu = false;
        self.metrics.clear();
        self.metrics_dirty = true;
        self.typeahead.clear();
    }

    fn invalidate_metrics(&mut self) {
        self.metrics_dirty = true;
    }

    fn sync_metrics<Message, Renderer: text::Renderer>(
        &mut self,
        items: &[Item<'_, Message>],
        menu_width: MenuWidth,
        renderer: &Renderer,
    ) {
        let rebuilt = self.metrics_dirty || self.metrics.len() != items.len();
        if rebuilt {
            self.metrics.rebuild(items);
            self.metrics_dirty = false;
        }
        if menu_width.measures_content()
            && (rebuilt || self.metrics.needs_width_measurement(renderer))
        {
            self.metrics.sync_measured_width(items, renderer);
        }
        if self.active_index.is_some_and(|index| index >= items.len()) {
            self.active_index = None;
        }
    }

    fn move_next<Message, Font>(&mut self, items: &[Item<'_, Message, Font>]) {
        self.typeahead.clear();
        self.active_index = self
            .active_index
            .and_then(|index| item::next_navigable_index(items, index, 1))
            .or_else(|| item::first_navigable_index(items));
    }

    fn move_previous<Message, Font>(&mut self, items: &[Item<'_, Message, Font>]) {
        self.typeahead.clear();
        self.active_index = self
            .active_index
            .and_then(|index| item::next_navigable_index(items, index, -1))
            .or_else(|| item::last_navigable_index(items));
    }

    fn typeahead<Message, Font>(
        &mut self,
        items: &[Item<'_, Message, Font>],
        input: &str,
        now: Instant,
    ) -> bool {
        let Some(index) =
            self.typeahead
                .push(items, self.active_index, input, now, Item::enabled_title)
        else {
            return false;
        };
        self.active_index = Some(index);
        true
    }
}

impl<Message, Renderer> iced_core::widget::Meta for Dropdown<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: text::Renderer + svg::Renderer,
{
}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Dropdown<'_, Message, Renderer>
where
    Message: Clone,
    Renderer: text::Renderer + svg::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.base));
        let state = tree.state.downcast_mut::<State>();
        state.invalidate_metrics();
    }

    fn size(&self) -> Size<Length> {
        let content = self.base.size();
        let padding = Size::from(self.padding);
        let padded = |length, inset| match length {
            Length::Fixed(pixels) => Length::Fixed(pixels + inset),
            length => length,
        };

        Size::new(
            self.width
                .unwrap_or_else(|| padded(content.width, padding.width)),
            padded(content.height, padding.height),
        )
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        if let Some(open) = self.is_open {
            let state = tree.state.downcast_mut::<State>();
            if open && !state.is_open {
                let items = self.items.resolve();
                state.open(items);
            } else if !open && state.is_open {
                state.close();
            }
        }
        let size = self.size();
        layout::padded(
            tree,
            limits,
            size.width,
            size.height,
            self.padding,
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
        let state = tree.state.downcast_mut::<State>();
        let current_status = if self.disabled {
            Status::Disabled
        } else if state.is_open {
            Status::Opened
        } else if cursor.is_over(layout.bounds()) {
            Status::Hovered
        } else {
            Status::Active
        };

        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.status = Some(current_status);
        } else if self.status.is_some_and(|status| status != current_status) {
            shell.request_redraw();
        }

        if state.is_open {
            return;
        }

        if !self.disabled
            && matches!(
                event,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                    | Event::Touch(touch::Event::FingerPressed { .. })
            )
            && cursor.is_over(layout.bounds())
        {
            let items = self.items.resolve();
            state.open(items);
            if let Some(message) = &self.on_open {
                shell.publish(message.clone());
            }
            shell.capture_event();
            shell.invalidate_overlay();
            shell.request_redraw();
            return;
        }

        let (child_layout, child_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        self.base.update(
            child_tree,
            event,
            child_layout,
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
        _style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let status = if self.disabled {
            Status::Disabled
        } else if state.is_open {
            Status::Opened
        } else if cursor.is_over(layout.bounds()) {
            Status::Hovered
        } else {
            Status::Active
        };

        let appearance = <Theme as Catalog>::style(theme, &self.class, status);
        renderer.fill_quad(
            Quad {
                bounds: layout.bounds(),
                border: appearance.border,
                shadow: appearance.shadow,
                snap: appearance.snap,
            },
            appearance.background,
        );

        let (child_layout, child_tree) = layout.iter(&tree.children).next().unwrap();
        self.base.draw(
            child_tree,
            renderer,
            theme,
            &renderer::Style {
                text_color: appearance.text_color,
            },
            child_layout,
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
        if !self.disabled && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            let (child_layout, child_tree) = layout.iter(&tree.children).next().unwrap();
            self.base
                .mouse_interaction(child_tree, child_layout, cursor, viewport, renderer)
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
        let (child_layout, child_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
        self.base
            .operate(child_tree, child_layout, viewport, renderer, operation);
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
        let state = tree.state.downcast_mut::<State>();
        if !state.is_open {
            let (child_layout, child_tree) = layout.iter_mut(&mut tree.children).next().unwrap();
            return self.base.overlay(
                child_tree,
                child_layout,
                renderer,
                viewport,
                translation,
                window,
            );
        }
        let items = self.items.resolve();
        state.sync_metrics(items, self.menu_width, renderer);
        let overlay = DropdownOverlay {
            state,
            items,
            menu_width: self.menu_width,
            max_height: self.max_height,
            offset: self.offset,
            trigger: layout.bounds() + translation,
            on_close: self.on_close.as_ref(),
            class: &self.menu_class,
            window,
        };
        let menu = overlay.menu();
        if overlay.state.needs_initial_scroll {
            overlay.state.needs_initial_scroll = false;
            if let Some(index) = overlay.state.active_index
                && overlay.items[index].is_selected()
            {
                overlay.state.scroll_offset =
                    menu::scroll_offset_for_item(&overlay.state.metrics, index, &menu);
            } else {
                ensure_active_visible(overlay.state, &menu);
            }
        }
        menu::clamp_scroll_offset(&mut overlay.state.scroll_offset, &menu);
        vec![overlay::Element::new(Box::new(overlay))]
    }
}

struct DropdownOverlay<'a, 'b, Message> {
    state: &'b mut State,
    items: &'b [Item<'a, Message>],
    menu_width: MenuWidth,
    max_height: f32,
    offset: f32,
    trigger: Rectangle,
    on_close: Option<&'b Message>,
    class: &'b <Theme as menu::Catalog>::Class<'a>,
    window: Size,
}

impl<Message> DropdownOverlay<'_, '_, Message> {
    fn menu(&self) -> menu::Layout {
        menu::layout(
            &self.state.metrics,
            self.state.scroll_offset,
            self.trigger,
            self.menu_width,
            self.max_height,
            self.offset,
            Rectangle::with_size(self.window),
        )
    }
}

impl<Message: Clone> DropdownOverlay<'_, '_, Message> {
    fn handle_event(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) {
        self.handle_event_at(event, cursor, shell, Instant::now());
    }

    fn handle_event_at(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
        now: Instant,
    ) {
        let menu = self.menu();
        let position = cursor.land().position();
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                shell.capture_event();
                if let Some(position) = position
                    && let Some(drag) = self.state.scroll_drag
                {
                    self.state.scroll_offset = menu::scroll_offset_from_thumb_position(
                        &menu,
                        position.y - drag.cursor_offset,
                    );
                    shell.request_redraw();
                    return;
                }
                if let Some(position) = position {
                    let hit = menu::hit_test(&self.state.metrics, &menu, position);
                    let next = match hit {
                        Hit::Row(index) => {
                            self.state.pointer_in_menu = true;
                            self.items[index].is_enabled().then_some(index)
                        }
                        Hit::Chrome => {
                            self.state.pointer_in_menu = true;
                            None
                        }
                        Hit::Outside => {
                            if self.state.pointer_in_menu {
                                self.state.pointer_in_menu = false;
                                None
                            } else {
                                self.state.active_index
                            }
                        }
                    };
                    if next != self.state.active_index {
                        self.state.active_index = next;
                        self.state.typeahead.clear();
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if self.state.scroll_drag.is_none()
                    && std::mem::take(&mut self.state.pointer_in_menu)
                    && self.state.active_index.take().is_some()
                {
                    self.state.typeahead.clear();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if self.state.scroll_drag.take().is_some() {
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(position) = position
                    && menu.bounds.contains(position)
                {
                    let changed = menu::scroll_menu_by(&mut self.state.scroll_offset, &menu, delta);
                    shell.capture_event();
                    if changed {
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if let Some(position) = position {
                    if let Some(thumb) = menu::scrollbar_thumb_at_position(&menu, position) {
                        self.state.scroll_drag = Some(ScrollDrag {
                            cursor_offset: position.y - thumb.y,
                        });
                        shell.capture_event();
                        shell.request_redraw();
                        return;
                    }
                    match menu::hit_test(&self.state.metrics, &menu, position) {
                        Hit::Row(index) => {
                            self.state.active_index =
                                self.items[index].is_enabled().then_some(index);
                            self.state.typeahead.clear();
                            if let Some(message) = self.items[index].message() {
                                shell.publish(message.clone());
                                close(self.state, self.on_close, shell);
                            }
                            shell.capture_event();
                            shell.request_redraw();
                        }
                        Hit::Chrome => {
                            self.state.active_index = None;
                            self.state.typeahead.clear();
                            shell.capture_event();
                            shell.request_redraw();
                        }
                        Hit::Outside => {
                            close(self.state, self.on_close, shell);
                            shell.capture_event();
                            shell.request_redraw();
                        }
                    }
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                ..
            }) => match key.as_ref() {
                keyboard::Key::Named(key::Named::Escape) => {
                    close(self.state, self.on_close, shell);
                    shell.capture_event();
                    shell.request_redraw();
                }
                keyboard::Key::Named(key::Named::ArrowDown) => {
                    self.state.move_next(self.items);
                    ensure_active_visible(self.state, &menu);
                    shell.capture_event();
                    shell.request_redraw();
                }
                keyboard::Key::Named(key::Named::ArrowUp) => {
                    self.state.move_previous(self.items);
                    ensure_active_visible(self.state, &menu);
                    shell.capture_event();
                    shell.request_redraw();
                }
                keyboard::Key::Named(key::Named::Home) => {
                    self.state.typeahead.clear();
                    self.state.active_index = item::first_navigable_index(self.items);
                    ensure_active_visible(self.state, &menu);
                    shell.capture_event();
                    shell.request_redraw();
                }
                keyboard::Key::Named(key::Named::End) => {
                    self.state.typeahead.clear();
                    self.state.active_index = item::last_navigable_index(self.items);
                    ensure_active_visible(self.state, &menu);
                    shell.capture_event();
                    shell.request_redraw();
                }
                keyboard::Key::Named(key::Named::Enter) => {
                    if let Some(index) = self.state.active_index
                        && let Some(message) = self.items[index].message()
                    {
                        shell.publish(message.clone());
                        close(self.state, self.on_close, shell);
                        shell.request_redraw();
                    }
                    shell.capture_event();
                }
                keyboard::Key::Named(key::Named::Space)
                    if typeahead::allows_modifiers(*modifiers) =>
                {
                    if self.state.typeahead.is_active(now) {
                        if self.state.typeahead(self.items, " ", now) {
                            ensure_active_visible(self.state, &menu);
                            shell.request_redraw();
                        }
                    } else if let Some(index) = self.state.active_index
                        && let Some(message) = self.items[index].message()
                    {
                        shell.publish(message.clone());
                        close(self.state, self.on_close, shell);
                        shell.request_redraw();
                    }
                    shell.capture_event();
                }
                _ => {
                    if typeahead::allows_modifiers(*modifiers)
                        && let Some(text) = text.as_deref()
                        && typeahead::is_printable(text)
                    {
                        if self.state.typeahead(self.items, text, now) {
                            ensure_active_visible(self.state, &menu);
                            shell.request_redraw();
                        }
                        shell.capture_event();
                    }
                }
            },
            _ => {}
        }
    }
}

impl<Message, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for DropdownOverlay<'_, '_, Message>
where
    Message: Clone,
    Renderer: text::Renderer + svg::Renderer,
{
    fn update(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
    ) {
        let was_open = self.state.is_open;
        self.handle_event(event, cursor, shell);
        if self.state.is_open != was_open {
            shell.invalidate_overlay();
        }
    }

    fn mouse_interaction(&self, cursor: mouse::Cursor, _renderer: &Renderer) -> mouse::Interaction {
        let menu = self.menu();
        if self.state.scroll_drag.is_some() {
            return mouse::Interaction::Idle;
        }

        let Some(position) = cursor.position() else {
            return mouse::Interaction::Idle;
        };

        match menu::hit_test(&self.state.metrics, &menu, position) {
            Hit::Row(index) if self.items[index].message().is_some() => mouse::Interaction::Pointer,
            _ => mouse::Interaction::Idle,
        }
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        _defaults: &renderer::Style,
        cursor: mouse::Cursor,
    ) {
        let style = <Theme as menu::Catalog>::style(theme, self.class);
        let menu = self.menu();
        renderer.with_layer(Rectangle::with_size(self.window), |renderer| {
            draw_menu(
                renderer,
                &style,
                self.items,
                &self.state.metrics,
                &menu,
                self.state.active_index,
                cursor,
            );
        });
    }
}

fn close<Message: Clone>(
    state: &mut State,
    on_close: Option<&Message>,
    shell: &mut Shell<'_, Message>,
) {
    state.close();
    if let Some(message) = on_close {
        shell.publish(message.clone());
    }
}
fn ensure_active_visible(state: &mut State, menu: &menu::Layout) {
    let Some(index) = state.active_index else {
        return;
    };
    let row = menu::item_bounds(&state.metrics, index, menu);
    let top = menu.bounds.y + MENU_PADDING;
    let bottom = menu.bounds.y + menu.bounds.height - MENU_PADDING;
    if row.y < top {
        state.scroll_offset -= top - row.y;
    } else if row.y + row.height > bottom {
        state.scroll_offset += row.y + row.height - bottom;
    }
    menu::clamp_scroll_offset(&mut state.scroll_offset, menu);
}

fn draw_menu<Message, Renderer: text::Renderer + svg::Renderer>(
    renderer: &mut Renderer,
    style: &menu::Style,
    items: &[Item<'_, Message>],
    metrics: &menu::Metrics,
    menu: &menu::Layout,
    active_index: Option<usize>,
    cursor: mouse::Cursor,
) {
    renderer.with_layer(
        menu.bounds.expand(
            style.shadow.blur_radius + style.shadow.offset.x.abs().max(style.shadow.offset.y.abs()),
        ),
        |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: menu.bounds,
                    border: style.border,
                    shadow: style.shadow,
                    ..Quad::default()
                },
                style.background,
            );
            let content = menu::content_bounds(menu);
            renderer.with_layer(content, |renderer| {
                draw_items(renderer, style, items, metrics, menu, active_index, content)
            });
            if menu.content_height > menu.bounds.height {
                draw_scroll_indicator(renderer, style, menu, cursor);
            }
        },
    );
}

fn draw_items<Message, Renderer: text::Renderer + svg::Renderer>(
    renderer: &mut Renderer,
    style: &menu::Style,
    items: &[Item<'_, Message>],
    metrics: &menu::Metrics,
    menu: &menu::Layout,
    active_index: Option<usize>,
    viewport: Rectangle,
) {
    let font = renderer.font();
    for index in menu::visible_range(metrics, menu, viewport) {
        let item = &items[index];
        let bounds = menu::item_bounds(metrics, index, menu);
        let Some(visible) = bounds.intersection(&viewport) else {
            continue;
        };
        match item {
            Item::Separator => renderer.fill_quad(
                Quad {
                    bounds: Rectangle {
                        x: bounds.x + ITEM_HORIZONTAL_PADDING,
                        y: bounds.center_y(),
                        width: bounds.width - ITEM_HORIZONTAL_PADDING * 2.0,
                        height: 1.0,
                    },
                    ..Quad::default()
                },
                style.separator_color,
            ),
            Item::Section { title } => renderer.fill_text(
                Text {
                    content: title.to_string(),
                    bounds: Size::new(bounds.width - ITEM_HORIZONTAL_PADDING * 2.0, bounds.height),
                    size: Pixels(SECTION_TEXT_SIZE),
                    line_height: text::LineHeight::Relative(1.2),
                    font,
                    align_x: text::Alignment::Default,
                    align_y: iced_core::alignment::Vertical::Center,
                    shaping: text::Shaping::Basic,
                    wrapping: text::Wrapping::None,
                    ellipsis: text::Ellipsis::End,
                    hint_factor: renderer.hint_factor(),
                },
                Point::new(bounds.x + ITEM_HORIZONTAL_PADDING, bounds.center_y()),
                style.section_text_color,
                viewport,
            ),
            Item::Action {
                title,
                on_press,
                leading,
                selected,
            } => {
                let enabled = on_press.is_some();
                if active_index == Some(index) && enabled {
                    renderer.fill_quad(
                        Quad {
                            bounds: visible,
                            border: Border::default()
                                .rounded(Radii::within(style.border.radius.top_left, MENU_PADDING)),
                            ..Quad::default()
                        },
                        style.hover_background,
                    );
                }
                let leading_width = if menu.has_leading {
                    LEADING_SIZE + LEADING_GAP
                } else {
                    0.0
                };
                let trailing_width = if menu.has_selected {
                    CHECK_SIZE + CHECK_GAP
                } else {
                    0.0
                };
                if let Some(leading) = leading {
                    draw_leading(
                        renderer,
                        leading,
                        Rectangle {
                            x: bounds.x + ITEM_HORIZONTAL_PADDING,
                            y: bounds.center_y() - LEADING_SIZE / 2.0,
                            width: LEADING_SIZE,
                            height: LEADING_SIZE,
                        },
                        if enabled {
                            style.leading_color
                        } else {
                            style.disabled_text_color
                        },
                        viewport,
                    );
                }
                renderer.fill_text(
                    Text {
                        content: title.to_string(),
                        bounds: Size::new(
                            (bounds.width
                                - ITEM_HORIZONTAL_PADDING * 2.0
                                - leading_width
                                - trailing_width)
                                .max(0.0),
                            bounds.height,
                        ),
                        size: Pixels(ACTION_TEXT_SIZE),
                        line_height: text::LineHeight::Relative(1.2),
                        font,
                        align_x: text::Alignment::Default,
                        align_y: iced_core::alignment::Vertical::Center,
                        shaping: text::Shaping::Basic,
                        wrapping: text::Wrapping::None,
                        ellipsis: text::Ellipsis::End,
                        hint_factor: renderer.hint_factor(),
                    },
                    Point::new(
                        bounds.x + ITEM_HORIZONTAL_PADDING + leading_width,
                        bounds.center_y(),
                    ),
                    if enabled {
                        style.text_color
                    } else {
                        style.disabled_text_color
                    },
                    viewport,
                );
                if *selected {
                    renderer.draw_svg(
                        svg::Svg::new(icon::check()).color(if enabled {
                            style.check_color
                        } else {
                            style.disabled_text_color
                        }),
                        Rectangle {
                            x: bounds.x + bounds.width - ITEM_HORIZONTAL_PADDING - CHECK_SIZE,
                            y: bounds.center_y() - CHECK_SIZE / 2.0,
                            width: CHECK_SIZE,
                            height: CHECK_SIZE,
                        },
                        viewport,
                    );
                }
            }
        }
    }
}

fn draw_leading<Renderer: text::Renderer>(
    renderer: &mut Renderer,
    leading: &Leading<Font>,
    bounds: Rectangle,
    color: Color,
    viewport: Rectangle,
) {
    let mut buffer = [0; 4];
    let content = leading.code_point.encode_utf8(&mut buffer);
    renderer.fill_text(
        Text {
            content: content.to_string(),
            bounds: bounds.size(),
            size: leading.size.unwrap_or(Pixels(bounds.height)),
            line_height: leading.line_height,
            font: leading.font,
            align_x: text::Alignment::Center,
            align_y: iced_core::alignment::Vertical::Center,
            shaping: leading.shaping,
            wrapping: text::Wrapping::None,
            ellipsis: text::Ellipsis::None,
            hint_factor: renderer.hint_factor(),
        },
        bounds.center(),
        color,
        viewport,
    );
}

fn draw_scroll_indicator<Renderer: renderer::Renderer>(
    renderer: &mut Renderer,
    style: &menu::Style,
    menu: &menu::Layout,
    _cursor: mouse::Cursor,
) {
    if let Some(thumb) = menu::scrollbar_thumb_bounds(menu) {
        renderer.fill_quad(
            Quad {
                bounds: thumb,
                border: Border::default()
                    .rounded(style.border.radius.top_left.min(SCROLLBAR_WIDTH / 2.0)),
                ..Quad::default()
            },
            style.scrollbar_color,
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub background: Background,
    pub border: Border,
    pub text_color: Color,
    pub shadow: Shadow,
    pub snap: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Active,
    Hovered,
    Opened,
    Disabled,
}

pub trait Catalog {
    type Class<'a>;
    /// Returns the default dropdown style class.
    fn default<'a>() -> Self::Class<'a>;
    /// Resolves a dropdown appearance for a class and status.
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    #[default]
    Standard,
    Subtle,
}
pub enum Class<'a> {
    Variant(Variant),
    Custom(StyleFn<'a>),
}
impl Default for Class<'_> {
    fn default() -> Self {
        Self::Variant(Variant::default())
    }
}
impl<'a> From<Variant> for Class<'a> {
    fn from(value: Variant) -> Self {
        Self::Variant(value)
    }
}
impl<'a> From<StyleFn<'a>> for Class<'a> {
    fn from(value: StyleFn<'a>) -> Self {
        Self::Custom(value)
    }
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

/// Returns the appearance for a dropdown variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    let (background, border) = match variant {
        Variant::Standard => (
            Some(match status {
                Status::Active | Status::Disabled => theme.surface(Surface::Raised),
                Status::Hovered => theme.interaction_on(Surface::Raised, Interaction::Hover),
                Status::Opened => theme.interaction_on(Surface::Raised, Interaction::Selected),
            }),
            theme.colors().borders.standard,
        ),
        Variant::Subtle => (
            match status {
                Status::Active | Status::Disabled => None,
                Status::Hovered => Some(theme.colors().interaction.hover),
                Status::Opened => Some(theme.colors().interaction.selected),
            },
            theme.colors().borders.subtle,
        ),
    };
    Style {
        background: background.map_or(Background::Color(iced_core::Color::TRANSPARENT), |color| {
            Background::Color(color.into())
        }),
        border: Border {
            color: border.into(),
            width: if variant == Variant::Subtle {
                0.0
            } else {
                theme.appearance().border.hairline
            },
            radius: theme.appearance().radius.sm.into(),
        },
        text_color: if status == Status::Disabled {
            theme.colors().content.disabled.into()
        } else {
            theme.colors().content.primary.into()
        },
        shadow: Shadow::default(),
        snap: true,
    }
}
