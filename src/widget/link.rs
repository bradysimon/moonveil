//! Clickable links for navigation, actions, and opening external URLs.
//!
//! `Link` wraps any child widget (typically [`text`](super::text) or an icon)
//! with link semantics: pointer cursor, hover/active underline, semantic color
//! states, and an optional trailing external-link icon. Use [`Link::on_press`]
//! to handle activation in your application.
//!
//! Enable the `open-links` crate feature to open URLs automatically via
//! `webbrowser`.

#[cfg(feature = "open-links")]
use std::{borrow::Cow, io};

use crate::{Polarity, Theme, color::Oklch, icon, spacing, token::Intent};
use iced_core::{
    Background, Border, Color, Event, Layout, Length, Padding, Pixels, Rectangle, Shell,
    Size as LayoutSize, Vector, Widget, layout, mouse, overlay, renderer, svg, touch,
    widget::{self, Tree, tree},
};

/// Default logical pixel size of the trailing external-link icon.
const DEFAULT_ICON_SIZE: f32 = 12.0;

/// Creates a [`Link`] wrapping `content`.
pub fn link<'a, Message, W>(content: W) -> Link<'a, Message, W> {
    Link::new(content)
}

/// Creates an external [`Link`] that opens `url` in the system browser and
/// displays a trailing external-link icon.
#[cfg(feature = "open-links")]
pub fn external<'a, Message, W>(content: W, url: impl Into<Cow<'a, str>>) -> Link<'a, Message, W> {
    Link::new(content).url(url).show_external_icon(true)
}

/// A clickable link wrapping arbitrary widget `content`.
pub struct Link<'a, Message, W> {
    content: W,
    #[cfg(feature = "open-links")]
    url: Option<Cow<'a, str>>,
    on_press: Option<Message>,
    #[cfg(feature = "open-links")]
    on_open_error: Option<Box<dyn Fn(io::Error) -> Message + 'a>>,
    external: bool,
    disabled: bool,
    underline: Underline,
    class: Class<'a>,
    padding: Padding,
    width: Length,
    height: Length,
    icon_size: f32,
}

impl<'a, Message, W> Link<'a, Message, W> {
    /// Creates a link wrapping `content`.
    pub fn new(content: W) -> Self {
        Self {
            content,
            #[cfg(feature = "open-links")]
            url: None,
            on_press: None,
            #[cfg(feature = "open-links")]
            on_open_error: None,
            external: false,
            disabled: false,
            underline: Underline::default(),
            class: Class::default(),
            padding: Padding::ZERO,
            width: Length::Shrink,
            height: Length::Shrink,
            icon_size: DEFAULT_ICON_SIZE,
        }
    }

    /// Sets a URL to open in the system browser when the link is clicked.
    #[cfg(feature = "open-links")]
    #[must_use]
    pub fn url(mut self, url: impl Into<Cow<'a, str>>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets a URL to open in the system browser when clicked, if `Some`.
    #[cfg(feature = "open-links")]
    #[must_use]
    pub fn url_maybe(mut self, url: Option<impl Into<Cow<'a, str>>>) -> Self {
        self.url = url.map(Into::into);
        self
    }

    /// Sets the message emitted when the link is clicked.
    #[must_use]
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Sets the message emitted when the link is clicked, if `Some`.
    #[must_use]
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    /// Sets a callback producing a message if opening [`Self::url`] fails.
    #[cfg(feature = "open-links")]
    #[must_use]
    pub fn on_open_error(mut self, f: impl Fn(io::Error) -> Message + 'a) -> Self {
        self.on_open_error = Some(Box::new(f));
        self
    }

    /// Shows or hides the trailing external-link icon.
    #[must_use]
    pub fn show_external_icon(mut self, show: bool) -> Self {
        self.external = show;
        self
    }

    /// Sets the logical pixel size of the trailing external-link icon.
    #[must_use]
    pub fn icon_size(mut self, size: impl Into<Pixels>) -> Self {
        self.icon_size = size.into().0.max(0.0);
        self
    }

    /// Disables all interaction on the link and renders it in its disabled state.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets when the link's underline is displayed.
    #[must_use]
    pub fn underline(mut self, underline: Underline) -> Self {
        self.underline = underline;
        self
    }

    /// Sets the style class of the link.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.class = class.into();
        self
    }

