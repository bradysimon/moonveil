use iced_core::{
    Alignment, Event, Layout, Length, Rectangle, Shell, Size, Vector, Widget, layout, mouse,
    overlay, renderer, svg,
    text::{self, IntoFragment},
    widget::{Operation, Tree, tree},
};

use super::defaults::CHEVRON_SIZE;
use crate::{
    Theme, icon, spacing,
    widget::{self, Row, delegate},
};

/// Creates a dropdown trigger displaying a single-line label and trailing chevron.
///
/// The trigger shrinks to its label by default and pins the chevron to the
/// trailing edge—ellipsizing overflowing labels—when the surrounding
/// [`Dropdown`](super::Dropdown) is given a fixed or fill width.
pub fn trigger<'a, Message, Renderer>(
    label: impl IntoFragment<'a>,
) -> impl iced_core::Widget<Message, Theme, Renderer> + 'a
where
    Message: 'a,
    Renderer: text::Renderer + svg::Renderer + 'a,
{
    let content = Row::with_children([
        widget::text::text(label)
            .wrapping(text::Wrapping::None)
            .ellipsis(text::Ellipsis::End)
            .width(Length::Fill)
            ._boxed(),
        widget::svg::svg(icon::chevron_down())
            .class(widget::svg::Variant::Muted)
            .width(CHEVRON_SIZE)
            .height(CHEVRON_SIZE)
            ._boxed(),
    ])
    .align_y(Alignment::Center)
    .spacing(spacing::SM);

    Trigger { inner: content }
}

/// Wraps a trigger row whose label uses `Length::Fill`, reporting `Length::Shrink`
/// width so an unsized [`Dropdown`](super::Dropdown) hugs its content while a
/// fixed- or fill-width [`Dropdown`](super::Dropdown) expands the label and pins
/// the trailing chevron to the right edge.
struct Trigger<W> {
    inner: W,
}

impl<W> iced_core::widget::Meta for Trigger<W>
where
    W: iced_core::widget::Meta,
{
    delegate::meta!(inner);
}

impl<Message, Renderer, W> Widget<Message, Theme, Renderer> for Trigger<W>
where
    W: Widget<Message, Theme, Renderer>,
{
    fn tag(&self) -> tree::Tag {
        self.inner.tag()
    }

    fn state(&self) -> tree::State {
        self.inner.state()
    }

    fn diff(&mut self, tree: &mut Tree) {
        self.inner.diff(tree);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, self.inner.size().height)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.inner.layout(tree, renderer, limits);
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.inner
            .operate(tree, layout, viewport, renderer, operation);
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
        self.inner
            .update(tree, event, layout, cursor, renderer, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.inner
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.inner
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        self.inner
            .overlay(tree, layout, renderer, viewport, translation, window)
    }
}
