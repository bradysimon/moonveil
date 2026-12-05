//! A button using Moonveil's theme.

use super::delegate;
use crate::widget::text::Size as TextSize;
use crate::{
    Color, Theme, Widget,
    token::{Fill, Interaction, Pair, Semantic, Surface},
    widget::Text,
};
use iced_core::{Background, Border, Length, Padding, Pixels, text::IntoFragment, widget::Meta};

pub use crate::token::Intent;
pub use iced_widget::button::{Catalog, Status, Style};

pub type StyleFn<'a> = iced_widget::button::StyleFn<'a, Theme>;

/// A widget that produces a message when pressed.
pub struct Button<'a, Message, W> {
    inner: iced_widget::Button<'a, Message, W, Theme>,
    /// The button's size, which affects a few style properties.
    ///
    /// Determines the button's default padding and text size,
    /// and tweaks the border radius of built-in variants.
    size: Size,
}

impl<'a, Message, W> Button<'a, Message, W> {
    /// Creates a button that produces a message when pressed.
    pub fn new(content: W) -> Self {
        Self {
            inner: iced_widget::Button::new(content),
            size: Size::Medium,
        }
    }

    /// Creates a button with a specified `size`.
    ///
    /// The size determines the button's default padding and text size,
    /// and tweaks the border radius of built-in variants.
    fn sized(content: W, size: Size) -> Self {
        Self {
            size,
            ..Self::new(content)
        }
        .padding(size.padding())
    }

    /// Sets the button's width.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.inner = self.inner.width(width);
        self
    }

    /// Sets the button's height.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.inner = self.inner.height(height);
        self
    }

    /// Overrides the button's padding without changing its style.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.inner = self.inner.padding(padding);
        self
    }

    /// Sets the message produced when the button is pressed.
    pub fn on_press(mut self, message: Message) -> Self {
        self.inner = self.inner.on_press(message);
        self
    }

    /// Sets a closure that produces a message when the button is pressed.
    pub fn on_press_with(mut self, on_press: impl Fn() -> Message + 'a) -> Self {
        self.inner = self.inner.on_press_with(on_press);
        self
    }

    /// Sets the press message, or disables the button if `None`.
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.inner = self.inner.on_press_maybe(message);
        self
    }

    /// Sets the press closure, or disables the button if `None`.
    pub fn on_press_maybe_with(mut self, on_press: Option<impl Fn() -> Message + 'a>) -> Self {
        self.inner = self.inner.on_press_maybe_with(on_press);
        self
    }

    /// Sets whether overflowing content is clipped.
    pub fn clip(mut self, clip: bool) -> Self {
        self.inner = self.inner.clip(clip);
        self
    }

    /// Sets a custom style, including the border radius.
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.inner = self.inner.style(style);
        self
    }

    /// Changes the style class. Use [`Variant`] to select a style.
    ///
    /// ```
    /// use moonveil::widget::button;
    ///
    /// let cancel = button::small("Cancel")
    ///     .class(button::Variant::Secondary)
    ///     .on_press(());
    /// ```
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        let class = match class.into() {
            Class::Variant(variant) => Class::Sized {
                variant,
                size: self.size,
            },
            class => class,
        };
        self.inner = self.inner.class(class);
        self
    }
}

impl<Message, W> Meta for Button<'_, Message, W> {
    delegate::meta!(inner);
}

impl<'a, Message, W, Renderer> iced_core::Widget<Message, Theme, Renderer>
    for Button<'a, Message, W>
where
    Message: 'a + Clone,
    W: iced_core::Widget<Message, Theme, Renderer>,
    Renderer: 'a + iced_core::Renderer,
{
    delegate::widget!(inner);
}

/// The size of the button, which affects its default padding and text size,
/// and tweaks the border radius of built-in variants.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl From<Size> for Pixels {
    fn from(value: Size) -> Self {
        match value {
            Size::Small => Pixels(TextSize::Body.sm()),
            Size::Medium => Pixels(TextSize::Body.md()),
            Size::Large => Pixels(TextSize::Body.lg()),
        }
    }
}

impl Size {
    /// Returns the default amount of padding for this button size.
    pub fn padding(&self) -> Padding {
        match self {
            Size::Small => PADDING_SM,
            Size::Medium => PADDING_MD,
            Size::Large => PADDING_LG,
        }
    }