    /// Sets a custom style closure for the link.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.class = Class::Custom(Box::new(style));
        self
    }

    /// Sets the padding around the link's content.
    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets the width of the link.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the link.
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Whether the link has an action attached and is not disabled.
    fn is_interactive(&self) -> bool {
        let has_action = self.on_press.is_some();
        #[cfg(feature = "open-links")]
        let has_action = has_action || self.url.is_some();

        !self.disabled && has_action
    }

    fn resolve_style(&self, theme: &Theme, status: Status) -> Style {
        match &self.class {
            Class::Variant(variant) => appearance(theme, status, *variant, self.underline),
            Class::Custom(style_fn) => style_fn(theme, status),
        }
    }
}

/// The interaction status of a [`Link`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The link is idle.
    Active,
    /// The pointer is hovering over the link.
    Hovered,
    /// The link is being pressed.
    Pressed,
    /// The link is disabled or has no action attached.
    Disabled,
}

/// Controls when a [`Link`] renders an underline beneath its content.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Underline {
    /// Underlined only while hovered or pressed.
    #[default]
    Hover,
    /// Always underlined (except when disabled).
    Always,
    /// Never underlined.
    None,
}

/// A [`Link`] visual variant.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// Semantic accent foreground, matching Markdown links.
    #[default]
    Accent,
    /// Primary content foreground for high-contrast or monochrome UI.
    Primary,
    /// Secondary content foreground, stepping up to primary on hover/press.
    Secondary,
    /// Muted content foreground, stepping up on hover/press.
    Muted,
    /// Secondary foreground with a subtle hover/press background fill, suited to
    /// icon links and toolbar items. Similar to a ghost button.
    Ghost,
    /// Link carrying explicit semantic intent.
    Semantic(Intent),
}

/// The visual appearance of a [`Link`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Foreground color inherited by child text and content.
    pub text_color: Color,
    /// Color used to tint the trailing external-link icon.
    pub icon_color: Color,
    /// Color of the underline drawn beneath the content.
    pub underline_color: Color,
    /// Whether the underline is drawn.
    pub underline: bool,
    /// Thickness of the underline in logical pixels.
    pub underline_thickness: f32,
    /// Optional background fill behind the link bounds.
    pub background: Option<Background>,
    /// Border and corner radius around the link bounds.
    pub border: Border,
}

/// A custom link style function.
pub type StyleFn<'a> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

/// A built-in variant or custom style function.
pub enum Class<'a> {
    /// A pre-defined [`Variant`].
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

