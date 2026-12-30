use crate::gallery::{CHIP_FILTERS, Gallery, INITIAL_CHIP_TAGS};
use crate::message::Message;
use crate::shared::{Environment, PreviewTab};
use crate::ui::{COLOR_MODE_ICON, band, page, panel, section_heading};
use iced::Length::Fill;
use iced::{Alignment, Length};
use moonveil::Widget;
use moonveil::widget::text::TextExt as _;
use moonveil::widget::{
    Column, Row, Space, button, checkbox, chip, container, progress, radio, rule,
    segmented_control, slider, svg, tab_bar, text, toggle,
};
use moonveil::widget::{column, row};
use moonveil::{icon, spacing, token::Intent};

pub(super) fn selection(gallery: &Gallery) -> impl Widget<Message> + '_ {
    page([
        panel(section_heading(
            "CONTROL CATALOGS",
            "Controls and selection",
            None,
        ))
        .boxed(),
        band([live_selection(gallery).boxed(), svg_specimens().boxed()]).boxed(),
        chip_specimens(gallery).boxed(),
        segmented_control_specimens(gallery).boxed(),
        tab_bar_specimens(gallery).boxed(),
        band([
            checkbox_matrix().boxed(),
            radio_matrix().boxed(),
            toggle_matrix().boxed(),
        ])
        .boxed(),
        slider_specimens(gallery).boxed(),
    ])
}

fn chip_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let filter_row = |with_checkmark: bool| {
        CHIP_FILTERS
            .iter()
            .fold(Row::new().spacing(spacing::XS), |row, &filter| {
                let is_selected = gallery.selected_filters.contains(&filter);
                row.push(
                    chip(filter)
                        .selected(is_selected)
                        .checkmark(with_checkmark)
                        .on_press(Message::ToggleChipFilter(filter)),
                )
            })
            .wrap()
    };

    let filter_chips = filter_row(false);
    let checkmark_filter_chips = filter_row(true);

    let tag_chips: moonveil::Element<'_, Message> = if gallery.active_tags.is_empty() {
        text("All tags removed")
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .boxed()
    } else {
        gallery
            .active_tags
            .iter()
            .fold(Row::new().spacing(spacing::XS), |row, &tag| {
                let variant = match tag {
                    "v2.4" => chip::Variant::Semantic {
                        intent: Intent::Accent,
                        style: chip::SemanticStyle::Soft,
                    },
                    "auto-rollback" => chip::Variant::Semantic {
                        intent: Intent::Success,
                        style: chip::SemanticStyle::Outline,
                    },
                    _ => chip::Variant::Outline,
                };
                row.push(
                    chip(tag)
                        .class(variant)
                        .shape(chip::Shape::Rounded)
                        .on_remove(Message::RemoveChipTag(tag)),
                )
            })
            .wrap()
            .boxed()
    };

    let tags_header = row![
        text("Removable tags")
            .size(text::Size::Label)
            .class(text::Variant::Muted),
        Space::new().width(Fill),
    ]
    .extend(
        (gallery.active_tags.len() < INITIAL_CHIP_TAGS.len()).then(|| {
            button::small("Restore")
                .class(button::Variant::Ghost)
                .on_press(Message::ResetChipTags)
                .boxed()
        }),
    )
    .align_y(Alignment::Center);

    let live_panel = panel(
        column![
            text("Interactive chips")
                .size(text::Size::Title.sm())
                .class(text::Variant::Primary),
            column![
                text("Filter toggles (default)")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                filter_chips,
            ]
            .spacing(spacing::XS),
            column![
                text("Filter toggles (with checkmark)")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                checkmark_filter_chips,
            ]
            .spacing(spacing::XS),
            rule::horizontal(1).class(rule::Variant::Subtle),
            column![tags_header, tag_chips].spacing(spacing::XS),
            rule::horizontal(1).class(rule::Variant::Subtle),
            column![
                text("Sizes, icons & states")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                row![
                    chip("Small")
                        .size(chip::Size::Small)
                        .on_press(Message::Action),
                    chip("With icon")
                        .icon(icon::info())
                        .on_press(Message::Action),
                    chip("Syncing")
                        .leading(
                            progress()
                                .shape(progress::Shape::Arc)
                                .size(progress::Size::Small)
                                .class(progress::Variant::Inherited),
                        )
                        .on_press(Message::Action),
                    chip("Large")
                        .size(chip::Size::Large)
                        .class(chip::Variant::Semantic {
                            intent: Intent::Warning,
                            style: chip::SemanticStyle::Soft,
                        })
                        .on_press(Message::Action),
                    chip("Disabled").disabled(true).on_press(Message::Action),
                ]
                .spacing(spacing::XS)
                .align_y(Alignment::Center)
                .wrap(),
            ]
            .spacing(spacing::XS),
        ]
        .spacing(spacing::MD),
    )
    .width(Length::FillPortion(3));

    band([live_panel.boxed(), chip_matrix().boxed()])
}