    /// The border radius to use for this button size.
    /// Smaller buttons use a smaller radius to ensure they're not overly rounded.
    fn radius(self, theme: &Theme) -> f32 {
        let radius = &theme.appearance().radius;
        match self {
            Size::Small => radius.xs,
            _ => radius.sm,
        }
    }
}

/// Padding for [`small`] buttons.
pub const PADDING_SM: Padding = Padding {
    top: 2.0,
    bottom: 2.0,
    left: 6.0,
    right: 6.0,
};

/// Padding for the default button.
pub const PADDING_MD: Padding = Padding {
    top: 4.0,
    bottom: 4.0,
    left: 8.0,
    right: 8.0,
};

/// Padding for [`large`] buttons.
pub const PADDING_LG: Padding = Padding {
    top: 6.0,
    bottom: 6.0,
    left: 12.0,
    right: 12.0,
};

/// A wrapper for custom button content; any `Widget`.
pub struct Custom<W>(pub W);

/// Allows customizing text size when using [`small`] and [`large`] buttons.
/// Normal widgets are unaffected.
pub trait IntoButtonContent<'a> {
    type Child;

    fn into_child(self, label_size: f32) -> Self::Child;
}

impl<'a, T: IntoFragment<'a>> IntoButtonContent<'a> for T {
    type Child = Text<'a>;

    fn into_child(self, label_size: f32) -> Self::Child {
        iced_widget::text(self).size(label_size)
    }
}

impl<'a, W> IntoButtonContent<'a> for Custom<W> {
    type Child = W;

    fn into_child(self, _: f32) -> Self::Child {
        self.0
    }
}

/// Creates a [`Button`].
///
/// Use [`small`] or [`large`] if you want differently sized buttons.
pub fn button<'a, Message, W>(content: W) -> Button<'a, Message, W> {
    Button::new(content).padding(PADDING_MD)
}

/// Creates a button with small padding, label text (if given text), and radius.
pub fn small<'a, Message, Content>(content: Content) -> Button<'a, Message, Content::Child>
where
    Content: IntoButtonContent<'a>,
    Content::Child: Widget<Message>,
{
    let size = Size::Small;
    Button::sized(content.into_child(Pixels::from(size).0), size)
}

/// Creates a button with large padding, label text (if given text), and radius.
pub fn large<'a, Message, Content>(content: Content) -> Button<'a, Message, Content::Child>
where
    Content: IntoButtonContent<'a>,
    Content::Child: Widget<Message>,
{
    let size = Size::Large;
    Button::sized(content.into_child(Pixels::from(size).0), size)
}

/// The visual treatment of a semantic button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SemanticStyle {
    /// A high-emphasis semantic fill.
    Solid,
    /// A low-emphasis semantic fill.
    Soft,
    /// Semantic content and border on the surrounding surface.
    Outline,
    /// Semantic content without a persistent fill or border.
    Ghost,
}

/// A built-in Moonveil button style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// The primary action, mapped to accent solid tokens.
    #[default]
    Primary,
    /// A lower-emphasis neutral action on the raised surface.
    Secondary,
    /// A neutral action with a persistent strong border and no resting fill.
    Outline,
    /// A neutral action without a persistent border or resting fill.
    Ghost,
    /// An action carrying explicit semantic intent and treatment.
    Semantic {
        intent: Intent,
        style: SemanticStyle,
    },
    /// A neutral icon action.
    Icon,
    /// A selected icon action, mapped to accent soft tokens.
    IconSelected,
}

/// A built-in variant or downstream custom style function.
pub enum Class<'a> {
    /// A built-in, allocation-free Moonveil variant.
    Variant(Variant),
    /// Adjusts the button size and border radius.
    Sized { variant: Variant, size: Size },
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

impl Catalog for Theme {
    type Class<'a> = Class<'a>;

    fn default<'a>() -> Self::Class<'a> {
        Class::default()
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        match class {
            Class::Variant(variant) => appearance(self, status, *variant),
            Class::Sized { variant, size } => {
                let mut style = appearance(self, status, *variant);
                style.border.radius = size.radius(self).into();
                style
            }
            Class::Custom(style) => style(self, status),
        }
    }
}

