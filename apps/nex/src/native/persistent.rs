//! Opt-in session lifetime beyond a window. Use one private tmux server
//! per workspace. Only split geometry and UI preferences go to disk.
use super::*;
use plico_desktop::{AppDirectories, AppDirectoryConfig};
use std::{
    fs::{self, File},
    io,
    path::PathBuf,
    process::Command,
};

pub(super) struct Store {
    socket: String,
    file: PathBuf,
    _lock: File,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct State {
    tabs: Vec<Tab>,
    current: usize,
    next: Id,
    width: f32,
    sidebar: bool,
    light: bool,
    #[serde(default)]
    glass: Option<bool>,
    font: f32,
}

impl Store {
    fn open(name: &str) -> io::Result<Self> {
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(io::Error::other(
                "use a workspace name with 1–32 ASCII letters, digits, underscores or hyphens",
            ));
        }
        if !Command::new("tmux")
            .arg("-V")
            .output()
            .is_ok_and(|o| o.status.success())
        {
            return Err(io::Error::other("--workspace requires tmux in PATH"));
        }
        let config = AppDirectoryConfig::new("dev", "Plico", "PlicoNex");
        let root = AppDirectories::resolve(&config, "")
            .ok_or_else(|| io::Error::other("missing application directory"))?
            .local_data_dir;
        fs::create_dir_all(&root)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join(format!("{name}.lock")))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("workspace is already open or cannot be locked"))?;
        Ok(Self {
            socket: format!("plico-nex-{name}"),
            file: root.join(format!("{name}.json")),
            _lock: lock,
        })
    }

    pub(super) fn attach(&self, t: &mut TerminalWidget, id: Id, cwd: Option<String>) {
        let args = [
            "-L",
            &self.socket,
            "-f",
            "/dev/null",
            "new-session",
            "-A",
            "-s",
            &format!("pane-{id}"),
            ";",
            "set-option",
            "status",
            "off",
            ";",
            "set-option",
            "mouse",
            "on",
        ];
        t.configure_launch(
            Some("tmux".into()),
            args.into_iter().map(String::from).collect(),
            cwd,
        );
    }

    // Only explicit pane/tab closes remove sessions. Window teardown detaches.
    pub(super) fn close(&self, id: Id) {
        if let Err(e) = Command::new("tmux")
            .args([
                "-L",
                &self.socket,
                "kill-session",
                "-t",
                &format!("=pane-{id}"),
            ])
            .output()
        {
            eprintln!("Cannot close pane {id}: {e}");
        }
    }
}

impl Workspace {
    pub(super) fn restore(&mut self, name: &str) -> io::Result<()> {
        let store = Store::open(name)?;
        let state = match fs::read(&store.file) {
            Ok(bytes) => Some(serde_json::from_slice::<State>(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        if let Some(state) = state {
            let mut ids = std::collections::HashSet::new();
            let mut valid = state.current < state.tabs.len() && state.next < u64::MAX;
            for tab in &state.tabs {
                let mut found = false;
                tab.layout.visit(&mut |id| {
                    valid &= id < state.next && ids.insert(id);
                    found |= tab.active == id;
                });
                valid &= found && tab.id < state.next;
            }
            if !valid {
                return Err(io::Error::other("invalid saved workspace layout"));
            }
            self.tabs = state.tabs;
            self.current = state.current;
            self.sidebar = state.sidebar;
            self.light |= state.light;
            self.glass = state.glass.unwrap_or(self.glass);
            self.font = state.font.clamp(9., 28.);
            self.width = state.width.clamp(180., 420.);
            self.panes.clear();
            for id in ids {
                self.next = id;
                self.pane(None);
            }
            self.next = state.next;
        }
        for (&id, pane) in &self.panes {
            store.attach(&mut pane.terminal.borrow_mut(), id, None);
        }
        self.store = Some(store);
        Ok(())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let Some(store) = &self.store else { return };
        let state = State {
            tabs: std::mem::take(&mut self.tabs),
            current: self.current,
            next: self.next,
            width: self.width,
            sidebar: self.sidebar,
            light: self.light,
            glass: Some(self.glass),
            font: self.font,
        };
        let save = || -> io::Result<()> {
            let tmp = store.file.with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec(&state)?)?;
            fs::rename(tmp, &store.file)
        };
        if let Err(e) = save() {
            eprintln!("Cannot save workspace: {e}");
        }
    }
}
