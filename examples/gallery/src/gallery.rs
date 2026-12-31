use crate::message::Message;
use crate::section::Section;
use crate::sections;
use crate::shared::{DrawerKind, Environment, Field, PreviewTab, Region, Rounding, ThemeChoice};
use crate::ui;
use iced::Length::Fill;
use moonveil::widget::text::{self, TextExt as _, text};
use moonveil::widget::{
    button, column, combo_box, container, dialog, drawer, markdown, row, rule, snackbar, split,
    text_editor, toggle,
};
use moonveil::{Theme, Widget, spacing};

const DEFAULT_SIDEBAR_WIDTH: f32 = 230.0;
const INITIAL_REQUEST_NAME: &str = "Production deploy";
const INITIAL_ENDPOINT: &str = "ftp://invalid.example";
const INITIAL_CODE_VALUE: &str = "LOG_LEVEL=debug";
const INITIAL_REQUEST_ENVIRONMENT: Environment = Environment::Staging;
pub(super) const CHIP_FILTERS: [&str; 5] = ["API", "Web", "Workers", "Production", "Canary"];
pub(super) const INITIAL_CHIP_TAGS: [&str; 4] =
    ["v2.4", "region:us-east", "owner:platform", "auto-rollback"];

pub(super) struct Gallery {
    pub(super) theme: Theme,
    pub(super) theme_choice: ThemeChoice,
    pub(super) rounding: Rounding,
    pub(super) section: Section,
    pub(super) sidebar_width: f32,
    pub(super) include_prereleases: bool,
    pub(super) accepted_terms: bool,
    pub(super) environment: Environment,
    pub(super) environments: combo_box::State<Environment>,
    pub(super) preview_tab: PreviewTab,
    pub(super) time_range: &'static str,
    pub(super) view_mode: &'static str,
    pub(super) auto_retry: bool,
    pub(super) incident_alerts: bool,
    pub(super) release_notes_open: bool,
    pub(super) zoom: f32,
    pub(super) alert_threshold: f32,
    pub(super) format_bold: bool,
    pub(super) format_italic: bool,
    pub(super) format_underline: bool,
    pub(super) selected_filters: Vec<&'static str>,
    pub(super) active_tags: Vec<&'static str>,
    pub(super) request_name: String,
    pub(super) search_query: String,
    pub(super) endpoint: String,
    pub(super) code_value: String,
    pub(super) request_environment: Environment,
    pub(super) region: Option<Region>,
    pub(super) fallback_region: Option<Region>,
    pub(super) markdown_source: text_editor::Content,
    pub(super) markdown: markdown::Content,
    pub(super) snackbars: snackbar::State<Message>,
    pub(super) dialog: dialog::State,
    pub(super) drawer: drawer::State,
    pub(super) drawer_kind: DrawerKind,
}

impl Gallery {
    pub fn new() -> Self {
        Gallery {
            theme: ThemeChoice::Dark.resolve(Rounding::Standard),
            theme_choice: ThemeChoice::Dark,
            rounding: Rounding::Standard,
            sidebar_width: DEFAULT_SIDEBAR_WIDTH,
            section: Section::Overview,
            include_prereleases: true,
            accepted_terms: false,
            environment: Environment::Staging,
            environments: combo_box::State::new(Environment::ALL.to_vec()),
            preview_tab: PreviewTab::Overview,
            time_range: "Week",
            view_mode: "List",
            auto_retry: true,
            incident_alerts: true,
            release_notes_open: false,
            selected_filters: vec!["API", "Production"],
            active_tags: INITIAL_CHIP_TAGS.to_vec(),
            zoom: 100.0,
            alert_threshold: 80.0,
            format_bold: true,
            format_italic: false,
            format_underline: false,
            request_name: String::from(INITIAL_REQUEST_NAME),
            search_query: String::new(),
            endpoint: String::from(INITIAL_ENDPOINT),
            code_value: String::from(INITIAL_CODE_VALUE),
            request_environment: INITIAL_REQUEST_ENVIRONMENT,
            region: None,
            fallback_region: None,
            markdown_source: text_editor::Content::with_text(sections::markdown::MARKDOWN_SAMPLE),
            markdown: markdown::Content::parse(sections::markdown::MARKDOWN_SAMPLE),
            snackbars: snackbar::State::default(),
            dialog: dialog::State::default(),
            drawer: drawer::State::default(),
            drawer_kind: DrawerKind::Inspector,
        }
    }

