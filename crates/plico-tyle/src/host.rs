//! Host capabilities. No implicit clipboard, file, window or keyboard access.
use crate::{NativeComponents, ScriptError, tyle_widget};
use plico::{Shortcut, WindowCommand};
use plico_tree::{
    Ui,
    widgets::{DragEnd, drag_area},
};
use std::{collections::HashMap, rc::Rc};

/// A request made on real button activation. A host can queue, decline or
/// translate it. Clipboard reads never put clipboard contents into the VM.
#[derive(Debug, PartialEq, Eq)]
pub enum UiRequest {
    Window(WindowCommand),
    Copy(String),
    Paste,
}

/// Supply via `ui.provide(Rc::clone(&host), ...)`. Only explicitly supplied
/// shortcut groups can be installed. The callback receives requests on the UI thread.
#[derive(Default)]
pub struct UiHost {
    pub shortcuts: HashMap<String, &'static [Shortcut]>,
    pub request: Option<Rc<dyn Fn(UiRequest)>>,
}

#[derive(tyle::Tyle)]
pub(crate) enum UiCommand {
    Minimize,
    ToggleMaximized,
    ToggleFullscreen,
    Close,
    SetTitle(String),
    Copy(String),
    Paste,
    Announce(String),
}

impl UiCommand {
    pub(crate) fn activate(&self, ui: &mut Ui<'_>) {
        if let Self::Announce(text) = self {
            ui.announce(text);
            return;
        }
        let Some(request) = ui
            .env::<Rc<UiHost>>()
            .and_then(|host| host.request.as_ref())
        else {
            return;
        };
        request(match self {
            Self::Copy(text) => UiRequest::Copy(text.clone()),
            Self::Paste => UiRequest::Paste,
            Self::Minimize => UiRequest::Window(WindowCommand::Minimize),
            Self::ToggleMaximized => UiRequest::Window(WindowCommand::ToggleMaximized),
            Self::ToggleFullscreen => UiRequest::Window(WindowCommand::ToggleFullscreen),
            Self::Close => UiRequest::Window(WindowCommand::Close),
            Self::SetTitle(title) => UiRequest::Window(WindowCommand::SetTitle(title.clone())),
            Self::Announce(_) => return,
        });
    }
}

#[tyle_widget(factory = with_shortcuts)]
fn shortcuts(ui: &mut Ui, group: &str, prefix: &str) -> Option<String> {
    let bindings = *ui.env::<Rc<UiHost>>()?.shortcuts.get(group)?;
    let chosen = ui.scoped_shortcuts(bindings)?;
    let index = bindings.iter().position(|b| *b == chosen)?;
    Some(format!("{prefix}{index}"))
}

#[tyle_widget(factory = with_environment)]
fn environment(ui: &mut Ui, prefix: &str) -> Option<String> {
    let snapshot = (
        ui.viewport_size(),
        ui.theme().is_dark(),
        ui.display_preferences().reduce_motion,
        ui.window_maximized(),
        ui.window_fullscreen(),
        ui.window_occluded(),
        ui.safe_area(),
    );
    ui.local(
        || None,
        |last, _| {
            if *last == Some(snapshot) {
                return None;
            }
            *last = Some(snapshot);
            let ([w, h], dark, reduced, maximized, fullscreen, occluded, insets) = snapshot;
            Some(format!(
                "{prefix}{w},{h},{dark},{reduced},{maximized},{fullscreen},{occluded},{},{},{},{}",
                insets.top, insets.right, insets.bottom, insets.left
            ))
        },
    )
}

#[derive(tyle::Tyle)]
struct DragOptions {
    label: String,
    width: f32,
    height: f32,
    prefix: String,
}

impl NativeComponents {
    pub fn with_drag_area(mut self) -> Result<Self, ScriptError> {
        self.register_container("drag_area", |ui, props: &DragOptions, body| {
            let event = drag_area(&props.label)
                .size(props.width, props.height)
                .activate_on_click()
                .show(ui, body);
            let (dx, dy) = event.delta;
            if event.started.is_none()
                && !event.clicked
                && event.ended.is_none()
                && (dx, dy) == (0., 0.)
            {
                return None;
            }
            let end = match event.ended {
                None => "move",
                Some(DragEnd::Cancelled) => "cancel",
                Some(DragEnd::Released) => "release",
            };
            Some(format!(
                "{}{end},{dx},{dy},{},{}",
                props.prefix,
                event.started.is_some(),
                event.clicked
            ))
        })?;
        Ok(self)
    }
}

/// A UI-thread renderer. Only the action returned by the host crosses into Tyle.
pub type UiSlot = Rc<dyn Fn(&mut Ui<'_>) -> Option<String>>;

/// Named host-owned subtrees scoped with `ui.provide(Rc::clone(&slots), ...)`.
/// Grant only slots that this script may mount, including repeated mounts.
#[derive(Default)]
pub struct UiSlots(pub HashMap<String, UiSlot>);

#[tyle_widget(factory = with_host_slot)]
fn host_slot(ui: &mut Ui, name: &str) -> Option<String> {
    let render = ui.env::<Rc<UiSlots>>()?.0.get(name)?.clone();
    render(ui)
}
