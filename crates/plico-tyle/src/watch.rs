//! Opt-in development host. Editors often replace files by renaming them,
//! so watch the containing directory and filter notifications by path.
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use plico_tree::prelude::*;
use snafu::Snafu;
use tyle::{Read, Tyle};

use crate::{NativeComponents, ScriptError, ScriptView};

#[derive(Debug, Snafu)]
pub enum ReloadError {
    #[snafu(display("Cannot watch Tyle source: {source}"))]
    Watch { source: notify::Error },
    #[snafu(display("Cannot read {}: {source}", path.display()))]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("Cannot load {}: {source}", path.display()))]
    Script { path: PathBuf, source: ScriptError },
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Signal {
    dirty: AtomicBool,
    wake: Mutex<Option<Wake>>,
}

impl Signal {
    fn notify(&self) {
        if !self.dirty.swap(true, Ordering::AcqRel) {
            let wake = self.wake.lock().unwrap().clone();
            if let Some(wake) = wake {
                wake();
            }
        }
    }
}

fn read(path: &Path) -> Result<String, ReloadError> {
    std::fs::read_to_string(path).map_err(|source| ReloadError::Read {
        path: path.into(),
        source,
    })
}

/// A watchable subtree. When embedded, forward the outer TreeView's
/// set_wake_callback and poll_updates to this value.
pub struct LiveScript<S> {
    _watcher: RecommendedWatcher,
    signal: Arc<Signal>,
    path: PathBuf,
    source: String,
    pub script: ScriptView<S>,
    error: Option<ReloadError>,
}

impl<S: Tyle + Clone + for<'a> Read<'a>> LiveScript<S> {
    pub fn open(
        path: impl AsRef<Path>,
        state: S,
        components: NativeComponents,
    ) -> Result<Self, ReloadError> {
        let path = path.as_ref();
        let path = path.canonicalize().map_err(|source| ReloadError::Read {
            path: path.into(),
            source,
        })?;
        let signal = Arc::new(Signal::default());
        let sender = signal.clone();
        let target = path.clone();
        let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
            if event.is_err()
                || event.is_ok_and(|event| {
                    !event.kind.is_access()
                        && (event.need_rescan() || event.paths.contains(&target))
                })
            {
                sender.notify();
            }
        })
        .map_err(|source| ReloadError::Watch { source })?;
        watcher
            .watch(path.parent().unwrap_or(&path), RecursiveMode::NonRecursive)
            .map_err(|source| ReloadError::Watch { source })?;
        let source = read(&path)?;
        let script = components
            .compile(&source, state)
            .map_err(|source| ReloadError::Script {
                path: path.clone(),
                source,
            })?;
        Ok(Self {
            _watcher: watcher,
            path,
            signal,
            source,
            script,
            error: None,
        })
    }

    pub fn reload_error(&self) -> Option<&ReloadError> {
        self.error.as_ref()
    }

    fn refresh(&mut self) -> Result<bool, ReloadError> {
        let source = read(&self.path)?;
        if source == self.source {
            return Ok(self.error.is_some());
        }
        self.script
            .reload(&source)
            .map_err(|source| ReloadError::Script {
                path: self.path.clone(),
                source,
            })?;
        self.source = source;
        Ok(true)
    }
}

impl<S: Tyle + Clone + for<'a> Read<'a>> TreeView for LiveScript<S> {
    fn theme(&self) -> Theme {
        self.script.theme()
    }

    fn set_wake_callback(&mut self, wake: Wake) {
        *self.signal.wake.lock().unwrap() = Some(wake.clone());
        if self.signal.dirty.load(Ordering::Acquire) {
            wake();
        }
    }

    fn poll_updates(&mut self) -> bool {
        if !self.signal.dirty.swap(false, Ordering::AcqRel) {
            return false;
        }
        match self.refresh() {
            Ok(changed) => {
                self.error = None;
                changed
            }
            Err(error) => {
                self.error = Some(error);
                true
            }
        }
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.script.show(ui);
    }
}