/// Returns the resolved style for a built-in button variant and status.
pub fn appearance(theme: &Theme, status: Status, variant: Variant) -> Style {
    if status == Status::Disabled {
        return disabled(theme);
    }

    match variant {
        Variant::Primary => {
            let semantic = theme.colors().accent;
            filled(theme, semantic.solid, semantic.border, status)
        }
        Variant::Secondary => neutral_filled(theme, status),
        Variant::IconSelected => {
            let semantic = theme.colors().accent;
            filled(theme, semantic.soft, semantic.border, status)
        }
        Variant::Outline => outlined(
            theme,
            theme.colors().content.primary,
            Some(theme.colors().borders.strong),
            status,
        ),
        Variant::Ghost => outlined(theme, theme.colors().content.secondary, None, status),
        Variant::Semantic { intent, style } => {
            semantic_appearance(theme, semantic(theme, intent), style, status)
        }
        Variant::Icon => outlined(theme, theme.colors().content.secondary, None, status),
    }
}

fn neutral_filled(theme: &Theme, status: Status) -> Style {
    let background = match status {
        Status::Active | Status::Disabled => theme.surface(Surface::Raised),
        Status::Hovered => theme.interaction_on(Surface::Raised, Interaction::Hover),
        Status::Pressed => theme.interaction_on(Surface::Raised, Interaction::Pressed),
    };

    Style {
        background: Some(Background::Color(background.into())),
        text_color: theme.colors().content.primary.into(),
        border: control_border(
            theme,
            theme.colors().borders.standard,
            theme.appearance().border.control,
        ),
        ..Style::default()
    }
}

fn semantic_appearance(
    theme: &Theme,
    semantic: Semantic,
    treatment: SemanticStyle,
    status: Status,
) -> Style {
    match treatment {
        SemanticStyle::Solid => filled(theme, semantic.solid, semantic.border, status),
        SemanticStyle::Soft => filled(theme, semantic.soft, semantic.border, status),
        SemanticStyle::Outline => {
            outlined(theme, semantic.foreground, Some(semantic.border), status)
        }
        SemanticStyle::Ghost => outlined(theme, semantic.foreground, None, status),
    }
}

fn semantic(theme: &Theme, intent: Intent) -> Semantic {
    match intent {
        Intent::Accent => theme.colors().accent,
        Intent::Success => theme.colors().success,
        Intent::Warning => theme.colors().warning,
        Intent::Danger => theme.colors().danger,
    }
}

fn filled(theme: &Theme, fill: Fill, border_color: Color, status: Status) -> Style {
    let pair = pair(fill, status);

    Style {
        background: Some(Background::Color(pair.color.into())),
        text_color: pair.text.into(),
        border: control_border(theme, border_color, theme.appearance().border.control),
        ..Style::default()
    }
}

fn outlined(
    theme: &Theme,
    text_color: Color,
    border_color: Option<Color>,
    status: Status,
) -> Style {
    let background = match status {
        Status::Active | Status::Disabled => None,
        Status::Hovered => Some(Background::Color(theme.colors().interaction.hover.into())),
        Status::Pressed => Some(Background::Color(theme.colors().interaction.pressed.into())),
    };
    let (border_color, border_width) = border_color
        .map_or((iced_core::Color::TRANSPARENT, 0.0), |color| {
            (color.into(), theme.appearance().border.control)
        });

    Style {
        background,
        text_color: text_color.into(),
        border: Border {
            color: border_color,
            width: border_width,
            radius: theme.appearance().radius.sm.into(),
        },
        ..Style::default()
    }
}

fn disabled(theme: &Theme) -> Style {
    Style {
        text_color: theme.colors().content.disabled.into(),
        border: control_border(
            theme,
            theme.colors().borders.subtle,
            theme.appearance().border.hairline,
        ),
        ..Style::default()
    }
}

fn pair(fill: Fill, status: Status) -> Pair {
    match status {
        Status::Active | Status::Disabled => fill.active,
        Status::Hovered => fill.hovered,
        Status::Pressed => fill.pressed,
    }
}

fn control_border(theme: &Theme, color: Color, width: f32) -> Border {
    Border {
        color: color.into(),
        width,
        radius: theme.appearance().radius.sm.into(),
    }
}
