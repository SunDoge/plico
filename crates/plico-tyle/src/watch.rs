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

enum Input {
    File(String),
    #[cfg(feature = "packages")]
    Package {
        entry: String,
        compiler: Box<crate::packages::PackageCompiler>,
    },
}

fn watch(
    matches: impl Fn(&Path) -> bool + Send + 'static,
) -> Result<(RecommendedWatcher, Arc<Signal>), ReloadError> {
    let signal = Arc::new(Signal::default());
    let sender = signal.clone();
    let watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        if event.is_err()
            || event.is_ok_and(|event| {
                event.need_rescan()
                    || (!event.kind.is_access() && event.paths.iter().any(|p| matches(p)))
            })
        {
            sender.notify();
        }
    })
    .map_err(|source| ReloadError::Watch { source })?;
    Ok((watcher, signal))
}

/// A watchable subtree. When embedded, forward the outer TreeView's
/// set_wake_callback and poll_updates to this value.
pub struct LiveScript<S> {
    _watcher: RecommendedWatcher,
    signal: Arc<Signal>,
    path: PathBuf,
    input: Input,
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
        let target = path.clone();
        let (mut watcher, signal) = watch(move |file| file == target)?;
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
            input: Input::File(source),
            script,
            error: None,
        })
    }

    /// Watch an entry package and any additional local source directories
    /// relative to the project root. Avoid watching the entire Cargo workspace.
    #[cfg(feature = "packages")]
    pub fn open_package(
        root: impl AsRef<Path>,
        entry: &str,
        imports: &[&str],
        state: S,
        components: NativeComponents,
    ) -> Result<Self, ReloadError> {
        let root = root.as_ref();
        let path = root.canonicalize().map_err(|source| ReloadError::Read {
            path: root.into(),
            source,
        })?;
        let (mut watcher, signal) = watch(|file| {
            file.extension().is_some_and(|ext| ext == "tyl")
                || file
                    .file_name()
                    .is_some_and(|name| name == "tyle.toml" || name == "tyle.lock")
        })?;
        watcher
            .watch(&path, RecursiveMode::NonRecursive)
            .map_err(|source| ReloadError::Watch { source })?;
        for dir in std::iter::once(entry)
            .chain(imports.iter().copied())
            .filter(|d| !d.is_empty())
        {
            watcher
                .watch(&path.join(dir), RecursiveMode::Recursive)
                .map_err(|source| ReloadError::Watch { source })?;
        }
        let mut compiler = Box::new(crate::packages::PackageCompiler::new::<S>(
            &components,
            tyle::Project::with_syntax_cache(),
        ));
        let script = compiler
            .compile(&path, entry)
            .and_then(|module| {
                ScriptView::from_module(tyle::Module::from_verified(module), state, components)
            })
            .map_err(|source| ReloadError::Script {
                path: path.join(entry),
                source,
            })?;
        Ok(Self {
            _watcher: watcher,
            path,
            signal,
            input: Input::Package {
                entry: entry.into(),
                compiler,
            },
            script,
            error: None,
        })
    }

    /// Complete syntax files reused in the last package type-check pass.
    /// Includes generated SDK files and imports parsed during discovery.
    /// Single-file live scripts do not run a package compiler.
    #[cfg(feature = "packages")]
    pub fn syntax_cache_hits(&self) -> Option<usize> {
        match &self.input {
            Input::File(_) => None,
            Input::Package { compiler, .. } => Some(compiler.syntax_cache_hits()),
        }
    }

    pub fn reload_error(&self) -> Option<&ReloadError> {
        self.error.as_ref()
    }

    fn refresh(&mut self) -> Result<bool, ReloadError> {
        match &mut self.input {
            Input::File(previous) => {
                let source = read(&self.path)?;
                if source == *previous {
                    return Ok(self.error.is_some());
                }
                self.script
                    .reload(&source)
                    .map_err(|source| ReloadError::Script {
                        path: self.path.clone(),
                        source,
                    })?;
                *previous = source;
            }
            #[cfg(feature = "packages")]
            Input::Package { entry, compiler } => {
                compiler
                    .compile(&self.path, entry)
                    .and_then(|module| {
                        self.script
                            .replace_module(tyle::Module::from_verified(module))
                    })
                    .map_err(|source| ReloadError::Script {
                        path: self.path.join(entry.as_str()),
                        source,
                    })?;
            }
        }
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
