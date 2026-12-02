//! Application, services, tasks, and value protocols for static and WASM hosts.
use plico::{Engine, PathKey, Theme, UiContext, ViewNode};
pub use plico::{
    KeyEvent, KeyLocation, KeyPhase, Modifiers, Shortcut, ShortcutMap, StandardShortcut,
};
use serde::{Serialize, de::DeserializeOwned};
use snafu::{ResultExt, Snafu};
use zeroize::Zeroizing;
pub mod services;
pub mod tasks;
#[cfg(feature = "archive")]
pub mod tree_update;
mod validation;
pub use validation::validate_nodes;
pub const PROTOCOL_VERSION: u32 = 3;
mod snapshot;
pub use snapshot::StateSnapshot;
#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("invalid application tree: {message}"))]
    Tree { message: String },
    #[snafu(display("invalid application data: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("application checkpoint encoding failed: {source}"))]
    Checkpoint { source: rmp_serde::encode::Error },
    #[snafu(display("persistent UI state failed: {source}"))]
    Storage { source: plico::StorageError },
    #[snafu(display("unsupported application protocol {actual}"))]
    Protocol { actual: u32 },
    #[snafu(display("view declaration failed: {source}"))]
    Frame { source: plico::FrameError },
    #[snafu(display("application did not settle after eight passes"))]
    DidNotSettle,
    #[snafu(display("application panicked during declaration: {message}"))]
    Panic { message: String },
    #[snafu(display("application module failed: {message}"))]
    Module { message: String },
}
pub type Result<T> = std::result::Result<T, Error>;
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Request {
    pub version: u32,
    pub state: StateSnapshot,
    #[serde(default)]
    pub services: serde_json::Value,
    #[serde(default)]
    /// Shorthand logical key presses, optionally prefixed by modifiers such as
    /// `Alt+ArrowLeft`. The protocol normalizes these into `KeyEvent`.
    pub keys: Vec<String>,
    /// Current hovered control by logical identity; persistent across settle passes.
    #[serde(default)]
    pub hovered: Option<Vec<PathKey>>,
    /// Full fallback keyboard events, including modifiers and physical codes.
    #[serde(default)]
    pub key_events: Vec<KeyEvent>,
    #[serde(default)]
    pub viewport: Option<[f32; 2]>,
    #[serde(default)]
    pub window_occluded: bool,
    #[serde(default)]
    pub display_preferences: plico::DisplayPreferences,
    #[serde(default)]
    pub clicks: Vec<Vec<PathKey>>,
    #[serde(default)]
    pub values: Vec<(Vec<PathKey>, f64)>,
    #[serde(default)]
    pub time: plico::FrameTime,
    #[serde(default)]
    pub scroll_viewports: Vec<(Vec<PathKey>, [f32; 2])>,
    /// The module retains its application instance: skip the per-frame state
    /// serialize/deserialize roundtrip. Full frames (events, activation) still
    /// exchange state for crash-safe recovery across a split host boundary.
    #[serde(default)]
    pub lean: bool,
    /// Continue this module's UI-thread session; state is only a recovery checkpoint.
    #[serde(default)]
    pub resume: bool,
    /// Read the current checkpoint without running application code.
    #[serde(default)]
    pub checkpoint: bool,
    /// Submission counts already committed before restoring input buffers.
    #[serde(default)]
    pub text_baselines: Vec<(Vec<PathKey>, u64)>,
    /// Host-edited native input content by logical path: text and submit
    /// counter. Applied to the module-side application buffers before
    /// declarations run.
    #[serde(default)]
    pub texts: Vec<(Vec<PathKey>, String, u64)>,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            version: PROTOCOL_VERSION,
            state: StateSnapshot::default(),
            services: serde_json::Value::Null,
            clicks: Vec::new(),
            keys: Vec::new(),
            hovered: None,
            key_events: Vec::new(),
            viewport: None,
            window_occluded: false,
            display_preferences: Default::default(),
            values: Vec::new(),
            time: Default::default(),
            scroll_viewports: Vec::new(),
            lean: false,
            resume: false,
            checkpoint: false,
            text_baselines: Vec::new(),
            texts: Vec::new(),
        }
    }
}
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    pub version: u32,
    pub state: StateSnapshot,
    pub theme: Theme,
    pub nodes: Vec<ViewNode>,
    pub reset: Option<String>,
    #[serde(default)]
    pub commands: Vec<serde_json::Value>,
    #[serde(default)]
    pub key_handled: bool,
    #[serde(default)]
    pub requests: plico::Changes,
    /// Path-addressed input events no declaration consumed, so drift after an
    /// edit is visible to the host instead of silently dropping input.
    #[serde(default)]
    pub unmatched_events: usize,
    /// Native input state for host display: logical path, buffer revision and
    /// content. Secret buffers withhold content (None).
    #[serde(default)]
    pub texts: Vec<(Vec<PathKey>, Option<String>, u64)>,
    #[serde(default)]
    pub text_hints: Vec<(Vec<PathKey>, String)>,
}
/// Local adapter: an `App` driven by the engine's settle loop.
struct AppView<'a, A: App>(&'a mut A);
impl<A: App> plico::View for AppView<'_, A> {
    fn theme(&self) -> plico::Theme {
        App::theme(self.0)
    }
    fn show(&mut self, ui: &mut plico::UiContext<'_>) {
        App::show(self.0, ui)
    }
}
/// Application root with ordinary Rust state and host events.
/// Its `show` and `theme` methods are the ordinary application UI surface.
pub trait App {
    /// React to resume, suspension or memory pressure. Return true when the UI needs rebuilding.
    fn on_app_lifecycle(&mut self, _event: plico::AppLifecycleEvent) -> bool {
        false
    }
    fn set_frame_time(&mut self, _time: plico::FrameTime) {}
    /// Window-local fallback after focused controls/IME decline a key.
    fn on_key_event(&mut self, _key: &KeyEvent) -> bool {
        false
    }
    fn show(&mut self, ui: &mut UiContext<'_>);
    fn theme(&self) -> Theme {
        Theme::default()
    }
}

/// Private value-protocol hooks layered underneath the public application lifecycle.
pub(crate) trait ProtocolApp: App {
    fn set_services(&mut self, _snapshot: serde_json::Value) -> Result<()> {
        Ok(())
    }
    fn take_service_commands(&mut self) -> Result<Vec<serde_json::Value>> {
        Ok(Vec::new())
    }
}

#[derive(Default, Serialize, serde::Deserialize)]
#[serde(transparent)]
struct PlainModule<A>(A);

impl<A: App> App for PlainModule<A> {
    fn on_app_lifecycle(&mut self, event: plico::AppLifecycleEvent) -> bool {
        self.0.on_app_lifecycle(event)
    }
    fn set_frame_time(&mut self, time: plico::FrameTime) {
        self.0.set_frame_time(time);
    }
    fn on_key_event(&mut self, key: &KeyEvent) -> bool {
        self.0.on_key_event(key)
    }
    fn show(&mut self, ui: &mut UiContext<'_>) {
        self.0.show(ui);
    }
    fn theme(&self) -> Theme {
        self.0.theme()
    }
}

fn logical_key_press(key: &str) -> KeyEvent {
    let mut logical = key;
    let mut modifiers = Modifiers::empty();
    while let Some((prefix, rest)) = logical.split_once('+') {
        let modifier = match prefix {
            "Shift" => Modifiers::SHIFT,
            "Control" | "Ctrl" => Modifiers::CONTROL,
            "Alt" | "Option" => Modifiers::ALT,
            "Meta" | "Command" | "Cmd" => Modifiers::META,
            _ => {
                modifiers = Modifiers::empty();
                logical = key;
                break;
            }
        };
        if rest.is_empty() {
            modifiers = Modifiers::empty();
            logical = key;
            break;
        }
        modifiers |= modifier;
        logical = rest;
    }
    KeyEvent::logical(KeyPhase::Down, logical, modifiers)
}

impl<A: App> ProtocolApp for PlainModule<A> {}

struct Session<A> {
    app: A,
    engine: Engine,
}

pub fn render<A: App + Default + Serialize + DeserializeOwned + 'static>(
    request: Request,
) -> Result<Frame> {
    render_protocol::<PlainModule<A>>(request)
}

