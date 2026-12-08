use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_tree::TreeTester;

use super::{Controls, TreeSession};

#[napi]
pub fn mount_retained_gallery() -> TreeSession {
    let mut tester = TreeTester::new(Controls::Gallery(Box::default()));
    tester.resize(1120, 820);
    TreeSession::mount(tester)
}

#[napi(object, object_from_js = false)]
pub struct WorkspaceProject {
    pub draft_autosave: bool,
    pub saved_autosave: bool,
    pub archived: bool,
}

#[napi(object, object_from_js = false)]
pub struct WorkspaceState {
    pub selected: u32,
    pub projects: Vec<WorkspaceProject>,
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn workspace_state(&self) -> Result<WorkspaceState> {
        let Controls::Gallery(view) = self.tester.source.view() else {
            return Err(Error::from_reason("operation requires Gallery"));
        };
        let workspace = &view.workspace;
        Ok(WorkspaceState {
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
        })
    }
}