fn chip_matrix() -> impl Widget<Message> + 'static {
    panel(
        column![
            text("Chip")
                .size(text::Size::Title.sm())
                .class(text::Variant::Primary),
            state_header("STATE", "OFF", "ON"),
            chip_state_row("Active", chip::Status::Active { is_selected: false }),
            chip_state_row("Hovered", chip::Status::Hovered { is_selected: false }),
            chip_state_row("Pressed", chip::Status::Pressed { is_selected: false }),
            chip_state_row("Disabled", chip::Status::Disabled { is_selected: false }),
        ]
        .spacing(spacing::SM),
    )
    .width(Length::FillPortion(2))
}

fn chip_state_row(label: &'static str, status: chip::Status) -> impl Widget<Message> + 'static {
    let selected_status = match status {
        chip::Status::Active { .. } => chip::Status::Active { is_selected: true },
        chip::Status::Hovered { .. } => chip::Status::Hovered { is_selected: true },
        chip::Status::Pressed { .. } => chip::Status::Pressed { is_selected: true },
        chip::Status::Disabled { .. } => chip::Status::Disabled { is_selected: true },
    };

    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        state_cell(forced_chip("Filter", false, status)),
        state_cell(forced_chip("Filter", true, selected_status)),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_chip(
    label: &'static str,
    is_selected: bool,
    status: chip::Status,
) -> impl Widget<Message> + 'static {
    chip(label)
        .selected(is_selected)
        .checkmark(true)
        .size(chip::Size::Small)
        .style(move |theme, _| {
            chip::appearance(theme, status, chip::Variant::Neutral, chip::Shape::Pill)
        })
}

fn segmented_control_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let ranges = ["Day", "Week", "Month"];

    let variants_row = row![
        column![
            text("Track (default)")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            segmented_control(ranges, Some(gallery.time_range), Message::SelectTimeRange)
                .width(segmented_control::Width::Equal),
        ]
        .spacing(spacing::XS),
        column![
            text("Accent")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            segmented_control(ranges, Some(gallery.time_range), Message::SelectTimeRange)
                .class(segmented_control::Variant::Accent)
                .width(segmented_control::Width::Equal),
        ]
        .spacing(spacing::XS),
        column![
            text("Outline")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            segmented_control(ranges, Some(gallery.time_range), Message::SelectTimeRange)
                .class(segmented_control::Variant::Outline)
                .width(segmented_control::Width::Equal),
        ]
        .spacing(spacing::XS),
    ]
    .spacing(spacing::LG)
    .wrap();

    let modes = [
        segmented_control::Segment::new("List", "List").icon(icon::check()),
        segmented_control::Segment::new("Grid", "Syncing").leading(
            progress()
                .shape(progress::Shape::Arc)
                .size(progress::Size::Small)
                .class(progress::Variant::Inherited),
        ),
        segmented_control::Segment::new("Board", "Board").disabled(true),
    ];

    let sizing_row = row![
        column![
            text("Small · Pill · Fit")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            segmented_control(modes, Some(gallery.view_mode), Message::SelectViewMode)
                .size(segmented_control::Size::Small)
                .shape(segmented_control::Shape::Pill),
        ]
        .spacing(spacing::XS),
        column![
            text("Large · Disabled")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
            segmented_control(ranges, Some(gallery.time_range), Message::SelectTimeRange)
                .size(segmented_control::Size::Large)
                .disabled(true),
        ]
        .spacing(spacing::XS),
    ]
    .spacing(spacing::LG)
    .wrap();

    panel(
        column![
            text("Segmented controls")
                .size(text::Size::Title.sm())
                .class(text::Variant::Primary),
            variants_row,
            rule::horizontal(1).class(rule::Variant::Subtle),
            sizing_row,
            rule::horizontal(1).class(rule::Variant::Subtle),
            column![
                text("Fill width")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                segmented_control(ranges, Some(gallery.time_range), Message::SelectTimeRange)
                    .width(segmented_control::Width::Fill),
            ]
            .spacing(spacing::XS),
        ]
        .spacing(spacing::MD),
    )
}

