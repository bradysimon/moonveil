use crate::message::Message;
use crate::ui::{matrix_label, page, panel, section_heading};
use iced::Alignment::{self, Center};
use iced::Length::Fill;
use moonveil::Widget;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{button, container, link, text};
use moonveil::widget::{column, row};
use moonveil::{spacing, token::Intent};

pub(super) fn actions() -> impl Widget<Message> + 'static {
    page([
        panel(section_heading(
            "BUTTON CATALOG",
            "Actions and explicit states",
            None,
        ))
        .boxed(),
        panel(live_actions()).boxed(),
        panel(button_sizes()).boxed(),
        panel(links_showcase()).boxed(),
        panel(
            column![
                matrix_heading(),
                variant_row("Primary", button::Variant::Primary),
                variant_row("Secondary", button::Variant::Secondary),
                variant_row("Outline", button::Variant::Outline),
                variant_row("Ghost", button::Variant::Ghost),
                variant_row(
                    "Success solid",
                    button::Variant::Semantic {
                        intent: Intent::Success,
                        style: button::SemanticStyle::Solid,
                    },
                ),
                variant_row(
                    "Danger soft",
                    button::Variant::Semantic {
                        intent: Intent::Danger,
                        style: button::SemanticStyle::Soft,
                    },
                ),
                variant_row(
                    "Warning outline",
                    button::Variant::Semantic {
                        intent: Intent::Warning,
                        style: button::SemanticStyle::Outline,
                    },
                ),
            ]
            .spacing(spacing::SM),
        )
        .boxed(),
    ])
}

fn live_actions() -> impl Widget<Message> + 'static {
    container(
        column![
            row![
                button(text("Primary"))
                    .class(button::Variant::Primary)
                    .on_press(Message::Action),
                button(text("Secondary"))
                    .class(button::Variant::Secondary)
                    .on_press(Message::Action),
                button(text("Outline"))
                    .class(button::Variant::Outline)
                    .on_press(Message::Action),
                button(text("Ghost"))
                    .class(button::Variant::Ghost)
                    .on_press(Message::Action),
                button(text("Disabled")).class(button::Variant::Secondary),
            ]
            .spacing(spacing::SM)
            .align_y(Alignment::Center),
            row![
                button(text("Success (solid)"))
                    .class(button::Variant::Semantic {
                        intent: Intent::Success,
                        style: button::SemanticStyle::Solid,
                    })
                    .on_press(Message::Action),
                button(text("Danger (soft)"))
                    .class(button::Variant::Semantic {
                        intent: Intent::Danger,
                        style: button::SemanticStyle::Soft,
                    })
                    .on_press(Message::Action),
                button(text("Warning (outline)"))
                    .class(button::Variant::Semantic {
                        intent: Intent::Warning,
                        style: button::SemanticStyle::Outline,
                    })
                    .on_press(Message::Action),
            ]
            .spacing(spacing::SM)
            .align_y(Alignment::Center),
        ]
        .spacing(spacing::SM),
    )
    .class(container::Variant::Transparent)
    .width(Fill)
}

fn button_sizes() -> impl Widget<Message> + 'static {
    column![
        text("BUTTON SIZES")
            .size(text::Size::Label)
            .class(text::Variant::Decorative),
        row![
            button::small("Small").on_press(Message::Action),
            button(text("Medium").size(text::Size::Body)).on_press(Message::Action),
            button::large("Large").on_press(Message::Action),
        ]
        .spacing(spacing::SM)
        .align_y(Center),
    ]
    .spacing(spacing::SM)
}

fn links_showcase() -> impl Widget<Message> + 'static {
    column![
        text("LINKS")
            .size(text::Size::Label)
            .class(text::Variant::Decorative),
        row![
            link(text("Accent link"))
                .on_press(Message::OpenLink("https://moonveil.dev/docs".into())),
            link(text("Primary"))
                .class(link::Variant::Primary)
                .on_press(Message::OpenLink("https://moonveil.dev/primary".into())),
            link(text("Secondary"))
                .class(link::Variant::Secondary)
                .on_press(Message::OpenLink("https://moonveil.dev/secondary".into())),
            link(text("Muted"))
                .class(link::Variant::Muted)
                .on_press(Message::OpenLink("https://moonveil.dev/muted".into())),
            link(text("Danger"))
                .class(link::Variant::Semantic(Intent::Danger))
                .on_press(Message::OpenLink("https://moonveil.dev/danger".into())),
            link(text("Disabled"))
                .on_press(Message::Action)
                .disabled(true),
        ]
        .spacing(spacing::MD)
        .align_y(Center)
        .wrap(),
        row![
            link::external(
                text("Moonveil on GitHub"),
                "https://github.com/bradysimon/moonveil",
            ),
            link(text("Always underlined"))
                .underline(link::Underline::Always)
                .on_press(Message::OpenLink("https://moonveil.dev/underlined".into())),
            link(text("No underline"))
                .underline(link::Underline::None)
                .on_press(Message::OpenLink("https://moonveil.dev/plain".into())),
            link(text("Ghost pill"))
                .class(link::Variant::Ghost)
                .underline(link::Underline::None)
                .padding([4, 8])
                .on_press(Message::OpenLink("https://moonveil.dev/ghost".into())),
        ]
        .spacing(spacing::MD)
        .align_y(Center)
        .wrap(),
    ]
    .spacing(spacing::SM)
}

fn matrix_heading() -> impl Widget<Message> + 'static {
    row![
        text("VARIANT")
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(108),
        matrix_label("ACTIVE"),
        matrix_label("HOVERED"),
        matrix_label("PRESSED"),
        matrix_label("DISABLED"),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn variant_row(label: &'static str, variant: button::Variant) -> impl Widget<Message> + 'static {
    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Secondary)
            .width(108),
        forced_button("Active", variant, button::Status::Active),
        forced_button("Hovered", variant, button::Status::Hovered),
        forced_button("Pressed", variant, button::Status::Pressed),
        forced_button("Disabled", variant, button::Status::Disabled),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_button(
    label: &'static str,
    variant: button::Variant,
    status: button::Status,
) -> impl Widget<Message> + 'static {
    button(text(label).size(text::Size::Label))
        .style(move |theme, _runtime_status| button::appearance(theme, status, variant))
        .padding([6, 10])
        .width(Fill)
}
