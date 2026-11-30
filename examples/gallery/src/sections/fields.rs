use crate::gallery::Gallery;
use crate::message::Message;
use crate::shared::Field;
use crate::ui::{band, page, panel, section_heading};
use iced::Length;
use moonveil::Widget;
use moonveil::spacing;
use moonveil::widget::column;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{Labeled, labeled, text, text_editor, text_input};

pub(super) fn fields(gallery: &Gallery) -> impl Widget<Message> + '_ {
    page([
        panel(section_heading("FIELD CATALOGS", "Structured input", None)).boxed(),
        band([live_fields(gallery).boxed(), live_editor(gallery).boxed()]).boxed(),
    ])
}

fn live_fields(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        column![
            text("Request details").class(text::Variant::Primary),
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
        .spacing(spacing::SM),
    )
    .width(Length::FillPortion(3))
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

fn live_editor(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        column![
            text("Deployment notes").class(text::Variant::Primary),
            text("Plain text editor with code-oriented field treatment")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            text_editor(&gallery.notes)
                .placeholder("Add rollout notes...")
                .on_action(Message::EditNotes)
                .class(text_editor::Variant::Code)
                .font(iced::Font::MONOSPACE)
                .height(172)
                .padding(spacing::MD),
            text(format!("{} lines", gallery.notes.line_count()))
                .size(text::Size::Label)
                .class(text::Variant::Muted),
        ]
        .spacing(9),
    )
    .width(Length::FillPortion(2))
}