    pub(super) fn has_modified_fields(&self) -> bool {
        self.request_name != INITIAL_REQUEST_NAME
            || !self.search_query.is_empty()
            || self.endpoint != INITIAL_ENDPOINT
            || self.code_value != INITIAL_CODE_VALUE
            || self.request_environment != INITIAL_REQUEST_ENVIRONMENT
            || self.region.is_some()
            || self.fallback_region.is_some()
    }

    fn reset_fields(&mut self) {
        self.request_name = String::from(INITIAL_REQUEST_NAME);
        self.search_query.clear();
        self.endpoint = String::from(INITIAL_ENDPOINT);
        self.code_value = String::from(INITIAL_CODE_VALUE);
        self.request_environment = INITIAL_REQUEST_ENVIRONMENT;
        self.region = None;
        self.fallback_region = None;
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    pub fn update(gallery: &mut Gallery, message: Message) {
        match message {
            #[cfg(target_arch = "wasm32")]
            Message::WindowOpened => {
                if let Some(startup) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| document.get_element_by_id("gallery-startup"))
                {
                    startup.remove();
                }
            }
            Message::SelectTheme(choice) => {
                gallery.theme = choice.resolve(gallery.rounding);
                gallery.theme_choice = choice;
            }
            Message::SelectRounding(rounding) => {
                gallery.theme = gallery.theme_choice.resolve(rounding);
                gallery.rounding = rounding;
            }
            Message::ResizeSidebar(width) => gallery.sidebar_width = width,
            Message::SelectSection(section) => gallery.section = section,
            Message::Action => {}
            Message::ShowSnackbar(variant) => {
                gallery.snackbars.push(
                    snackbar::Entry::new("Deployment update")
                        .description("The preview deployment is ready for review.")
                        .variant(variant)
                        .action("View log", Message::Action),
                );
            }
            Message::Snackbar(message) => {
                _ = gallery.snackbars.update(message);
            }
            Message::OpenDialog => gallery.dialog.open(),
            Message::Dialog(message) => {
                _ = gallery.dialog.update(message);
            }
            Message::OpenDrawer(kind) => {
                gallery.drawer_kind = kind;
                gallery.drawer.open();
            }
            Message::Drawer(message) => {
                _ = gallery.drawer.update(message);
            }
            Message::ConfirmDeployment => {
                gallery.dialog.close();
            }
            Message::IncludePrereleases(value) => gallery.include_prereleases = value,
            Message::AcceptTerms(value) => gallery.accepted_terms = value,
            Message::SelectEnvironment(environment) => gallery.environment = environment,
            Message::SelectRequestEnvironment(environment) => {
                gallery.request_environment = environment;
            }
            Message::SelectRegion(region) => gallery.region = Some(region),
            Message::SelectFallbackRegion(region) => gallery.fallback_region = Some(region),
            Message::SelectTimeRange(range) => gallery.time_range = range,
            Message::SelectViewMode(mode) => gallery.view_mode = mode,
            Message::ResetFields => gallery.reset_fields(),
            Message::SelectPreviewTab(tab) => gallery.preview_tab = tab,
            Message::AutoRetry(value) => gallery.auto_retry = value,
            Message::IncidentAlerts(value) => gallery.incident_alerts = value,
            Message::ReleaseNotes(open) => gallery.release_notes_open = open,
            Message::ToggleChipFilter(filter) => {
                if let Some(index) = gallery
                    .selected_filters
                    .iter()
                    .position(|&item| item == filter)
                {
                    gallery.selected_filters.remove(index);
                } else {
                    gallery.selected_filters.push(filter);
                }
            }
            Message::RemoveChipTag(tag) => {
                gallery.active_tags.retain(|&item| item != tag);
            }
            Message::ResetChipTags => {
                gallery.active_tags = INITIAL_CHIP_TAGS.to_vec();
            }
            Message::ZoomChanged(value) => gallery.zoom = value,
            Message::AlertThresholdChanged(value) => gallery.alert_threshold = value,
            Message::ToggleFormat(kind) => match kind {
                "bold" => gallery.format_bold = !gallery.format_bold,
                "italic" => gallery.format_italic = !gallery.format_italic,
                "underline" => gallery.format_underline = !gallery.format_underline,
                _ => {}
            },
            Message::EditField(field, value) => match field {
                Field::RequestName => gallery.request_name = value,
                Field::Search => gallery.search_query = value,
                Field::Endpoint => gallery.endpoint = value,
                Field::CodeValue => gallery.code_value = value,
            },
            Message::EditMarkdown(action) => {
                let is_edit = action.is_edit();
                gallery.markdown_source.perform(action);

                if is_edit {
                    gallery.markdown = markdown::Content::parse(&gallery.markdown_source.text());
                }
            }
            Message::OpenLink(url) => {
                gallery
                    .snackbars
                    .push(snackbar::Entry::new("Link clicked").description(url));
            }
        }
    }

