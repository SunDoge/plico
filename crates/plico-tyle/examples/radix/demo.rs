#[cfg(any(not(feature = "watch"), test))]
use plico_tyle::ScriptView;
use plico_tyle::{NativeComponents, ScriptError};

#[derive(Clone, Default, tyle::Tyle)]
pub struct Settings {
    pub page: u32,
    pub details: bool,
    pub idle_lock: bool,
    pub checked_session: bool,
    pub saved: bool,
    pub confirm: bool,
    pub info: bool,
    pub sync: bool,
    pub alerts: bool,
    pub expanded: bool,
    pub mode: u32,
    pub audience: u32,
    pub retention: u32,
    pub name: String,
    pub level: f64,
}

pub fn primitives() -> Result<NativeComponents, ScriptError> {
    NativeComponents::default()
        .with_modal()?
        .with_popover()?
        .with_menu()?
        .with_tabs()?
        .with_segmented()?
        .with_radio_group()?
        .with_select()?
        .with_text_input()?
        .with_slider()?
        .with_progress_bar()
}

#[cfg(any(not(feature = "watch"), test))]
pub fn module(controls: &NativeComponents) -> Result<tyle::Module, ScriptError> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    controls.compile_package::<Settings>(&root, "tyle/examples/settings")
}

#[cfg(any(not(feature = "watch"), test))]
pub fn view() -> Result<ScriptView<Settings>, ScriptError> {
    let controls = primitives()?;
    ScriptView::from_module(module(&controls)?, Settings::default(), controls)
}
