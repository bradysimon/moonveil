//! Shared UI elements used in the gallery example.
use std::sync::LazyLock;

use iced::Alignment::Center;
use iced::Length::Fill;
use iced::{Alignment, Length};
use moonveil::Widget;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{
    Space, column, dropdown, labeled, link, row, rule, scrollable, svg, text, tooltip,
};
use moonveil::{
    Color, Element, Theme, spacing,
    widget::{Column, Row, button, container},
};

use crate::gallery::Gallery;
use crate::message::Message;
use crate::section::Section;
use crate::sections;
use crate::shared::{Rounding, ThemeChoice};

static GITHUB_LOGO: LazyLock<svg::Handle> =
    LazyLock::new(|| svg::Handle::from_memory(include_bytes!("assets/github.svg")));

pub(crate) const COLOR_MODE_ICON: &[u8] = br##"
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
    <path d="M15 42 27 17l8 18 5-10 9 17H15Z" fill="#8dd2ff"/>
    <circle cx="45" cy="18" r="7" fill="#ffd27a"/>
    <path d="M18 46h30" stroke="#a6e89a" stroke-width="4" stroke-linecap="round"/>
</svg>
"##;

pub(crate) fn sidebar(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let mut navigation = Column::new().spacing(spacing::XS);

    for section in Section::ALL {
        pub fn indicator_style(theme: &Theme, is_active: bool) -> rule::Style {
            rule::Style {
                color: if is_active {
                    theme.colors().accent.foreground
                } else {
                    Color::TRANSPARENT
                }
                .into(),
                radius: theme.appearance().radius.full.into(),
                fill_mode: rule::FillMode::Full,
                snap: true,
            }
        }

        let selected = section == gallery.section;
        navigation = navigation.push(
            button(
                row![
                    container(
                        rule::vertical(3).style(move |theme| indicator_style(theme, selected))
                    )
                    .height(Fill.max(24)),
                    text(section.label()).style(move |theme| text::Style {
                        color: if selected {
                            Some(theme.colors().content.primary.into())
                        } else {
                            None
                        },
                        ..Default::default()
                    })
                ]
                .align_y(Center)
                .spacing(spacing::SM),
            )
            .class(button::Variant::Ghost)
            .on_press(Message::SelectSection(section))
            .padding([10.0, spacing::MD])
            .width(Fill),
        );
    }

    let body = container(
        column![
            column![
                text("MOONVEIL")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                text("Widget gallery")
                    .size(text::Size::Headline)
                    .class(text::Variant::Primary)
                    .line_height(1.0),
            ],
            Space::new().height(12),
            text("SECTIONS")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            scrollable(navigation).spacing(4).height(Fill),
        ]
        .spacing(spacing::MD),
    )
    .padding(iced::Padding::new(20.0).bottom(0))
    .width(Fill)
    .height(Fill);

    let footer = container(tooltip(
        link(
            svg(GITHUB_LOGO.clone())
                .class(svg::Variant::Secondary)
                .width(20)
                .height(20),
        )
        .url("https://github.com/bradysimon/moonveil")
        .class(link::Variant::Ghost)
        .underline(link::Underline::None)
        .padding(8),
        text("View on GitHub").size(text::Size::Label),
        tooltip::Position::Right,
    ))
    .padding(iced::Padding {
        top: 8.0,
        right: 12.0,
        bottom: 12.0,
        left: 12.0,
    })
    .width(Fill);

    container(column![body, footer])
        .class(container::Variant::Canvas)
        .width(Fill)
        .height(Fill)
}

pub(crate) fn workspace(gallery: &Gallery) -> impl Widget<Message> + '_ {
    container(column![
        toolbar(gallery),
        rule::horizontal(1).class(rule::Variant::Subtle),
        scrollable(sections::view(gallery))
    ])
    .class(container::Variant::Surface)
    .width(Fill)
    .height(Fill)
}

pub(crate) fn toolbar(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let theme_picker = dropdown::select(
        gallery.theme_choice,
        ThemeChoice::ALL,
        |choice| choice.label(),
        Message::SelectTheme,
    )
    .width(150.0)
    .menu_width(dropdown::MenuWidth::MatchTrigger);

    let rounding_picker = dropdown::select(
        gallery.rounding,
        Rounding::ALL,
        |rounding| rounding.label(),
        Message::SelectRounding,
    )
    .width(150.0)
    .menu_width(dropdown::MenuWidth::MatchTrigger);

    container(
        row![
            column![
                text(gallery.section.label())
                    .size(text::Size::Headline)
                    .class(text::Variant::Primary),
                text(&gallery.theme.definition().metadata.name).class(text::Variant::Muted),
            ]
            .spacing(3),
            Space::new().width(Fill),
            labeled("Rounding", rounding_picker).reserve_message(false),
            labeled("Theme", theme_picker).reserve_message(false),
        ]
        .spacing(spacing::SM)
        .align_y(Alignment::End),
    )
    .class(container::Variant::Raised)
    .padding([14, 20])
    .width(Fill)
}

pub(crate) const PANEL_PADDING: iced::Padding = iced::Padding {
    top: 24.0,
    right: 28.0,
    bottom: 24.0,
    left: 28.0,
};

/// Stacks full-width bands, divided by rules.
pub(crate) fn page<'a, W: Widget<Message> + 'a>(
    bands: impl IntoIterator<Item = W>,
) -> impl Widget<Message> + 'a {
    let mut page = Column::new().width(Fill);
    for (index, band) in bands.into_iter().enumerate() {
        if index > 0 {
            page = page.push(rule::horizontal(1).class(rule::Variant::Subtle).boxed());
        }
        page = page.push(band.boxed());
    }
    page
}

/// Places items side by side, divided by rules.
pub(crate) fn divided<'a, W: Widget<Message> + 'a>(
    items: impl IntoIterator<Item = W>,
) -> Row<Element<'a, Message>> {
    let mut row = Row::new();
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            row = row.push(rule::vertical(1).class(rule::Variant::Subtle).boxed());
        }
        row = row.push(item.boxed());
    }
    // Rules fill the height, which would otherwise make the row fill it too.
    row.height(Length::Shrink)
}

pub(crate) fn band<'a, W: Widget<Message> + 'a>(
    panels: impl IntoIterator<Item = W>,
) -> impl Widget<Message> + 'a {
    divided(panels).width(Fill)
}

pub(crate) fn panel<'a, W>(content: W) -> container::Container<'a, W> {
    container(content).padding(PANEL_PADDING).width(Fill)
}

pub(crate) fn matrix_label(label: &'static str) -> impl Widget<Message> + 'static {
    container(
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted),
    )
    .width(Fill)
    .center_x(Length::Fill)
}

pub(crate) fn palette_heading(
    title: &'static str,
    detail: &'static str,
) -> impl Widget<Message> + 'static {
    row![
        text(title)
            .size(text::Size::Label)
            .class(text::Variant::Decorative),
        rule::horizontal(1).class(rule::Variant::Subtle),
        text(detail)
            .size(text::Size::Label)
            .class(text::Variant::Muted),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

pub(crate) fn section_heading(
    eyebrow: &'static str,
    title: &'static str,
    detail: Option<&'static str>,
) -> impl Widget<Message> + 'static {
    column![
        text(eyebrow)
            .size(text::Size::Label)
            .class(text::Variant::Decorative),
        text(title)
            .size(text::Size::Headline)
            .class(text::Variant::Primary),
        detail.map(|detail| text(detail).class(text::Variant::Secondary)),
    ]
    .spacing(5)
}