    pub fn view(gallery: &Gallery) -> impl Widget<Message> + '_ {
        let base = container(
            split::horizontal(ui::sidebar(gallery), ui::workspace(gallery))
                .strategy(split::Strategy::Start)
                .split_at(gallery.sidebar_width)
                .default_split_at(DEFAULT_SIDEBAR_WIDTH)
                .start(180..=360)
                .end(480..)
                .class(split::Variant::Hairline)
                .on_drag(Message::ResizeSidebar),
        )
        .class(container::Variant::Canvas)
        .width(Fill)
        .height(Fill);

        let dialog_config = gallery.dialog.is_visible().then(|| {
        dialog::Config::new(
            text("This will promote the current configuration to production.\n\nThe deployment can be monitored from the activity log.")
                    .class(text::Variant::Secondary)
        )
        .title("Confirm deployment")
        .push_action(
            button(text("Keep editing"))
                .class(button::Variant::Ghost)
                .on_press(Message::Dialog(dialog::Message::Close)),
        )
        .push_action(
            button(text("Deploy now"))
                .class(button::Variant::Primary)
                .on_press(Message::ConfirmDeployment),
        )
    });

        let (drawer_position, drawer_variant, drawer_config) = drawer_spec(gallery);

        let with_drawer = drawer(
            snackbar(&gallery.snackbars, base).on_update(Message::Snackbar),
            &gallery.drawer,
            drawer_config,
        )
        .position(drawer_position)
        .class(drawer_variant)
        .on_update(Message::Drawer);

        dialog(with_drawer, &gallery.dialog, dialog_config).on_update(Message::Dialog)
    }
}