fn tab_bar_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    panel(
        row![
            column![
                text("Full underline")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                tab_bar(
                    PreviewTab::ALL,
                    Some(gallery.preview_tab),
                    Message::SelectPreviewTab,
                )
                .class(tab_bar::Variant::FullUnderline),
            ]
            .spacing(spacing::SM)
            .width(Fill),
            column![
                text("Active underline")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                tab_bar(
                    PreviewTab::ALL,
                    Some(gallery.preview_tab),
                    Message::SelectPreviewTab,
                )
                .class(tab_bar::Variant::ActiveUnderline),
            ]
            .spacing(spacing::SM)
            .width(Fill),
            column![
                text("Rounded")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted),
                tab_bar(
                    PreviewTab::ALL,
                    Some(gallery.preview_tab),
                    Message::SelectPreviewTab,
                )
                .class(tab_bar::Variant::Rounded),
            ]
            .spacing(spacing::SM)
            .width(Fill),
        ]
        .spacing(spacing::LG),
    )
}

fn live_selection(gallery: &Gallery) -> impl Widget<Message> + '_ {
    let environments =
        Environment::ALL
            .iter()
            .fold(Column::new().spacing(spacing::SM), |col, environment| {
                col.push(
                    radio(
                        environment.label(),
                        *environment,
                        Some(gallery.environment),
                        Message::SelectEnvironment,
                    )
                    .class(radio::Variant::Standard)
                    .text_size(text::Size::Label),
                )
            });

    panel(
        row![
            column![
                text("Release options").class(text::Variant::Primary),
                checkbox(gallery.include_prereleases)
                    .label("Include prerelease builds")
                    .on_toggle(Message::IncludePrereleases)
                    .class(checkbox::Variant::Standard)
                    .text_size(text::Size::Label),
                checkbox(gallery.accepted_terms)
                    .label("Acknowledge production impact")
                    .on_toggle(Message::AcceptTerms)
                    .class(checkbox::Variant::Invalid)
                    .text_size(text::Size::Label),
                text("Required before production deploys")
                    .size(text::Size::Label)
                    .class(text::Variant::Semantic(Intent::Danger)),
            ]
            .spacing(spacing::SM)
            .width(Fill),
            column![
                text("Environment").class(text::Variant::Primary),
                environments,
            ]
            .spacing(spacing::SM)
            .width(Fill),
            column![
                text("Automation").class(text::Variant::Primary),
                toggle(gallery.auto_retry)
                    .label("Retry failed checks")
                    .on_toggle(Message::AutoRetry)
                    .class(toggle::Variant::Standard)
                    .text_size(text::Size::Label),
                toggle(gallery.incident_alerts)
                    .label("Alert on failed deploys")
                    .on_toggle(Message::IncidentAlerts)
                    .class(toggle::Variant::Semantic(Intent::Danger))
                    .text_size(text::Size::Label),
            ]
            .spacing(spacing::SM)
            .width(Fill),
        ]
        .spacing(spacing::LG),
    )
    .width(Length::FillPortion(3))
}

fn svg_specimens() -> impl Widget<Message> + 'static {
    panel(
        column![
            text("SVG color modes").class(text::Variant::Primary),
            row![
                live_icon("Primary", svg::Variant::Primary),
                live_icon("Muted", svg::Variant::Muted),
                live_icon("Danger", svg::Variant::Semantic(Intent::Danger)),
                live_icon("Original", svg::Variant::Original),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
            rule::horizontal(1).class(rule::Variant::Subtle),
            row![
                text("FORCED")
                    .size(text::Size::Label)
                    .class(text::Variant::Muted)
                    .width(52),
                forced_icon("Idle", svg::Variant::Secondary, svg::Status::Idle),
                forced_icon("Hover", svg::Variant::Secondary, svg::Status::Hovered,),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(spacing::MD),
    )
    .width(Length::FillPortion(2))
}

fn live_icon(label: &'static str, variant: svg::Variant) -> impl Widget<Message> + 'static {
    column![
        svg(svg::Handle::from_memory(COLOR_MODE_ICON))
            .class(variant)
            .width(32)
            .height(32),
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted),
    ]
    .spacing(5)
    .align_x(Alignment::Center)
}

fn forced_icon(
    label: &'static str,
    variant: svg::Variant,
    status: svg::Status,
) -> impl Widget<Message> + 'static {
    row![
        svg(svg::Handle::from_memory(COLOR_MODE_ICON))
            .style(move |theme, _| svg::appearance(theme, status, variant))
            .width(20)
            .height(20),
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Secondary),
    ]
    .spacing(5)
    .align_y(Alignment::Center)
}

