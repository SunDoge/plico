use gallery::workspace::Workspace;
use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::UiContext;
use plico_runtime::HostView;

use crate::session::Session;

#[derive(Default)]
struct WorkspaceFixture(Workspace);

impl HostView for WorkspaceFixture {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        self.0.show(cx);
    }
}

#[napi]
pub fn mount_workspace() -> Result<Session> {
    Session::mount_component(WorkspaceFixture::default(), 1120, 820)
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
impl Session {
    #[napi]
    pub fn workspace_state(&self) -> Result<WorkspaceState> {
        let workspace = &self.component::<WorkspaceFixture>()?.0;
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
