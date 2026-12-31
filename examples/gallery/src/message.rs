use crate::section::Section;
use crate::shared::{DrawerKind, Environment, Field, PreviewTab, Region, Rounding, ThemeChoice};
use moonveil::widget::{dialog, drawer, markdown, snackbar, text_editor};

#[derive(Debug, Clone)]
pub(super) enum Message {
    #[cfg(target_arch = "wasm32")]
    WindowOpened,
    SelectTheme(ThemeChoice),
    SelectRounding(Rounding),
    SelectSection(Section),
    ResizeSidebar(f32),
    Action,
    ShowSnackbar(snackbar::Variant),
    Snackbar(snackbar::Message),
    OpenDialog,
    Dialog(dialog::Message),
    OpenDrawer(DrawerKind),
    Drawer(drawer::Message),
    ConfirmDeployment,
    IncludePrereleases(bool),
    AcceptTerms(bool),
    SelectEnvironment(Environment),
    SelectRequestEnvironment(Environment),
    SelectRegion(Region),
    SelectFallbackRegion(Region),
    ResetFields,
    SelectPreviewTab(PreviewTab),
    SelectTimeRange(&'static str),
    SelectViewMode(&'static str),
    AutoRetry(bool),
    IncidentAlerts(bool),
    ReleaseNotes(bool),
    ZoomChanged(f32),
    AlertThresholdChanged(f32),
    ToggleFormat(&'static str),
    ToggleChipFilter(&'static str),
    RemoveChipTag(&'static str),
    ResetChipTags,
    EditField(Field, String),
    EditMarkdown(text_editor::Action),
    OpenLink(markdown::Uri),
}
