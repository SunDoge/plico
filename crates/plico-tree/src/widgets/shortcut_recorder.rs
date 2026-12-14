//! Shortcut capture rules from MyGO ui/shortcutrecorder.go @ 492277acc.
//! MIT, see licenses/mygo-MIT.txt.
use super::{field_frame::choice_trigger, text};
use crate::{EventResult, NodeId, Ui, tree::TreeInner};
use plico::{KeyEvent, KeyPhase, Modifiers, Shortcut};

pub(crate) struct Capture {
    pub owner: NodeId,
    held: Modifiers,
    pending: Option<Option<Shortcut>>,
}

impl TreeInner {
    pub(crate) fn capture_shortcut(&mut self, key: &KeyEvent) -> Option<EventResult> {
        let capture = self.shortcut_capture.as_mut()?;
        if key.key == "Tab" && (key.modifiers - Modifiers::SHIFT).is_empty() {
            self.shortcut_capture = None;
            self.focus_rebuild_revision = self.focus_rebuild_revision.wrapping_add(1);
            return None;
        }
        if !key.synthetic && !key.repeat {
            capture.held = key.modifiers;
            if key.phase == KeyPhase::Down {
                match key.key.as_str() {
                    "Escape" if key.modifiers.is_empty() => self.shortcut_capture = None,
                    "Delete" | "Backspace" if key.modifiers.is_empty() => {
                        capture.pending = Some(None)
                    }
                    _ => {
                        if let Some(shortcut) = Shortcut::record(key) {
                            capture.pending = Some(Some(shortcut));
                        }
                    }
                }
            }
        }
        Some(EventResult {
            consume_key_text: true,
            ..EventResult::REBUILD
        })
    }
}

#[must_use]
pub struct ShortcutRecorder<'a> {
    label: &'a str,
    value: &'a mut Option<Shortcut>,
    disabled: bool,
    validate: Option<&'a dyn Fn(Shortcut) -> Result<(), String>>,
}

pub fn shortcut_recorder<'a>(
    label: &'a str,
    value: &'a mut Option<Shortcut>,
) -> ShortcutRecorder<'a> {
    ShortcutRecorder {
        label,
        value,
        disabled: false,
        validate: None,
    }
}

#[derive(Default, Debug, Copy, Clone)]
pub struct RecorderResponse {
    pub recording: bool,
    pub changed: bool,
}

impl<'a> ShortcutRecorder<'a> {
    pub fn disabled(mut self, value: bool) -> Self {
        self.disabled = value;
        self
    }
    pub fn validate(mut self, check: &'a dyn Fn(Shortcut) -> Result<(), String>) -> Self {
        self.validate = Some(check);
        self
    }
    pub fn show(self, ui: &mut Ui<'_>) -> RecorderResponse {
        let old = *self.value;
        let prompt = ui.tr("record-shortcut", "Press shortcut").into_owned();
        let trigger = choice_trigger(self.label, ui.theme().metrics)
            .disabled(self.disabled)
            .aria_value(old.map(Shortcut::label).unwrap_or_default());
        let (id, response) = ui.widget(trigger);
        let owner = ui
            .tree
            .shortcut_capture
            .as_ref()
            .is_some_and(|c| c.owner == id);
        if self.disabled && owner {
            ui.tree.shortcut_capture = None;
        } else if response.clicked() && !self.disabled && !owner {
            ui.set_focus(id);
            ui.tree.shortcut_capture = Some(Box::new(Capture {
                owner: id,
                held: Modifiers::empty(),
                pending: None,
            }));
            ui.announce(prompt.clone());
        }
        let mut refused = None;
        if owner
            && let Some(next) = ui
                .tree
                .shortcut_capture
                .as_mut()
                .and_then(|c| c.pending.take())
        {
            if let Some(s) = next
                && old != next
                && let Some(check) = self.validate
                && let Err(reason) = check(s)
            {
                ui.announce(reason.clone());
                refused = Some(reason);
            } else {
                ui.tree.shortcut_capture = None;
                *self.value = next;
                ui.request_rebuild();
                if let Some(s) = next {
                    ui.announce(s.label());
                }
            }
        }
        let active = ui.tree.shortcut_capture.as_ref().filter(|c| c.owner == id);
        let recording = active.is_some();
        let caption = match active {
            Some(capture) => refused.unwrap_or_else(|| {
                if capture.held.is_empty() {
                    prompt
                } else {
                    Shortcut::new("", capture.held)
                        .label()
                        .trim_end_matches('+')
                        .to_owned()
                }
            }),
            None => self
                .value
                .map(Shortcut::label)
                .unwrap_or_else(|| ui.tr("shortcut-empty", "Record shortcut").into_owned()),
        };
        ui.with_parent(id, |ui| text(caption).semantic_hidden().show(ui));
        RecorderResponse {
            recording,
            changed: old != *self.value,
        }
    }
}
