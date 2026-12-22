use plico_tree::prelude::*;
use plico_tyle::{NativeComponents, ScriptError};

#[derive(Clone, tyle::Tyle)]
pub struct Counter {
    pub count: i64,
}

#[plico_tyle::tyle_widget]
fn reset(ui: &mut Ui, label: &str, enabled: bool) -> Option<String> {
    button(label)
        .disabled(!enabled)
        .show(ui)
        .clicked()
        .then(|| "reset".into())
}

pub fn components() -> Result<NativeComponents, ScriptError> {
    let mut components = NativeComponents::default();
    reset::register(&mut components)?;
    Ok(components)
}
