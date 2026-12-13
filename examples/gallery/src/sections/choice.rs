use crate::gallery::Gallery;
use crate::message::Message;
use crate::shared::Environment;
use crate::ui::{band, divided, page, panel, section_heading};
use iced::Length::Fill;
use iced::{Alignment, Length};
use moonveil::Widget;
use moonveil::spacing;
use moonveil::token::Intent;
use moonveil::widget::combo_box::ComboBoxExt as _;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{accordion, badge, combo_box, container, pick_list, scrollable, text};
use moonveil::widget::{column, row};

pub(super) fn choice(gallery: &Gallery) -> impl Widget<Message> + '_ {
    page([
        panel(section_heading(
            "CHOICE & NAVIGATION",
            "Menus, accordions, and bounded regions",
            None,
        ))
        .boxed(),
        band([
            pick_list_specimens(gallery).boxed(),
            pick_list_matrix().boxed(),
        ])
        .boxed(),
        combo_box_specimens(gallery).boxed(),
        accordion_specimens().boxed(),
        scrollable_specimens().boxed(),
    ])
}

fn pick_list_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        column![
            text("Live environment selector").class(text::Variant::Primary),
            pick_list(Some(gallery.environment), Environment::ALL, |environment| {
                environment.label().to_owned()
            },)
            .on_select(Message::SelectEnvironment)
            .class(pick_list::Variant::Standard)
            .width(Fill),
            pick_list(
                Option::<Environment>::None,
                Environment::ALL,
                |environment| environment.label().to_owned(),
            )
            .placeholder("Subtle placeholder")
            .on_select(Message::SelectEnvironment)
            .class(pick_list::Variant::Subtle)
            .width(Fill),
            pick_list(
                Option::<Environment>::None,
                Environment::ALL,
                |environment| environment.label().to_owned(),
            )
            .placeholder("Selection required")
            .on_select(Message::SelectEnvironment)
            .class(pick_list::Variant::Invalid)
            .width(Fill),
        ]
        .spacing(9),
    )
    .width(Length::FillPortion(2))
}

fn pick_list_matrix() -> impl Widget<Message> + 'static {
    panel(
        column![
            text("Explicit states")
                .size(text::Size::Title.sm())
                .class(text::Variant::Primary),
            pick_list_state("Active", pick_list::Status::Active),
            pick_list_state("Hovered", pick_list::Status::Hovered),
            pick_list_state("Opened", pick_list::Status::Opened { is_hovered: false },),
            pick_list_state(
                "Open + hover",
                pick_list::Status::Opened { is_hovered: true },
            ),
            pick_list_state("Disabled", pick_list::Status::Disabled),
        ]
        .spacing(spacing::SM),
    )
    .width(Length::FillPortion(3))
}

fn pick_list_state(
    label: &'static str,
    status: pick_list::Status,
) -> impl Widget<Message> + 'static {
    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(82),
        pick_list(
            Some(Environment::Staging),
            Environment::ALL,
            |environment| environment.label().to_owned(),
        )
        .on_select(Message::SelectEnvironment)
        .style(move |theme, _| {
            pick_list::appearance(theme, status, pick_list::Variant::Standard)
        })
        .width(Fill),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn combo_box_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        column![
            text("Searchable environment selector").class(text::Variant::Primary),
            row![
                combo_box(
                    &gallery.environments,
                    "Search environments",
                    Some(&gallery.environment),
                    Message::SelectEnvironment,
                )
                .class(combo_box::Variant::Standard),
                combo_box(
                    &gallery.environments,
                    "Subtle search",
                    None,
                    Message::SelectEnvironment,
                )
                .class(combo_box::Variant::Subtle),
                combo_box(
                    &gallery.environments,
                    "Selection required",
                    None,
                    Message::SelectEnvironment,
                )
                .class(combo_box::Variant::Invalid),
            ]
            .spacing(spacing::SM),
        ]
        .spacing(9),
    )
}