/// Returns the style for a built-in link variant, status, and underline policy.
pub fn appearance(
    theme: &Theme,
    status: Status,
    variant: Variant,
    underline_policy: Underline,
) -> Style {
    let colors = theme.colors();
    let app = theme.appearance();
    let underline_thickness = app.border.hairline;

    if status == Status::Disabled {
        let disabled: Color = colors.content.disabled.into();
        return Style {
            text_color: disabled,
            icon_color: disabled,
            underline_color: disabled,
            underline: false,
            underline_thickness,
            background: None,
            border: Border::default(),
        };
    }

    let show_underline = match underline_policy {
        Underline::Hover => matches!(status, Status::Hovered | Status::Pressed),
        Underline::Always => true,
        Underline::None => false,
    };

    let (text_color, background, border) = match variant {
        Variant::Accent => {
            let base = colors.accent.foreground;
            let color = match status {
                Status::Pressed => pressed_emphasis(base, theme.definition().polarity),
                _ => base,
            };
            (Color::from(color), None, Border::default())
        }
        Variant::Primary => {
            let base = colors.content.primary;
            let color = match status {
                Status::Pressed => pressed_emphasis(base, theme.definition().polarity),
                _ => base,
            };
            (Color::from(color), None, Border::default())
        }
        Variant::Secondary => {
            let color = match status {
                Status::Active | Status::Disabled => colors.content.secondary,
                Status::Hovered | Status::Pressed => colors.content.primary,
            };
            (Color::from(color), None, Border::default())
        }
        Variant::Muted => {
            let color = match status {
                Status::Active | Status::Disabled => colors.content.muted,
                Status::Hovered => colors.content.secondary,
                Status::Pressed => colors.content.primary,
            };
            (Color::from(color), None, Border::default())
        }
        Variant::Ghost => {
            let color = match status {
                Status::Active | Status::Disabled => colors.content.secondary,
                Status::Hovered | Status::Pressed => colors.content.primary,
            };
            let background = match status {
                Status::Active | Status::Disabled => None,
                Status::Hovered => Some(Background::Color(colors.interaction.hover.into())),
                Status::Pressed => Some(Background::Color(colors.interaction.pressed.into())),
            };
            let border = Border {
                radius: app.radius.sm.into(),
                ..Border::default()
            };
            (Color::from(color), background, border)
        }
        Variant::Semantic(intent) => {
            let base = colors.semantic(intent).foreground;
            let color = match status {
                Status::Pressed => pressed_emphasis(base, theme.definition().polarity),
                _ => base,
            };
            (Color::from(color), None, Border::default())
        }
    };

    Style {
        text_color,
        icon_color: text_color,
        underline_color: text_color,
        underline: show_underline,
        underline_thickness,
        background,
        border,
    }
}

/// Shifts a foreground color slightly away from the theme surface on press,
/// preserving or improving contrast.
fn pressed_emphasis(color: crate::Color, polarity: Polarity) -> crate::Color {
    let [l, c, h, a] = Oklch::from(color).components();
    let delta = match polarity {
        Polarity::Dark => 0.06,
        Polarity::Light => -0.06,
    };
    Oklch::new((l + delta).clamp(0.0, 1.0), c, h, a).into()
}

#[derive(Debug, Default)]
struct State {
    icon_bounds: Option<Rectangle>,
    is_hovered: bool,
    is_pressed: bool,
}

impl<Message, W> widget::Meta for Link<'_, Message, W> {}

