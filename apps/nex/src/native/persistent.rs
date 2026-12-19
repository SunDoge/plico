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
    #[serde(flatten)]
    glass: GlassSettings,
    font: f32,
}

fn directories() -> io::Result<AppDirectories> {
    let config = AppDirectoryConfig::new("dev", "Plico", "PlicoNex");
    AppDirectories::resolve(&config, "")
        .ok_or_else(|| io::Error::other("missing application directory"))
}

impl GlassSettings {
    fn bounded(mut self) -> Self {
        self.window_opacity = self.window_opacity.clamp(0., 100.).round();
        self.terminal_opacity = self.terminal_opacity.clamp(0., 100.).round();
        self
    }
}

fn glass_file() -> io::Result<PathBuf> {
    Ok(directories()?.config_dir.join("glass.json"))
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
        let root = directories()?.local_data_dir;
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
    pub(super) fn load_glass_preferences(&mut self) {
        let load = || -> io::Result<GlassSettings> {
            Ok(serde_json::from_slice(&fs::read(glass_file()?)?)?)
        };
        match load() {
            Ok(settings) => self.glass = settings.bounded(),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("Cannot load glass preferences: {e}"),
        }
        self.saved_glass = Some(self.glass);
    }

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
            self.glass = state.glass.bounded();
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

fn save_json(file: &std::path::Path, value: &impl serde::Serialize) -> io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec(value)?)?;
    fs::rename(tmp, file)
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let Some(store) = &self.store else {
            if self
                .saved_glass
                .is_some_and(|previous| previous != self.glass)
                && let Err(e) = glass_file().and_then(|file| save_json(&file, &self.glass))
            {
                eprintln!("Cannot save glass preferences: {e}");
            }
            return;
        };
        let state = State {
            tabs: std::mem::take(&mut self.tabs),
            current: self.current,
            next: self.next,
            width: self.width,
            sidebar: self.sidebar,
            light: self.light,
            glass: self.glass,
            font: self.font,
        };
        if let Err(e) = save_json(&store.file, &state) {
            eprintln!("Cannot save workspace: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_workspace_keeps_its_switch_and_defaults_missing_opacities() {
        let json = r#"{"tabs":[],"current":0,"next":1,"width":260,"sidebar":true,"light":false,"glass":false,"font":13}"#;
        let mut state: State = serde_json::from_str(json).unwrap();
        assert_eq!(
            state.glass,
            GlassSettings {
                enabled: false,
                ..Default::default()
            }
        );
        state.glass.window_opacity = 19.;
        state.glass.terminal_opacity = 82.;
        let saved = serde_json::to_vec(&state).unwrap();
        assert_eq!(
            serde_json::from_slice::<State>(&saved).unwrap().glass,
            state.glass
        );
    }
}
