use super::*;
use gallery::retained_gallery::RetainedGallery;
use plico_renderer::{FrameSource, UiEvent};

// The Gallery owns a large state graph. Omit the graph from failure logs.
#[derive(Default)]
pub(super) struct Gallery(pub Box<RetainedGallery>);

impl std::fmt::Debug for Gallery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RetainedGallery")
    }
}

#[tyle::export]
pub fn mount_gallery() {
    reset();
    let mut tester = TreeTester::new(Fixture::Gallery(Gallery::default()));
    tester.resize(1120, 820);
    UI.set(Some(tester));
}

#[tyle::export]
pub fn semantic_click(role: String, label: String) {
    dispatch(Command::Click {
        role,
        label,
        occurrence: None,
    })
    .unwrap();
}

#[tyle::export]
pub fn set_window_focus(focused: bool) {
    UI.with_borrow_mut(|ui| ui.as_mut().unwrap().dispatch_event(UiEvent::Focus(focused)));
}

#[tyle::export]
pub fn physical_key_down(name: String, code: String, ctrl: bool) {
    let mut event = plico::KeyEvent::logical(
        plico::KeyPhase::Down,
        name,
        if ctrl {
            plico::Modifiers::CONTROL
        } else {
            plico::Modifiers::empty()
        },
    );
    if !code.is_empty() {
        event.code = code;
    }
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().unwrap();
        let _ = t.source.prepare_for_event(&mut t.text);
        t.dispatch_event(UiEvent::Key(event));
    });
}

#[tyle::export]
pub fn set_accessibility(enabled: bool) {
    UI.with_borrow_mut(|ui| ui.as_mut().unwrap().set_accessibility_enabled(enabled));
}

#[tyle::export]
pub fn take_announcements() -> Vec<String> {
    UI.with_borrow_mut(|ui| ui.as_mut().unwrap().take_accessibility_announcements())
}

#[tyle::export]
pub fn take_alerts() -> Vec<String> {
    UI.with_borrow_mut(|ui| ui.as_mut().unwrap().take_accessibility_alerts())
}

#[tyle::export]
pub fn is_macos() -> bool {
    cfg!(target_os = "macos")
}

#[tyle::export]
pub fn valid_role(role: String) -> bool {
    SemanticRole::from_name(&role).is_some()
}

/// Ignore Fluent's directional isolates only in assertions that opt into it.
#[tyle::export]
pub fn plain_label(text: String) -> String {
    text.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
}

#[tyle::export]
pub fn secondary_click(role: String, label: String) {
    dispatch(Command::SecondaryClick {
        role,
        label,
        occurrence: None,
    })
    .unwrap();
}
#[derive(tyle::Tyle)]
pub struct WorkspaceProject {
    pub draft_autosave: bool,
    pub saved_autosave: bool,
    pub archived: bool,
}

#[derive(tyle::Tyle)]
pub struct WorkspaceState {
    pub selected: u32,
    pub projects: Vec<WorkspaceProject>,
}

#[tyle::export]
pub fn workspace_state() -> WorkspaceState {
    UI.with_borrow(|ui| {
        let Fixture::Gallery(view) = ui.as_ref().unwrap().view() else {
            panic!("mount gallery first")
        };
        let workspace = &view.0.workspace;
        WorkspaceState {
            selected: workspace.selected as u32,
            projects: workspace
                .projects
                .iter()
                .map(|project| WorkspaceProject {
                    draft_autosave: project.draft.autosave,
                    saved_autosave: project.saved.autosave,
                    archived: project.archived,
                })
                .collect(),
        }
    })
}
