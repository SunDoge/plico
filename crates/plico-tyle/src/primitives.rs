//! Opt-in adapters for native editing, keyboard navigation and portal placement.
use crate::{NativeComponents, ScriptError};
use plico_tree::prelude::*;

#[derive(tyle::Tyle)]
struct ModalOptions {
    title: String,
    open: bool,
    dismiss: String,
    width: f32,
    radius: f32,
    padding: f32,
    alert: bool,
}

#[derive(tyle::Tyle)]
struct AnchorOptions {
    label: String,
    open: bool,
    toggle: String,
    width: f32,
}

impl NativeComponents {
    pub fn with_modal(mut self) -> Result<Self, ScriptError> {
        self.register_container("modal", |ui, props: &ModalOptions, body| {
            let panel = modal(&props.title, props.open)
                .width(props.width)
                .radius(props.radius)
                .padding(props.padding);
            let panel = if props.alert { panel.alert() } else { panel };
            let result = panel.show(ui, body);
            result.dismissed().then(|| props.dismiss.clone())
        })?;
        Ok(self)
    }

    pub fn with_popover(mut self) -> Result<Self, ScriptError> {
        self.register_container("anchored_popover", |ui, props: &AnchorOptions, body| {
            let mut open = props.open;
            anchored_popover(&props.label, &mut open)
                .width(props.width)
                .focus_on_open(true)
                .show(ui, body);
            (open != props.open).then(|| props.toggle.clone())
        })?;
        Ok(self)
    }
}

#[derive(tyle::Tyle)]
struct ChoiceOptions {
    label: String,
    labels: Vec<String>,
    actions: Vec<String>,
    selected: u32,
}

impl ChoiceOptions {
    fn action(&self, index: usize) -> Option<String> {
        self.actions.get(index).cloned()
    }
}

impl NativeComponents {
    fn with_selection(
        mut self,
        name: &str,
        make: for<'a> fn(&'a mut usize, &'a [&'a str]) -> plico_tree::widgets::Selection<'a>,
    ) -> Result<Self, ScriptError> {
        self.register(name, move |ui, props: &ChoiceOptions| {
            if props.labels.is_empty() || props.actions.len() != props.labels.len() {
                return None;
            }
            let labels: Vec<_> = props.labels.iter().map(String::as_str).collect();
            let mut index = (props.selected as usize).min(labels.len() - 1);
            if make(&mut index, &labels).aria_label(&props.label).show(ui) {
                return props.action(index);
            }
            None
        })?;
        Ok(self)
    }

    pub fn with_tabs(self) -> Result<Self, ScriptError> {
        self.with_selection("tabs", tabs)
    }
    pub fn with_radio_group(self) -> Result<Self, ScriptError> {
        self.with_selection("radio_group", radio_group)
    }
    pub fn with_segmented(self) -> Result<Self, ScriptError> {
        self.with_selection("segmented", segmented)
    }
    pub fn with_select(mut self) -> Result<Self, ScriptError> {
        self.register("select", |ui, props: &ChoiceOptions| {
            let mut index = props.selected as usize;
            let options: Vec<_> = props
                .labels
                .iter()
                .zip(&props.actions)
                .enumerate()
                .map(|(i, (label, action))| SelectOption::new(action, i, label))
                .collect();
            if select(&props.label, &mut index, &options).show(ui) {
                return props.action(index);
            }
            None
        })?;
        Ok(self)
    }
    pub fn with_menu(mut self) -> Result<Self, ScriptError> {
        self.register("menu", |ui, props: &MenuOptions| {
            let items: Vec<_> = props
                .labels
                .iter()
                .zip(&props.actions)
                .map(|(label, action)| {
                    if label.is_empty() {
                        MenuItem::separator()
                    } else {
                        MenuItem::new(action.as_str(), label).disabled(action.is_empty())
                    }
                })
                .collect();
            ui.local(
                || false,
                |open, ui| {
                    menu(&props.label, open)
                        .width(props.width)
                        .row_height(props.row_height)
                        .show(ui, &items)
                        .map(str::to_owned)
                },
            )
        })?;
        Ok(self)
    }
    pub fn with_slider(mut self) -> Result<Self, ScriptError> {
        range_input::register(&mut self)?;
        Ok(self)
    }
    /// Exposes plain text to the script. Keep secrets in host-owned buffers.
    pub fn with_text_input(mut self) -> Result<Self, ScriptError> {
        plain_input::register(&mut self)?;
        Ok(self)
    }
}

#[derive(tyle::Tyle)]
struct MenuOptions {
    label: String,
    labels: Vec<String>,
    actions: Vec<String>,
    width: f32,
    row_height: f32,
}

#[crate::tyle_widget]
fn range_input(
    ui: &mut Ui,
    label: &str,
    value: f64,
    min: f64,
    max: f64,
    step: f64,
    prefix: &str,
) -> Option<String> {
    if !min.is_finite() || !max.is_finite() || max <= min || !step.is_finite() || !value.is_finite()
    {
        return None;
    }
    let initial = value.clamp(min, max);
    let mut current = initial;
    slider(label, &mut current, min..=max)
        .step(step)
        .width_full()
        .show(ui);
    (current != initial).then(|| format!("{prefix}{current}"))
}

#[crate::tyle_widget]
fn plain_input(
    ui: &mut Ui,
    label: &str,
    value: &str,
    placeholder: &str,
    prefix: &str,
    height: f32,
    multiline: bool,
) -> Option<String> {
    let mut current = value.to_owned();
    let result = text_input(label, &mut current)
        .multiline(multiline)
        .placeholder(placeholder)
        .width_full()
        .height(height)
        .show(ui);
    result.changed().then(|| format!("{prefix}{current}"))
}
