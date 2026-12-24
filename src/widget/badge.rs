//! Badges are compact, non-interactive indicators for labels, custom content, and status dots.

use crate::{
    Theme,
    token::Intent,
    widget::{
        Compose, Composed, Space,
        container::{self, Container, container},
        text::{self, IntoFragment, Text},
    },
};
use iced_core::{Alignment, Background, Border, Length, Padding, Pixels};

pub use iced_widget::container::Style;

pub type StyleFn<'a> = container::StyleFn<'a>;

/// Creates a badge displaying a `label`.
pub fn badge<'a>(label: impl IntoFragment<'a>) -> Badge<'a> {
    Badge::new(label)
}

/// Creates a badge wrapping arbitrary widget `content`.
///
/// The badge's background, border, shape, and padding still apply, and inherited
/// text inside `content` picks up the badge's foreground color.
pub fn custom<'a, W>(content: W) -> Badge<'a, Custom<W>> {
    Badge::custom(content)
}

/// Creates a dot-only indicator badge for unread or status markers.
///
/// Defaults to [`Shape::Pill`] with zero padding and a square diameter driven
/// by [`Size::dot_size`].
pub fn dot<'a>() -> Badge<'a, Dot> {
    Badge::dot()
}

/// Text label content for a [`Badge`].
pub struct Label<'a>(Text<'a>);

/// Arbitrary widget content for a [`Badge`].
pub struct Custom<W>(W);

/// Dot-only content for a [`Badge`].
pub struct Dot;

/// A compact indicator describing nearby content.
pub type Badge<'a, C = Label<'a>> = Composed<Settings<'a, C>>;

/// The configuration a [`Badge`] is built from.
pub struct Settings<'a, C = Label<'a>> {
    content: C,
    class: Class<'a>,
    shape: Shape,
    size: Size,
    padding: Option<Padding>,
    width: Option<Length>,
}

impl<'a> Badge<'a> {
    /// Creates a badge displaying `label`.
    pub fn new(label: impl IntoFragment<'a>) -> Self {
        Settings {
            content: Label(text::text(label)),
            class: Class::default(),
            shape: Shape::default(),
            size: Size::default(),
            padding: None,
            width: None,
        }
        .into()
    }
}

impl<'a, W> Badge<'a, Custom<W>> {
    /// Creates a badge wrapping arbitrary widget `content`.
    pub fn custom(content: W) -> Self {
        Settings {
            content: Custom(content),
            class: Class::default(),
            shape: Shape::default(),
            size: Size::default(),
            padding: None,
            width: None,
        }
        .into()
    }
}

impl<'a> Badge<'a, Dot> {
    /// Creates a dot-only indicator badge.
    pub fn dot() -> Self {
        Settings {
            content: Dot,
            class: Class::default(),
            shape: Shape::Pill,
            size: Size::default(),
            padding: None,
            width: None,
        }
        .into()
    }
}

impl<'a, C> Badge<'a, C>
where
    Settings<'a, C>: Compose,
{
    /// Sets the style of the badge.
    #[must_use]
    pub fn class(mut self, class: impl Into<Class<'a>>) -> Self {
        self.configure(|settings| settings.class = class.into());
        self
    }

    /// Sets the corner treatment of built-in variants.
    #[must_use]
    pub fn shape(mut self, shape: Shape) -> Self {
        self.configure(|settings| settings.shape = shape);
        self
    }

    /// Sets the scale of the badge (text size, padding, or dot diameter).
    #[must_use]
    pub fn size(mut self, size: Size) -> Self {
        self.configure(|settings| settings.size = size);
        self
    }

    /// Overrides the padding between the content and the badge edge.
    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.configure(|settings| settings.padding = Some(padding.into()));
        self
    }

    /// Sets the width of the badge; content is centered within it.
    ///
    /// A fixed width keeps badges of varying labels aligned in a list.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.configure(|settings| settings.width = Some(width.into()));
        self
    }
}

fn container_class<'a>(class: Class<'a>, shape: Shape) -> container::Class<'a> {
    match class {
        Class::Variant(variant) => container::Class::Custom(Box::new(move |theme: &Theme| {
            appearance(theme, variant, shape)
        })),
        Class::Custom(style) => container::Class::Custom(style),
    }
}

impl<'a> Compose for Settings<'a, Label<'a>> {
    type View = Container<'a, Text<'a>>;

    fn view(self) -> Self::View {
        let class = container_class(self.class, self.shape);
        let padding = self.padding.unwrap_or_else(|| self.size.padding());

        container(self.content.0.size(self.size.text_size()))
            .class(class)
            .padding(padding)
            .width(self.width.unwrap_or(Length::Shrink))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
    }
}

impl<'a, W> Compose for Settings<'a, Custom<W>> {
    type View = Container<'a, W>;

    fn view(self) -> Self::View {
        let class = container_class(self.class, self.shape);
        let padding = self.padding.unwrap_or_else(|| self.size.padding());

        container(self.content.0)
            .class(class)
            .padding(padding)
            .width(self.width.unwrap_or(Length::Shrink))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
    }
}

impl<'a> Compose for Settings<'a, Dot> {
    type View = Container<'a, Space>;

    fn view(self) -> Self::View {
        let class = container_class(self.class, self.shape);
        let diameter = self.size.dot_size();

        container(Space::new())
            .class(class)
            .padding(self.padding.unwrap_or(Padding::ZERO))
            .width(self.width.unwrap_or_else(|| diameter.into()))
            .height(diameter)
    }
}