fn checkbox_matrix() -> impl Widget<Message> + 'static {
    state_matrix(
        "Checkbox",
        column![
            state_header("STATE", "OFF", "ON"),
            checkbox_state_row("Active", checkbox::Status::Active { is_checked: false }),
            checkbox_state_row("Hovered", checkbox::Status::Hovered { is_checked: false }),
            checkbox_state_row("Disabled", checkbox::Status::Disabled { is_checked: false }),
        ]
        .spacing(spacing::SM),
    )
}

fn checkbox_state_row(
    label: &'static str,
    status: checkbox::Status,
) -> impl Widget<Message> + 'static {
    let checked_status = match status {
        checkbox::Status::Active { .. } => checkbox::Status::Active { is_checked: true },
        checkbox::Status::Hovered { .. } => checkbox::Status::Hovered { is_checked: true },
        checkbox::Status::Disabled { .. } => checkbox::Status::Disabled { is_checked: true },
    };

    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        state_cell(forced_checkbox(false, status)),
        state_cell(forced_checkbox(true, checked_status)),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_checkbox(is_checked: bool, status: checkbox::Status) -> impl Widget<Message> + 'static {
    checkbox(is_checked)
        .style(move |theme, _| checkbox::appearance(theme, status, checkbox::Variant::Standard))
        .size(16)
}

fn radio_matrix() -> impl Widget<Message> + 'static {
    state_matrix(
        "Radio",
        column![
            state_header("STATE", "OFF", "ON"),
            radio_state_row("Active", radio::Status::Active { is_selected: false }),
            radio_state_row("Hovered", radio::Status::Hovered { is_selected: false }),
            text("No disabled or focus status")
                .size(text::Size::Label)
                .class(text::Variant::Muted),
        ]
        .spacing(spacing::SM),
    )
}

fn radio_state_row(label: &'static str, status: radio::Status) -> impl Widget<Message> + 'static {
    let selected_status = match status {
        radio::Status::Active { .. } => radio::Status::Active { is_selected: true },
        radio::Status::Hovered { .. } => radio::Status::Hovered { is_selected: true },
    };

    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        state_cell(forced_radio(false, status)),
        state_cell(forced_radio(true, selected_status)),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_radio(is_selected: bool, status: radio::Status) -> impl Widget<Message> + 'static {
    radio("", true, is_selected.then_some(true), |_| Message::Action)
        .style(move |theme, _| radio::appearance(theme, status, radio::Variant::Standard))
        .size(16)
}

fn toggle_matrix() -> impl Widget<Message> + 'static {
    state_matrix(
        "Toggle",
        column![
            state_header("STATE", "OFF", "ON"),
            toggle_state_row("Active", toggle::Status::Active { is_toggled: false }),
            toggle_state_row("Hovered", toggle::Status::Hovered { is_toggled: false }),
            toggle_state_row("Pressed", toggle::Status::Pressed { is_toggled: false }),
            toggle_state_row("Disabled", toggle::Status::Disabled { is_toggled: false }),
            rule::horizontal(1).class(rule::Variant::Subtle),
            text("SIZES")
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted),
            toggle_size_row("Compact", toggle::size::COMPACT),
            toggle_size_row("Default", toggle::size::DEFAULT),
            toggle_size_row("Large", toggle::size::LARGE),
        ]
        .spacing(spacing::SM),
    )
}