fn drawer_spec<'a>(
    gallery: &'a Gallery,
) -> (
    drawer::Position,
    drawer::Variant,
    Option<drawer::Config<'a, Message>>,
) {
    let (position, variant) = match gallery.drawer_kind {
        DrawerKind::Inspector => (drawer::Position::Right, drawer::Variant::Standard),
        DrawerKind::FloatingPanel => (drawer::Position::Right, drawer::Variant::Floating),
        DrawerKind::Navigation => (drawer::Position::Left, drawer::Variant::Standard),
        DrawerKind::BottomSheet => (drawer::Position::Bottom, drawer::Variant::Sheet),
        DrawerKind::TopBar => (drawer::Position::Top, drawer::Variant::Standard),
    };

    let config = gallery
        .drawer
        .is_visible()
        .then(|| match gallery.drawer_kind {
            DrawerKind::Inspector | DrawerKind::FloatingPanel => drawer::Config::new(
                column![
                    text("Inspect and adjust rollout settings before promoting a build.")
                        .size(text::Size::Label)
                        .class(text::Variant::Muted),
                    rule::horizontal(1).class(rule::Variant::Subtle),
                    column![
                        text("TARGET")
                            .size(text::Size::Label.sm())
                            .class(text::Variant::Decorative),
                        text("main  •  us-east-1  •  rolling")
                            .size(text::Size::Label)
                            .class(text::Variant::Secondary),
                    ]
                    .spacing(spacing::XS),
                    toggle(gallery.auto_retry)
                        .label("Retry failed health checks")
                        .on_toggle(Message::AutoRetry)
                        .text_size(text::Size::Label),
                    toggle(gallery.incident_alerts)
                        .label("Alert on-call on rollback")
                        .on_toggle(Message::IncidentAlerts)
                        .text_size(text::Size::Label),
                ]
                .spacing(spacing::MD),
            )
            .title("Release inspector")
            .width(360.0)
            .push_action(
                button(text("Cancel"))
                    .class(button::Variant::Ghost)
                    .on_press(Message::Drawer(drawer::Message::Close)),
            )
            .push_action(
                button(text("Apply"))
                    .class(button::Variant::Primary)
                    .on_press(Message::Drawer(drawer::Message::Close)),
            ),
            DrawerKind::Navigation => drawer::Config::new(
                column![
                    text("Switch release environments or jump to recent audit logs.")
                        .size(text::Size::Label)
                        .class(text::Variant::Muted),
                    rule::horizontal(1).class(rule::Variant::Subtle),
                    button(text("Production  •  us-east-1").size(text::Size::Label))
                        .class(button::Variant::Secondary)
                        .width(Fill)
                        .on_press(Message::Drawer(drawer::Message::Close)),
                    button(text("Staging  •  eu-west-1").size(text::Size::Label))
                        .class(button::Variant::Ghost)
                        .width(Fill)
                        .on_press(Message::Drawer(drawer::Message::Close)),
                    button(text("Development  •  local").size(text::Size::Label))
                        .class(button::Variant::Ghost)
                        .width(Fill)
                        .on_press(Message::Drawer(drawer::Message::Close)),
                ]
                .spacing(spacing::SM),
            )
            .title("Environments")
            .width(300.0),
            DrawerKind::BottomSheet => drawer::Config::new(
                column![
                    text("Choose how to share or promote the current release build.")
                        .size(text::Size::Label)
                        .class(text::Variant::Muted),
                    rule::horizontal(1).class(rule::Variant::Subtle),
                    row![
                        button(text("Promote to staging").size(text::Size::Label))
                            .class(button::Variant::Primary)
                            .padding([9, 14])
                            .width(Fill)
                            .on_press(Message::Drawer(drawer::Message::Close)),
                        button(text("Copy preview link").size(text::Size::Label))
                            .class(button::Variant::Secondary)
                            .padding([9, 14])
                            .width(Fill)
                            .on_press(Message::Drawer(drawer::Message::Close)),
                    ]
                    .spacing(spacing::SM),
                    toggle(gallery.auto_retry)
                        .label("Automatically retry transient check failures")
                        .on_toggle(Message::AutoRetry)
                        .text_size(text::Size::Label),
                ]
                .spacing(spacing::MD),
            )
            .title("Release actions")
            .width(Fill.max(560)),
            DrawerKind::TopBar => drawer::Config::new(
                text("Production rollout window is open — all health checks are passing.")
                    .size(text::Size::Label)
                    .class(text::Variant::Secondary),
            )
            .title("Deployment status")
            .width(Fill.max(720)),
        });

    (position, variant, config)
}