pub(crate) fn render_protocol<A: ProtocolApp + Default + Serialize + DeserializeOwned + 'static>(
    request: Request,
) -> Result<Frame> {
    snafu::ensure!(
        request.version == PROTOCOL_VERSION,
        ProtocolSnafu {
            actual: request.version
        }
    );
    // One application session per module/UI thread. Only serialized values cross
    // the split-host boundary.
    thread_local! {
        static RETAINED: std::cell::RefCell<Option<Box<dyn std::any::Any>>> =
            std::cell::RefCell::new(None);
    }
    let retained = RETAINED.with(std::cell::RefCell::take);
    let continuing = request.resume || request.lean || request.checkpoint;
    let retained = if continuing {
        retained.and_then(|session| session.downcast::<Session<A>>().ok())
    } else {
        None
    };
    let fresh = retained.is_none();
    let (mut session, mut reset) = if let Some(session) = retained {
        (session, None)
    } else {
        snafu::ensure!(
            !request.lean && !request.checkpoint,
            ModuleSnafu {
                message: "session request arrived without retained application state"
            }
        );
        let (app, mut reset) = if request.state.is_empty() {
            (A::default(), None)
        } else {
            match request.state.decode() {
                Ok(app) => (app, None),
                Err(error) => (A::default(), Some(error.to_string())),
            }
        };
        let mut engine = Engine::default();
        match request.state.persisted() {
            Ok(Some(storage)) => {
                if let Err(error) = engine.restore_persisted(storage) {
                    reset = Some(format!("persistent UI state reset: {error}"));
                }
            }
            Ok(None) => {}
            Err(error) => reset = Some(format!("invalid checkpoint: {error}")),
        }
        (Box::new(Session { app, engine }), reset)
    };
    let mut key_handled = false;
    if !request.checkpoint {
        let Session { app, engine } = session.as_mut();
        engine.set_window_occluded(request.window_occluded);
        engine.set_display_preferences(request.display_preferences);
        engine.set_hovered_path(request.hovered);
        app.set_services(request.services)?;
        app.set_frame_time(request.time);
        for key in &request.key_events {
            if key.phase == KeyPhase::Down && !key.synthetic {
                key_handled |= app.on_key_event(key);
            }
        }
        for key in &request.keys {
            key_handled |= app.on_key_event(&logical_key_press(key));
        }
        if let Some([width, height]) = request.viewport {
            engine.set_viewport(width, height).context(FrameSnafu)?;
        }
        engine.set_time(request.time);
        engine.set_scroll_viewport_paths(request.scroll_viewports);
        // Only a fresh session needs a registration pass. Queue clicks afterwards:
        // controls must never act on pre-edit text in that pass.
        if fresh && !request.texts.is_empty() {
            engine.set_theme(app.theme());
            engine
                .frame_declarations(|ui| app.show(ui))
                .context(FrameSnafu)?;
        }
        for (path, count) in request.text_baselines {
            if fresh {
                engine.restore_input_submit(&path, count);
            }
        }
        for (path, content, submitted) in request.texts {
            if let Some((_, buffer)) = engine.input_bindings().find(|(p, _)| *p == path) {
                // Secret editors are explicitly unavailable in the dev transport.
                if buffer.is_secret() {
                    continue;
                }
                if buffer.text().as_deref() != Some(content.as_str()) {
                    buffer.set(Zeroizing::new(content));
                }
                // Native frames coalesce submission into one response, while advancing
                // the absolute counter in O(1), never looping on untrusted counts.
                buffer.restore_submit_count(submitted.max(buffer.submitted_count()));
            }
        }
        for (path, value) in request.values {
            engine.queue_value_path(path, value);
        }
        for path in request.clicks {
            engine.queue_click_path(path);
        }
        engine
            .declare_until_settled(&mut AppView(app))
            .map_err(|source| match source {
                plico::FrameError::DidNotSettle => Error::DidNotSettle,
                source => Error::Frame { source },
            })?;
    }
    let Session { app, engine } = session.as_mut();
    let commands = if request.checkpoint {
        Vec::new()
    } else {
        app.take_service_commands()?
    };
    let unmatched = engine.take_unmatched_paths();
    let texts = engine
        .input_bindings()
        .map(|(path, buffer)| (path, buffer.text(), buffer.revision()))
        .collect();
    let text_hints = engine
        .input_bindings()
        .filter_map(|(path, _)| {
            engine
                .input_hint_path(&path)
                .map(|hint| (path, hint.to_string()))
        })
        .collect();
    let state = if request.lean {
        StateSnapshot::default()
    } else {
        let storage = engine.persisted_snapshot().context(StorageSnafu)?;
        StateSnapshot::encode_session(app, storage).context(CheckpointSnafu)?
    };
    let resets = engine.take_persisted_resets();
    if !resets.is_empty() {
        let detail = format!("persistent slots reset: {}", resets.join("; "));
        reset = Some(match reset {
            Some(previous) => format!("{previous}; {detail}"),
            None => detail,
        });
    }
    let frame = Frame {
        version: PROTOCOL_VERSION,
        state,
        theme: app.theme(),
        nodes: engine.snapshot(),
        reset,
        commands,
        key_handled,
        requests: engine.changes() & plico::Changes::ANIMATE,
        unmatched_events: unmatched.clicks.len() + unmatched.values.len(),
        texts,
        text_hints,
    };
    // This consumer sends complete snapshots, not a retained backend journal.
    // Keep a persistent module Engine from accumulating every unmounted virtual row.
    drop(engine.drain_removed());
    // Error/panic paths drop the entire in-progress session. Only successful work is retained.
    RETAINED.with(|slot| *slot.borrow_mut() = Some(session));
    Ok(frame)
}
