//! Compact, non-interactive keyboard shortcut hints.

mod shortcut;

pub use shortcut::{Key, Shortcut};

use crate::Theme;
use iced_core::{
    Background, Border, Color, Layout, Length, Pixels, Point, Rectangle, Size, Widget, layout,
    mouse,
    renderer::{self, Quad},
    svg,
    text::{self, Paragraph as _, Text},
    widget::{Meta, Tree},
};
use shortcut::Part;

const TEXT_SIZE: Pixels = Pixels(12.0);
const LINE_HEIGHT: text::LineHeight = text::LineHeight::Relative(1.2);
const ICON_SIZE: f32 = 12.0;
const PART_GAP: f32 = 2.0;

/// Displays a shortcut without registering a keyboard binding.
///
/// ```
/// use moonveil::widget::{kbd, kbd::Shortcut};
///
/// let hint = kbd(Shortcut::key('k').command());
/// let inline = kbd(Shortcut::key('p').command().shift()).class(kbd::Variant::Transparent);
/// ```
pub fn kbd(shortcut: Shortcut) -> Kbd {
    Kbd::new(shortcut)
}

/// A compact keycap or inline hint for a typed [`Shortcut`].
#[derive(Debug, Clone, Copy)]
pub struct Kbd {
    shortcut: Shortcut,
    variant: Variant,
}

impl Kbd {
    /// Creates a hint with the default rounded keycap treatment.
    pub fn new(shortcut: Shortcut) -> Self {
        Self {
            shortcut,
            variant: Variant::default(),
        }
    }

    /// Sets the visual treatment of the hint.
    #[must_use]
    pub fn class(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }
}

/// The visual treatment of a [`Kbd`] hint.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Variant {
    /// A compact rounded rectangle with a background and border.
    #[default]
    Keycap,
    /// Shortcut text and symbols with no background, border, or padding.
    Transparent,
    /// A filled keycap with fully rounded ends in rounded themes.
    Pill,
}

impl Variant {
    fn padding(self) -> (f32, f32) {
        match self {
            Self::Keycap => (6.0, 3.0),
            Self::Transparent => (0.0, 0.0),
            Self::Pill => (8.0, 3.0),
        }
    }
}

impl Meta for Kbd {}

impl<Message, Renderer> Widget<Message, Theme, Renderer> for Kbd
where
    Renderer: text::Renderer + svg::Renderer,
{
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let parts = self.shortcut.parts();
        let (horizontal, vertical) = self.variant.padding();
        let width = parts
            .iter()
            .map(|part| part_width(renderer, *part))
            .sum::<f32>()
            + parts
                .windows(2)
                .map(|pair| gap(pair[0], pair[1]))
                .sum::<f32>();
        tree.size = layout::atomic(
            limits,
            width.ceil() + horizontal * 2.0,
            15.0 + vertical * 2.0,
        );
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let colors = theme.colors();
        let (horizontal, _) = self.variant.padding();
        if self.variant != Variant::Transparent {
            let appearance = theme.appearance();
            let radius = match self.variant {
                Variant::Pill => appearance.radius.full,
                _ => appearance.radius.xs,
            };
            renderer.fill_quad(
                Quad {
                    bounds,
                    border: Border {
                        color: colors.borders.standard.into(),
                        width: appearance.border.hairline,
                        radius: radius.into(),
                    },
                    ..Quad::default()
                },
                Background::Color(colors.interaction.pressed.into()),
            );
        }

        draw_shortcut(
            renderer,
            self.shortcut,
            Point::new(bounds.x + bounds.width - horizontal, bounds.center_y()),
            bounds.height,
            colors.content.secondary.into(),
            clip,
        );
    }
}

/// Draws a keyboard shortcut at the specified `anchor` point.
pub(super) fn draw_shortcut<Renderer>(
    renderer: &mut Renderer,
    shortcut: Shortcut,
    anchor: Point,
    height: f32,
    color: Color,
    viewport: Rectangle,
) where
    Renderer: text::Renderer + svg::Renderer,
{
    let parts = shortcut.parts();
    let mut right = anchor.x;

    for (index, part) in parts.iter().copied().enumerate().rev() {
        let mut buffer = [0; 4];
        let width = match part.content(&mut buffer) {
            Err(icon) => {
                renderer.draw_svg(
                    svg::Svg::new(icon.handle()).color(color),
                    Rectangle {
                        x: right - ICON_SIZE,
                        y: anchor.y - ICON_SIZE / 2.0,
                        width: ICON_SIZE,
                        height: ICON_SIZE,
                    },
                    viewport,
                );
                ICON_SIZE
            }
            Ok(content) => {
                let width = measure_text_width(renderer, content);
                renderer.fill_text(
                    Text {
                        content: content.to_owned(),
                        bounds: Size::new(width.ceil() + 1.0, height),
                        align_x: text::Alignment::Right,
                        ..text_settings(renderer)
                    },
                    Point::new(right, anchor.y),
                    color,
                    viewport,
                );
                width
            }
        };

        right -= width;
        if index > 0 {
            right -= gap(parts[index - 1], part);
        }
    }
}

fn gap(left: Part, right: Part) -> f32 {
    if matches!(left, Part::Text("+")) || matches!(right, Part::Text("+")) {
        0.0
    } else {
        PART_GAP
    }
}

fn part_width<Renderer: text::Renderer>(renderer: &Renderer, part: Part) -> f32 {
    match part.content(&mut [0; 4]) {
        Ok(content) => measure_text_width(renderer, content),
        Err(_) => ICON_SIZE,
    }
}

fn measure_text_width<Renderer: text::Renderer>(renderer: &Renderer, content: &str) -> f32 {
    Renderer::Paragraph::with_text(Text {
        content,
        ..text_settings(renderer)
    })
    .min_width()
}

fn text_settings<Content: Default, Renderer: text::Renderer>(renderer: &Renderer) -> Text<Content> {
    Text {
        content: Content::default(),
        bounds: Size::INFINITE,
        size: TEXT_SIZE,
        line_height: LINE_HEIGHT,
        font: renderer.font(),
        align_x: text::Alignment::Default,
        align_y: iced_core::alignment::Vertical::Center,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
        ellipsis: text::Ellipsis::None,
        hint_factor: renderer.hint_factor(),
    }
}
