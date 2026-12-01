//! Named filesystem subscriptions for native applications.
//!
//! Configure trusted roots once, then use a stable client ID per window or
//! caller. Opening a subscription establishes the baseline synchronously.
//! Consume batches on a host worker and forward updates through the app's
//! usual message channel. Paths use slash separators relative to the request.
//!
//! ```no_run
//! use plico_shell::watch::{Options, Request, Root, Service};
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let root = Root { path: std::env::current_dir()?, recursive: true, ignore: None };
//! let service = Service::new(Options {
//!     roots: [("project".into(), root)].into(),
//!     ..Options::default()
//! })?;
//! let changes = service.watch(1, Request {
//!     root: "project".into(), path: ".".into(), recursive: true, debounce: None,
//! })?;
//! for batch in changes {
//!     for change in batch? { println!("{change:?}"); }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Named native notifications refresh the affected entry. A changed directory
//! is listed when needed. Lost or unidentified notifications rescan the tree. Repeated
//! writes within the quiet period coalesce. A slow reader can leave one batch
//! queued while further notifications coalesce. The entry limit bounds the
//! snapshot size. Ignored directories are skipped before listing their contents.
//!
//! [`Service::watch_with_mode`] also accepts directory-only [`WatchMode::HintsOnly`]
//! or precise polling. Native fallback polling is opt-in and is used only
//! when native file watching is unsupported.
//!
//! Based on MyGO plugins/watch/watch.go, watch_scan.go and watch_hints.go at
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (MIT, see
//! crates/plico/third_party/mygo-LICENSE).

mod coarse;
mod hints;
mod mode;
mod paths;
mod snapshot;
mod stream;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use snafu::Snafu;

pub use mode::WatchMode;
use paths::Grant;
pub use stream::Subscription;

/// Opaque application-supplied client ID used for authorization and quotas.
pub type ClientId = u64;
/// Called with a slash-separated path relative to the configured root.
pub type Ignore = Arc<dyn Fn(&str, bool) -> bool + Send + Sync>;
/// Look up an unregistered alias, for example a folder selected by this client.
pub type Resolve = Arc<dyn Fn(ClientId, &str) -> Option<Root> + Send + Sync>;
/// Authorize an individual request after resolving its path and recursion.
pub type Allow = Arc<dyn Fn(ClientId, &Request) -> bool + Send + Sync>;

/// A trusted absolute path to a file or directory.
#[derive(Clone)]
pub struct Root {
    /// Absolute path. Symlinks in this configured path are resolved at setup.
    pub path: PathBuf,
    /// Allow watches of subdirectories and recursive enumeration.
    pub recursive: bool,
    /// Ignore matching entries, pruning matching directories.
    pub ignore: Option<Ignore>,
}

/// A client request within a named root.
#[derive(Debug, Clone)]
pub struct Request {
    /// Configured or dynamically resolved alias.
    pub root: String,
    /// "." or an empty string selects the root itself.
    pub path: String,
    /// Enumerate descendants of the requested directory.
    pub recursive: bool,
    /// Quiet period before emitting a batch, default 50 ms. Zero is immediate.
    pub debounce: Option<Duration>,
}

/// Root configuration and limits shared by all clients.
pub struct Options {
    /// Aliases start with a lowercase ASCII letter, then letters, digits or '-'.
    pub roots: HashMap<String, Root>,
    /// Optional runtime grant lookup for unknown aliases.
    pub resolve: Option<Resolve>,
    /// Optional per-request permission check.
    pub allow: Option<Allow>,
    /// Concurrent subscriptions per client, default 8.
    pub per_client: usize,
    /// Total concurrent subscriptions, default 128.
    pub total: usize,
    /// Largest snapshot per subscription, including the requested root.
    pub max_entries: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            roots: HashMap::new(),
            resolve: None,
            allow: None,
            per_client: 8,
            total: 128,
            max_entries: if cfg!(target_os = "macos") {
                65536
            } else {
                8192
            },
        }
    }
}