impl<'a, Message, W, Renderer> Widget<Message, Theme, Renderer> for Link<'a, Message, W>
where
    Message: Clone + 'a,
    W: Widget<Message, Theme, Renderer>,
    Renderer: iced_core::Renderer + svg::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.content]);
    }

    fn size(&self) -> LayoutSize<Length> {
        LayoutSize {
            width: self.width,
            height: self.height,
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        if tree.children.is_empty() {
            tree.children.push(Tree::new(&mut self.content));
        }

        let limits = limits.width(self.width).height(self.height);
        let padded = limits.shrink(self.padding);
        let gap = spacing::XS;
        let icon_size = self.icon_size;
        let trailing_width = if self.external { icon_size + gap } else { 0.0 };

        let max_content_width = if padded.max.width.is_finite() {
            (padded.max.width - trailing_width).max(0.0)
        } else {
            f32::INFINITY
        };

        let content_limits = layout::Limits::new(
            LayoutSize::ZERO,
            LayoutSize::new(max_content_width, padded.max.height),
        );

        let child_tree = &mut tree.children[0];
        self.content.layout(child_tree, renderer, &content_limits);
        let content_size = child_tree.size;

        let inner_height = if self.external {
            content_size.height.max(icon_size)
        } else {
            content_size.height
        };

        let natural = LayoutSize::new(
            self.padding.x() + content_size.width + trailing_width,
            self.padding.y() + inner_height,
        );

        let final_size = limits.resolve(self.width, self.height, natural);
        let available_inner_height = (final_size.height - self.padding.y()).max(0.0);

        child_tree.translation = Vector::new(
            self.padding.left,
            self.padding.top + ((available_inner_height - content_size.height) * 0.5).max(0.0),
        );

        let state = tree.state.downcast_mut::<State>();
        state.icon_bounds = if self.external {
            Some(Rectangle {
                x: self.padding.left + content_size.width + gap,
                y: self.padding.top + ((available_inner_height - icon_size) * 0.5).max(0.0),
                width: icon_size,
                height: icon_size,
            })
        } else {
            None
        };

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

        if !self.disabled
            && let Some(child_tree) = tree.children.first_mut()
        {
            let child_layout =
                Layout::new(child_tree.size).move_to(bounds.position() + child_tree.translation);
            self.content.update(
                child_tree,
                event,
                child_layout,
                cursor,
                renderer,
                shell,
                viewport,
            );
        }

        let state = tree.state.downcast_mut::<State>();
        let interactive = self.is_interactive();

        if !interactive {
            if state.is_hovered || state.is_pressed {
                state.is_hovered = false;
                state.is_pressed = false;
                shell.request_redraw();
            }
            return;
        }

        let is_over = cursor.is_over(bounds);
        if state.is_hovered != is_over {
            state.is_hovered = is_over;
            shell.request_redraw();
        }

        if shell.is_event_captured() {
            return;
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                if is_over {
                    state.is_pressed = true;
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerLifted { .. }) => {
                if state.is_pressed {
                    state.is_pressed = false;
                    if is_over {
                        #[cfg(feature = "open-links")]
                        if let Some(url) = &self.url
                            && let Err(error) = webbrowser::open(url.as_ref())
                            && let Some(on_open_error) = &self.on_open_error
                        {
                            shell.publish(on_open_error(error));
                        }
                        if let Some(message) = self.on_press.clone() {
                            shell.publish(message);
                        }
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            Event::Touch(touch::Event::FingerLost { .. }) if state.is_pressed => {
                state.is_pressed = false;
                shell.request_redraw();
            }
            _ => {}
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
        if self.is_interactive() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _defaults: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        if !bounds.intersects(viewport) {
            return;
        }

        let state = tree.state.downcast_ref::<State>();
        let interactive = self.is_interactive();
        let is_over = interactive && cursor.is_over(bounds);

        let status = if !interactive {
            Status::Disabled
        } else if state.is_pressed {
            Status::Pressed
        } else if is_over {
            Status::Hovered
        } else {
            Status::Active
        };

        let style = self.resolve_style(theme, status);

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

        if let Some(child_tree) = tree.children.first() {
            let child_layout =
                Layout::new(child_tree.size).move_to(bounds.position() + child_tree.translation);
            let child_bounds = child_layout.bounds();
            let child_defaults = renderer::Style {
                text_color: style.text_color,
            };

            self.content.draw(
                child_tree,
                renderer,
                theme,
                &child_defaults,
                child_layout,
                cursor,
                viewport,
            );

            if style.underline && style.underline_thickness > 0.0 && child_bounds.width > 0.0 {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: child_bounds.x,
                            y: child_bounds.y + child_bounds.height - style.underline_thickness,
                            width: child_bounds.width,
                            height: style.underline_thickness,
                        },
                        snap: true,
                        ..renderer::Quad::default()
                    },
                    Background::Color(style.underline_color),
                );
            }
        }

        if let Some(icon_rel) = state.icon_bounds {
            let icon_bounds = Rectangle {
                x: bounds.x + icon_rel.x,
                y: bounds.y + icon_rel.y,
                ..icon_rel
            };
            renderer.draw_svg(
                svg::Svg::new(icon::external_link()).color(style.icon_color),
                icon_bounds,
                *viewport,
            );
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
        if let Some(child_tree) = tree.children.first_mut() {
            let child_layout = Layout::new(child_tree.size)
                .move_to(layout.bounds().position() + child_tree.translation);
            self.content
                .operate(child_tree, child_layout, viewport, renderer, operation);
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
        if let Some(child_tree) = tree.children.first_mut() {
            let child_layout = Layout::new(child_tree.size)
                .move_to(layout.bounds().position() + child_tree.translation);
            self.content.overlay(
                child_tree,
                child_layout,
                renderer,
                viewport,
                translation,
                window,
            )
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widget::text;
    use iced_core::{Point, shell, window};

    fn layout_link<Message: Clone + 'static, W: Widget<Message, Theme, ()>>(
        widget: &mut Link<'_, Message, W>,
    ) -> (Tree, Layout) {
        let mut tree = Tree::new(widget);
        let limits = layout::Limits::new(LayoutSize::ZERO, LayoutSize::new(400.0, 200.0));
        widget.layout(&mut tree, &(), &limits);
        let layout = Layout::new(tree.size);
        (tree, layout)
    }

    fn dispatch<Message: Clone + 'static, W: Widget<Message, Theme, ()>>(
        widget: &mut Link<'_, Message, W>,
        tree: &mut Tree,
        layout: Layout,
        event: Event,
        cursor: mouse::Cursor,
    ) -> Vec<Message> {
        let mut bus = shell::Bus::default();
        let mut shell = Shell::new(&window::Headless, shell::Waker::noop(), &mut bus);
        let viewport = Rectangle::with_size(LayoutSize::new(400.0, 200.0));
        widget.update(tree, &event, layout, cursor, &(), &mut shell, &viewport);
        bus.drain().map(|(msg, _)| msg).collect()
    }

    #[test]
    fn accent_uses_accent_foreground_and_hover_underline() {
        let theme = Theme::default_dark();
        let active = appearance(&theme, Status::Active, Variant::Accent, Underline::Hover);
        let hovered = appearance(&theme, Status::Hovered, Variant::Accent, Underline::Hover);
        let pressed = appearance(&theme, Status::Pressed, Variant::Accent, Underline::Hover);

        assert_eq!(
            active.text_color,
            Color::from(theme.colors().accent.foreground)
        );
        assert!(!active.underline);
        assert!(hovered.underline);
        assert!(pressed.underline);
        assert_ne!(pressed.text_color, active.text_color);
    }

    #[test]
    fn underline_policies_control_decoration() {
        let theme = Theme::default_light();

        let always_active = appearance(&theme, Status::Active, Variant::Accent, Underline::Always);
        let always_disabled =
            appearance(&theme, Status::Disabled, Variant::Accent, Underline::Always);
        let none_hovered = appearance(&theme, Status::Hovered, Variant::Accent, Underline::None);

        assert!(always_active.underline);
        assert!(!always_disabled.underline);
        assert!(!none_hovered.underline);
    }

    #[test]
    fn neutral_and_ghost_variants_step_up_on_hover() {
        let theme = Theme::default_dark();

        let secondary_active =
            appearance(&theme, Status::Active, Variant::Secondary, Underline::Hover);
        let secondary_hovered = appearance(
            &theme,
            Status::Hovered,
            Variant::Secondary,
            Underline::Hover,
        );
        assert_eq!(
            secondary_active.text_color,
            Color::from(theme.colors().content.secondary)
        );
        assert_eq!(
            secondary_hovered.text_color,
            Color::from(theme.colors().content.primary)
        );

        let muted_active = appearance(&theme, Status::Active, Variant::Muted, Underline::Hover);
        let muted_hovered = appearance(&theme, Status::Hovered, Variant::Muted, Underline::Hover);
        let muted_pressed = appearance(&theme, Status::Pressed, Variant::Muted, Underline::Hover);
        assert_eq!(
            muted_active.text_color,
            Color::from(theme.colors().content.muted)
        );
        assert_eq!(
            muted_hovered.text_color,
            Color::from(theme.colors().content.secondary)
        );
        assert_eq!(
            muted_pressed.text_color,
            Color::from(theme.colors().content.primary)
        );

        let ghost_active = appearance(&theme, Status::Active, Variant::Ghost, Underline::None);
        let ghost_hovered = appearance(&theme, Status::Hovered, Variant::Ghost, Underline::None);
        let ghost_pressed = appearance(&theme, Status::Pressed, Variant::Ghost, Underline::None);
        assert_eq!(ghost_active.background, None);
        assert_eq!(
            ghost_hovered.background,
            Some(Background::Color(theme.colors().interaction.hover.into()))
        );
        assert_eq!(
            ghost_pressed.background,
            Some(Background::Color(theme.colors().interaction.pressed.into()))
        );
    }

    #[test]
    fn disabled_uses_disabled_content_and_no_background() {
        let theme = Theme::default_dark();
        let style = appearance(&theme, Status::Disabled, Variant::Ghost, Underline::Always);

        assert_eq!(
            style.text_color,
            Color::from(theme.colors().content.disabled)
        );
        assert_eq!(style.icon_color, style.text_color);
        assert_eq!(style.background, None);
        assert!(!style.underline);
    }

    #[test]
    fn click_inside_publishes_message_and_outside_cancels() {
        let mut widget = link(text("Docs")).padding(8).on_press("clicked");
        let (mut tree, layout) = layout_link(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(4.0, 4.0));
        let outside = mouse::Cursor::Available(Point::new(300.0, 150.0));

        assert_eq!(
            widget.mouse_interaction(
                &tree,
                layout,
                inside,
                &Rectangle::with_size(LayoutSize::new(400.0, 200.0)),
                &(),
            ),
            mouse::Interaction::Pointer
        );

        // Press and release inside -> publishes message
        assert!(
            dispatch(
                &mut widget,
                &mut tree,
                layout,
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                inside,
            )
            .is_empty()
        );
        let messages = dispatch(
            &mut widget,
            &mut tree,
            layout,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            inside,
        );
        assert_eq!(messages, vec!["clicked"]);

        // Press inside, release outside -> cancels
        let _ = dispatch(
            &mut widget,
            &mut tree,
            layout,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        let messages = dispatch(
            &mut widget,
            &mut tree,
            layout,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            outside,
        );
        assert!(messages.is_empty());
    }

    #[test]
    fn disabled_link_ignores_clicks_and_has_no_pointer_cursor() {
        let mut widget = link(text("Docs"))
            .padding(8)
            .on_press("clicked")
            .disabled(true);
        let (mut tree, layout) = layout_link(&mut widget);
        let inside = mouse::Cursor::Available(Point::new(4.0, 4.0));

        assert_eq!(
            widget.mouse_interaction(
                &tree,
                layout,
                inside,
                &Rectangle::with_size(LayoutSize::new(400.0, 200.0)),
                &(),
            ),
            mouse::Interaction::None
        );

        let _ = dispatch(
            &mut widget,
            &mut tree,
            layout,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            inside,
        );
        let messages = dispatch(
            &mut widget,
            &mut tree,
            layout,
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            inside,
        );
        assert!(messages.is_empty());
    }

    #[test]
    fn external_icon_reserves_trailing_width() {
        let mut plain = link::<(), _>(text("Docs"));
        let (_, plain_layout) = layout_link(&mut plain);

        let mut ext = link(text("Docs")).on_press(()).show_external_icon(true);
        let (ext_tree, ext_layout) = layout_link(&mut ext);

        assert!(ext_layout.bounds().width > plain_layout.bounds().width);
        let state = ext_tree.state.downcast_ref::<State>();
        assert!(state.icon_bounds.is_some());
    }

    /// External URLs will auto-open in the system browser when the link is pressed,
    /// so they should be considered interactive.
    #[cfg(feature = "open-links")]
    #[test]
    fn external_url_is_interactive_without_a_message() {
        let widget = external::<(), _>(text("Docs"), "https://example.com");

        assert!(widget.is_interactive());
        assert!(widget.external);
    }
}