fn toggle_size_row(label: &'static str, size: f32) -> impl Widget<Message> + 'static {
    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        toggle(true).on_toggle(|_| Message::Action).size(size),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn toggle_state_row(label: &'static str, status: toggle::Status) -> impl Widget<Message> + 'static {
    let toggled_status = match status {
        toggle::Status::Active { .. } => toggle::Status::Active { is_toggled: true },
        toggle::Status::Hovered { .. } => toggle::Status::Hovered { is_toggled: true },
        toggle::Status::Pressed { .. } => toggle::Status::Pressed { is_toggled: true },
        toggle::Status::Disabled { .. } => toggle::Status::Disabled { is_toggled: true },
    };

    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        state_cell(forced_toggle(false, status)),
        state_cell(forced_toggle(true, toggled_status)),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_toggle(is_toggled: bool, status: toggle::Status) -> impl Widget<Message> + 'static {
    toggle(is_toggled)
        .style(move |theme, _| toggle::appearance(theme, status, toggle::Variant::Standard))
}

fn state_header(
    state: &'static str,
    off: &'static str,
    on: &'static str,
) -> impl Widget<Message> + 'static {
    row![
        text(state)
            .size(text::Size::Label.sm())
            .class(text::Variant::Muted)
            .width(58),
        state_cell(
            text(off)
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted)
        ),
        state_cell(
            text(on)
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted)
        ),
    ]
    .spacing(spacing::SM)
}

fn state_cell(content: impl Widget<Message> + 'static) -> impl Widget<Message> + 'static {
    container(content).width(Fill).center_x(Length::Fill)
}

fn state_matrix(
    title: &'static str,
    content: impl Widget<Message> + 'static,
) -> impl Widget<Message> + 'static {
    panel(
        column![
            text(title)
                .size(text::Size::Title.sm())
                .class(text::Variant::Primary),
            content.boxed()
        ]
        .spacing(10),
    )
}

fn slider_specimens(gallery: &Gallery) -> impl Widget<Message> + '_ {
    band([
        panel(
            column![
                text("Live range controls")
                    .size(text::Size::Title.sm())
                    .class(text::Variant::Primary),
                slider_control(
                    "Canvas zoom",
                    50.0..=200.0,
                    gallery.zoom,
                    "%",
                    slider::Variant::Standard,
                    Message::ZoomChanged,
                ),
                slider_control(
                    "Alert threshold",
                    0.0..=100.0,
                    gallery.alert_threshold,
                    "%",
                    slider::Variant::Semantic(Intent::Warning),
                    Message::AlertThresholdChanged,
                ),
            ]
            .spacing(spacing::MD),
        )
        .width(Length::FillPortion(2))
        .boxed(),
        panel(
            column![
                text("Explicit states")
                    .size(text::Size::Title.sm())
                    .class(text::Variant::Primary),
                slider_header(),
                slider_state_row("Active", slider::Status::Active),
                slider_state_row("Hovered", slider::Status::Hovered),
                slider_state_row("Dragged", slider::Status::Dragged),
                slider_state_row("Disabled", slider::Status::Disabled),
            ]
            .spacing(spacing::SM),
        )
        .width(Length::FillPortion(3))
        .boxed(),
    ])
}

fn slider_control<'a>(
    label: &'static str,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    suffix: &'static str,
    variant: slider::Variant,
    on_change: impl Fn(f32) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    column![
        row![
            text(label)
                .size(text::Size::Label)
                .class(text::Variant::Secondary),
            Space::new().width(Fill),
            text(format!("{value:.0}{suffix}"))
                .size(text::Size::Label)
                .class(text::Variant::Muted),
        ]
        .align_y(Alignment::Center),
        slider(range, value, on_change).class(variant).step(1.0),
    ]
    .spacing(5)
}

fn slider_header() -> impl Widget<Message> + 'static {
    row![
        text("STATE")
            .size(text::Size::Label.sm())
            .class(text::Variant::Muted)
            .width(58),
        state_cell(
            text("MIN")
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted)
        ),
        state_cell(
            text("MID")
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted)
        ),
        state_cell(
            text("MAX")
                .size(text::Size::Label.sm())
                .class(text::Variant::Muted)
        ),
    ]
    .spacing(spacing::SM)
}

fn slider_state_row(label: &'static str, status: slider::Status) -> impl Widget<Message> + 'static {
    row![
        text(label)
            .size(text::Size::Label)
            .class(text::Variant::Muted)
            .width(58),
        forced_slider(0.0, status),
        forced_slider(50.0, status),
        forced_slider(100.0, status),
    ]
    .spacing(spacing::SM)
    .align_y(Alignment::Center)
}

fn forced_slider(value: f32, status: slider::Status) -> impl Widget<Message> + 'static {
    slider(0.0..=100.0, value, |_| Message::Action)
        .style(move |theme, _| slider::appearance(theme, status, slider::Variant::Standard))
        .width(Fill)
}