/// Errors safe to return to a caller without exposing host paths.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Snafu)]
pub enum WatchError {
    /// The name, path, or requested permission was refused.
    #[snafu(display("filesystem watch denied"))]
    Denied,
    /// A subscription, debounce or snapshot limit was exceeded.
    #[snafu(display("filesystem watch limit"))]
    Limit,
    /// The requested file or directory does not exist.
    #[snafu(display("filesystem watch not found"))]
    NotFound,
    /// An event path cannot be represented as UTF-8.
    #[snafu(display("filesystem watch path encoding"))]
    PathEncoding,
    /// The native backend does not support this operation.
    #[snafu(display("filesystem watch unsupported"))]
    Unsupported,
    /// A filesystem or backend operation failed.
    #[snafu(display("filesystem watch io"))]
    Io,
}
impl From<std::io::Error> for WatchError {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind;
        match error.kind() {
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::Unsupported => Self::Unsupported,
            _ => Self::Io,
        }
    }
}
impl From<notify::Error> for WatchError {
    fn from(error: notify::Error) -> Self {
        match error.kind {
            notify::ErrorKind::MaxFilesWatch => Self::Limit,
            notify::ErrorKind::PathNotFound => Self::NotFound,
            notify::ErrorKind::Io(e) => e.into(),
            _ => Self::Io,
        }
    }
}

/// A filesystem change after coalescing a burst.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Something in or below this directory changed (or the watched file changed).
    Hint,
    /// Entry appeared.
    Create,
    /// Contents changed, including an atomic file replacement.
    Write,
    /// Entry disappeared.
    Remove,
    /// Entry moved from this previous relative path.
    Rename(String),
}

/// One change within the requested directory or to the requested file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    /// Slash-separated relative path, or "." for the root.
    pub path: String,
    /// Whether the affected entry is a directory.
    pub is_dir: bool,
    /// Kind of change.
    pub operation: Operation,
}

/// Trusted registry for opening independent native subscriptions.
pub struct Service {
    options: Options,
    grants: HashMap<String, Grant>,
    counts: Arc<Mutex<HashMap<ClientId, usize>>>,
}
impl Service {
    /// Validate and pin the configured roots before accepting requests.
    pub fn new(mut options: Options) -> Result<Self, WatchError> {
        let mut grants = HashMap::new();
        for (alias, root) in options.roots.drain() {
            paths::alias(&alias)?;
            grants.insert(alias, Grant::new(root)?);
        }
        Ok(Self {
            options,
            grants,
            counts: Arc::default(),
        })
    }

    /// Start a watch. On success the native registration and baseline are ready.
    pub fn watch(&self, client: ClientId, request: Request) -> Result<Subscription, WatchError> {
        self.watch_with_mode(client, request, WatchMode::Native)
    }

    /// Start an independent subscription using the selected detection strategy.
    pub fn watch_with_mode(
        &self,
        client: ClientId,
        mut request: Request,
        mode: WatchMode,
    ) -> Result<Subscription, WatchError> {
        if request.path.is_empty() {
            request.path = ".".into();
        }
        paths::alias(&request.root)?;
        paths::relative(&request.path)?;
        let quiet = request.debounce.unwrap_or(Duration::from_millis(50));
        if quiet > Duration::from_secs(60) {
            return Err(WatchError::Limit);
        }
        let dynamic;
        let grant = if let Some(grant) = self.grants.get(&request.root) {
            grant
        } else {
            let root = self
                .options
                .resolve
                .as_ref()
                .and_then(|f| f(client, &request.root))
                .ok_or(WatchError::Denied)?;
            dynamic = Grant::new(root)?;
            &dynamic
        };
        let target = grant.target(&request)?;
        if self
            .options
            .allow
            .as_ref()
            .is_some_and(|allow| !allow(client, &request))
        {
            return Err(WatchError::Denied);
        }
        let mut counts = self.counts.lock().unwrap();
        if counts.values().sum::<usize>() >= self.options.total
            || counts.get(&client).copied().unwrap_or(0) >= self.options.per_client
        {
            return Err(WatchError::Limit);
        }
        *counts.entry(client).or_default() += 1;
        drop(counts);
        let quota = Quota {
            counts: self.counts.clone(),
            client,
        };
        Subscription::start(target, quiet, self.options.max_entries, quota, mode)
    }
}

struct Quota {
    counts: Arc<Mutex<HashMap<ClientId, usize>>>,
    client: ClientId,
}
impl Drop for Quota {
    fn drop(&mut self) {
        let mut counts = self.counts.lock().unwrap();
        if let Some(count) = counts.get_mut(&self.client) {
            *count -= 1;
            if *count == 0 {
                counts.remove(&self.client);
            }
        }
    }
}
