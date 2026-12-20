use crate::gallery::Gallery;
use crate::message::Message;
use crate::shared::{Environment, Field, Region};
use crate::ui::{page, panel, section_heading};
use iced::Alignment;
use iced::Length::Fill;
use moonveil::Widget;
use moonveil::spacing;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{Labeled, Space, button, column, dropdown, labeled, row, text, text_input};

pub(super) fn fields(gallery: &Gallery) -> impl Widget<Message> + '_ {
    page([
        panel(
            row![
                section_heading("FIELD CATALOGS", "Structured input", None),
                Space::new().width(Fill),
                button(text("Reset form"))
                    .class(button::Variant::Outline)
                    .on_press_maybe(
                        gallery
                            .has_modified_fields()
                            .then_some(Message::ResetFields)
                    ),
            ]
            .align_y(Alignment::End),
        )
        .boxed(),
        request_form(gallery).boxed(),
    ])
}

fn request_form(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        column![
            text("Request details").class(text::Variant::Primary),
            row![text_fields(gallery), select_fields(gallery)].spacing(spacing::XL),
        ]
        .spacing(spacing::MD),
    )
}

fn text_fields(gallery: &Gallery) -> impl Widget<Message> + '_ {
    column![
        labeled_input(
            "Request name",
            "Name this request",
            &gallery.request_name,
            Field::RequestName,
            text_input::Variant::Standard,
        )
        .required(true)
        .trailing(
            text(format!("{} / 60", gallery.request_name.chars().count()))
                .size(text::Size::Label)
                .class(text::Variant::Muted),
        ),
        labeled_input(
            "Search",
            "Filter headers and variables",
            &gallery.search_query,
            Field::Search,
            text_input::Variant::Subtle,
        ),
        labeled_input(
            "Callback URL",
            "https://example.com/hook",
            &gallery.endpoint,
            Field::Endpoint,
            text_input::Variant::Invalid,
        )
        .required(true)
        .error("Enter an HTTPS callback URL"),
        labeled_input(
            "Environment value",
            "KEY=value",
            &gallery.code_value,
            Field::CodeValue,
            text_input::Variant::Code,
        ),
    ]
    .spacing(spacing::SM)
    .width(Fill)
}

fn select_fields(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let environment = dropdown::select(
        gallery.request_environment,
        Environment::ALL,
        |environment| environment.label(),
        Message::SelectRequestEnvironment,
    )
    .width(Fill)
    .menu_width(dropdown::MenuWidth::MatchTrigger)
    .padding([spacing::SM, 10.0]);

    let region = dropdown::select_maybe(
        gallery.region,
        "Select a region",
        Region::ALL,
        |region| region.label(),
        Message::SelectRegion,
    )
    .width(Fill)
    .menu_width(dropdown::MenuWidth::MatchTrigger)
    .padding([spacing::SM, 10.0]);

    let fallback_region = dropdown::select_maybe(
        gallery.fallback_region,
        "None configured",
        Region::ALL,
        |region| region.label(),
        Message::SelectFallbackRegion,
    )
    .width(Fill)
    .menu_width(dropdown::MenuWidth::MatchTrigger)
    .padding([spacing::SM, 10.0])
    .disabled(gallery.region.is_none());

    column![
        labeled("Environment", environment)
            .required(true)
            .hint("Always selected via dropdown::select"),
        labeled("Primary region", region).hint("Optional selection via dropdown::select_maybe"),
        labeled("Fallback region", fallback_region).hint(if gallery.region.is_none() {
            "Choose a primary region to enable"
        } else {
            "Optional failover region via dropdown::select_maybe"
        }),
    ]
    .spacing(spacing::SM)
    .width(Fill)
}

fn labeled_input<'a>(
    label: &'static str,
    placeholder: &'static str,
    value: &'a str,
    field: Field,
    variant: text_input::Variant,
) -> Labeled<'a, Message> {
    labeled(
        label,
        text_input(placeholder, value)
            .on_input(move |value| Message::EditField(field, value))
            .class(variant)
            .padding([spacing::SM, 10.0]),
    )
}
