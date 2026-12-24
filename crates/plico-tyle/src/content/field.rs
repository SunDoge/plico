use super::{UiBuilder, UiKind, UiProperty as P};
use crate::{NativeComponents, ScriptError};
use plico::InputNavigation;
use plico_tree::prelude::*;

impl NativeComponents {
    /// Controlled plain text. Use a host slot instead for secret values.
    pub fn with_text_input(mut self) -> Result<Self, ScriptError> {
        self.register_styled("text_input", render, #[cfg(feature = "compiler")] r#"
import fn __native_text_input(props: UiBuilder, key: str) -> void;
pub fn text_input(label: str, value: str, prefix: str) -> InputBuilder {
    return InputBuilder { spec: builder(UiKind::Input { label: label, value: value, prefix: prefix }) };
}
impl InputBuilder {
    pub fn show(self) -> void { __native_text_input(self.spec, ""); }
}
"#)?;
        Ok(self)
    }
}

fn render(ui: &mut Ui<'_>, spec: &UiBuilder, actions: &mut Vec<String>) {
    let UiKind::Input {
        label,
        value,
        prefix,
    } = &spec.kind
    else {
        return;
    };
    let mut current = value.clone();
    let response =
        P::apply_input(&spec.properties, text_input(label.as_str(), &mut current)).show(ui);
    if response.changed() {
        actions.push(format!("{prefix}{current}"));
    }
    let mut focus = None;
    for property in &spec.properties {
        match property {
            P::OnSubmit(action) if response.submitted() => actions.push(action.clone()),
            P::OnFocus { gained, lost } => focus = Some((gained, lost)),
            P::OnNavigation(prefix) => {
                if let Some(direction) = response.navigation() {
                    let suffix = match direction {
                        InputNavigation::Previous => "previous",
                        InputNavigation::Next => "next",
                        InputNavigation::PageUp => "page_up",
                        InputNavigation::PageDown => "page_down",
                        InputNavigation::Cancel => "cancel",
                        InputNavigation::EmptyBackspace => "empty_backspace",
                    };
                    actions.push(format!("{prefix}{suffix}"));
                }
            }
            _ => {}
        }
    }
    if let Some((gained, lost)) = focus {
        ui.local(
            || false,
            |last, _| {
                if *last != response.focused {
                    *last = response.focused;
                    let action = if *last { gained } else { lost };
                    if !action.is_empty() {
                        actions.push(action.clone());
                    }
                }
            },
        );
    }
}