/// The visual treatment of a semantic badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SemanticStyle {
    /// A high-emphasis semantic fill.
    Solid,
    /// A low-emphasis semantic fill.
    Soft,
    /// Semantic content and border on the surrounding surface.
    Outline,
}

/// A built-in Moonveil badge style.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A low-emphasis neutral fill for counts and metadata.
    #[default]
    Neutral,
    /// A neutral border without a fill for types and categories.
    Outline,
    /// A badge carrying explicit semantic intent and treatment.
    Semantic {
        intent: Intent,
        style: SemanticStyle,
    },
}

/// The corner treatment of a badge.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// Tight rounding suited to labels and statuses.
    #[default]
    Rounded,
    /// Fully rounded ends suited to counts and tags.
    Pill,
}

/// The scale of a badge (text size, padding, and dot diameter).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Size {
    Small,
    #[default]
    Medium,
    Large,
}

impl Size {
    /// The label text size in logical pixels.
    pub fn text_size(self) -> Pixels {
        match self {
            Self::Small => text::Size::Label.px(text::Scale::Small),
            Self::Medium => text::Size::Label.into(),
            Self::Large => text::Size::Body.into(),
        }
    }

    /// The padding between the content and the badge edge.
    pub fn padding(self) -> Padding {
        match self {
            Self::Small => Padding::from([1.0, 5.0]),
            Self::Medium => Padding::from([2.0, 6.0]),
            Self::Large => Padding::from([3.0, 8.0]),
        }
    }

    /// The diameter of a [`dot`] badge in logical pixels.
    pub fn dot_size(self) -> Pixels {
        match self {
            Self::Small => Pixels(6.0),
            Self::Medium => Pixels(8.0),
            Self::Large => Pixels(10.0),
        }
    }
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

/// Returns the style for a built-in badge variant and shape.
pub fn appearance(theme: &Theme, variant: Variant, shape: Shape) -> Style {
    let colors = theme.colors();
    // Only unfilled variants draw a border so fills and outlines stay distinct.
    let (background, text_color, border_color) = match variant {
        // A translucent overlay stays visible on every surface, and content is validated against it.
        Variant::Neutral => (
            Some(colors.interaction.pressed),
            colors.content.secondary,
            None,
        ),
        Variant::Outline => (
            None,
            colors.content.secondary,
            Some(colors.borders.standard),
        ),
        Variant::Semantic { intent, style } => {
            let semantic = colors.semantic(intent);

            match style {
                SemanticStyle::Solid => (
                    Some(semantic.solid.active.color),
                    semantic.solid.active.text,
                    None,
                ),
                SemanticStyle::Soft => (
                    Some(semantic.soft.active.color),
                    semantic.soft.active.text,
                    None,
                ),
                SemanticStyle::Outline => (None, semantic.foreground, Some(semantic.border)),
            }
        }
    };
    let radius = match shape {
        Shape::Rounded => theme.appearance().radius.xs,
        Shape::Pill => theme.appearance().radius.full,
    };

    Style {
        text_color: Some(text_color.into()),
        background: background.map(|color| Background::Color(color.into())),
        border: Border {
            color: border_color.map_or(iced_core::Color::TRANSPARENT, Into::into),
            width: border_color.map_or(0.0, |_| theme.appearance().border.hairline),
            radius: radius.into(),
        },
        ..Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_semantic_uses_soft_pair() {
        let theme = Theme::default_dark();
        let style = appearance(
            &theme,
            Variant::Semantic {
                intent: Intent::Success,
                style: SemanticStyle::Soft,
            },
            Shape::Rounded,
        );
        let pair = theme.colors().success.soft.active;

        assert_eq!(style.background, Some(Background::Color(pair.color.into())));
        assert_eq!(style.text_color, Some(pair.text.into()));
    }

    #[test]
    fn outlines_have_no_fill() {
        let theme = Theme::default_dark();

        for variant in [
            Variant::Outline,
            Variant::Semantic {
                intent: Intent::Danger,
                style: SemanticStyle::Outline,
            },
        ] {
            assert_eq!(appearance(&theme, variant, Shape::Rounded).background, None);
        }
    }

    #[test]
    fn pill_uses_full_radius() {
        let theme = Theme::default_dark();
        let style = appearance(&theme, Variant::Neutral, Shape::Pill);

        assert_eq!(style.border.radius, theme.appearance().radius.full.into());
    }

    #[test]
    fn dot_defaults_to_pill_and_square_diameter() {
        let mut indicator = dot();
        assert_eq!(indicator.settings_mut().shape, Shape::Pill);

        for size in [Size::Small, Size::Medium, Size::Large] {
            let indicator = dot().size(size);
            let widget_size = iced_core::Widget::<(), Theme, ()>::size(&indicator);
            let expected = Length::Fixed(size.dot_size().0);

            assert_eq!(widget_size.width, expected);
            assert_eq!(widget_size.height, expected);
        }
    }

    #[test]
    fn custom_wraps_arbitrary_widget() {
        let custom_badge = custom(Space::new().width(12).height(12))
            .size(Size::Small)
            .width(32);
        let widget_size = iced_core::Widget::<(), Theme, ()>::size(&custom_badge);

        assert_eq!(widget_size.width, Length::Fixed(32.0));
        assert_eq!(widget_size.height, Length::Fit);
    }
}