fn accordion_specimens() -> impl Widget<Message> + 'static {
    band([
        panel(
            column![
                text("Grouped (single open)")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                accordion([
                    accordion::item(
                        "Build pipeline",
                        text("Compiles workspace targets, runs unit tests, and caches build artifacts before publishing.")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    )
                    .subtitle("3 stages configured")
                    .trailing(
                        badge("Passing")
                            .class(badge::Variant::Semantic {
                                intent: Intent::Success,
                                style: badge::SemanticStyle::Soft,
                            })
                            .size(badge::Size::Small),
                    )
                    .default_expanded(true),
                    accordion::item(
                        "Rollout policy",
                        text("Gradually shifts 10%, 50%, and 100% of traffic while monitoring error budgets.")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    )
                    .subtitle("Canary deployment"),
                    accordion::item(
                        "Legacy webhooks",
                        text("Deprecated endpoints are frozen for this workspace.")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    )
                    .disabled(true),
                ])
                .class(accordion::Variant::Grouped),
            ]
            .spacing(spacing::SM),
        )
        .boxed(),
        panel(
            column![
                text("Separated (multiple open)")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                accordion([
                    accordion::item(
                        "Environment variables",
                        text("Scoped per environment with encrypted secrets injected at deploy time.")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    )
                    .default_expanded(true),
                    accordion::item(
                        "Health checks",
                        text("HTTP probes run every 15 seconds across all active regions.")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    ),
                ])
                .multiple(true)
                .class(accordion::Variant::Separated),
                row![
                    column![
                        text("Flush")
                            .size(text::Size::Label)
                            .class(text::Variant::Muted),
                        accordion([
                            accordion::item(
                                "Runtime logs",
                                text("Streams stdout and stderr from active instances.")
                                    .size(text::Size::Label)
                                    .class(text::Variant::Secondary),
                            ),
                            accordion::item(
                                "Audit trail",
                                text("Records configuration changes and approvals.")
                                    .size(text::Size::Label)
                                    .class(text::Variant::Secondary),
                            ),
                        ])
                        .class(accordion::Variant::Flush),
                    ]
                    .spacing(spacing::XS)
                    .width(Fill),
                    column![
                        text("Ghost")
                            .size(text::Size::Label)
                            .class(text::Variant::Muted),
                        accordion([
                            accordion::item(
                                "Shortcuts",
                                text("Press Cmd+K to jump between workspace views.")
                                    .size(text::Size::Label)
                                    .class(text::Variant::Secondary),
                            ),
                            accordion::item(
                                "Diagnostics",
                                text("Exports anonymized performance traces.")
                                    .size(text::Size::Label)
                                    .class(text::Variant::Secondary),
                            ),
                        ])
                        .class(accordion::Variant::Ghost),
                    ]
                    .spacing(spacing::XS)
                    .width(Fill),
                ]
                .spacing(spacing::MD),
            ]
            .spacing(spacing::SM),
        )
        .boxed(),
    ])
}

fn scrollable_specimens() -> impl Widget<Message> + 'static {
    band([
        scroll_panel(
            "Vertical",
            scrollable(
                column![
                    log_line("10:42:01", "Queued build"),
                    log_line("10:42:03", "Resolved dependencies"),
                    log_line("10:42:08", "Compiled workspace"),
                    log_line("10:42:10", "Ran policy checks"),
                    log_line("10:42:12", "Uploaded artifact"),
                    log_line("10:42:14", "Started rollout"),
                ]
                .spacing(7),
            )
            .class(scrollable::Variant::Standard)
            .height(104)
            .width(Fill),
        )
        .boxed(),
        scroll_panel(
            "Horizontal",
            scrollable(metrics([
                ("REQUESTS", "1,284"),
                ("ERRORS", "12"),
                ("LATENCY", "86 ms"),
                ("REGIONS", "4"),
            ]))
            .direction(scrollable::Direction::Horizontal(scrollable::scrollbar()))
            .class(scrollable::Variant::Subtle)
            .height(104)
            .width(Fill),
        )
        .boxed(),
        scroll_panel(
            "Both axes",
            scrollable(
                container(
                    column![
                        text("Deployment topology")
                            .size(text::Size::Label)
                            .class(text::Variant::Primary),
                        metrics([
                            ("US EAST", "Healthy"),
                            ("US WEST", "Healthy"),
                            ("EU WEST", "Rolling"),
                            ("AP SOUTH", "Queued"),
                        ]),
                    ]
                    .spacing(14),
                )
                .class(container::Variant::Canvas)
                .padding(14)
                .width(580)
                .height(170),
            )
            .direction(scrollable::Direction::Both {
                vertical: scrollable::scrollbar(),
                horizontal: scrollable::scrollbar(),
            })
            .class(scrollable::Variant::Standard)
            .height(104)
            .width(Fill),
        )
        .boxed(),
    ])
}

fn scroll_panel(
    title: &'static str,
    content: impl Widget<Message> + 'static,
) -> impl Widget<Message> + 'static {
    panel(
        column![
            text(title)
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            content,
        ]
        .spacing(spacing::SM),
    )
}

fn log_line(time: &'static str, event: &'static str) -> impl Widget<Message> + 'static {
    row![
        text(time)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        text(event)
            .size(text::Size::Label)
            .class(text::Variant::Secondary),
    ]
    .spacing(6)
}

fn metrics(items: [(&'static str, &'static str); 4]) -> impl Widget<Message> + 'static {
    divided(items.map(|(label, value)| {
        container(
            column![
                text(label)
                    .size(text::Size::Label.sm())
                    .class(text::Variant::Muted),
                text(value)
                    .size(text::Size::Label)
                    .class(text::Variant::Primary),
            ]
            .spacing(spacing::XS),
        )
        .padding([2.0, spacing::MD])
        .width(132)
        .boxed()
    }))
}
