//! Sessions own tabs. Layout changes never transfer ownership of a running shell.
mod chrome;
mod demo;
mod find;
mod palette;
mod persistent;
mod view;
use plico_desktop::{EffectQueue, WakeCallback, WindowBackground, WindowOptions};
use plico_terminal::{TerminalColor, TerminalEvent, TerminalWidget};
use plico_tree::prelude::*;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(usage_rs::Cli)]
#[usage(bin = "nex", about = "A Plico split terminal")]
struct Args {
    /// Show a synthetic workspace without launching processes.
    #[usage(long)]
    demo: bool,
    /// Restore a named workspace via tmux (Unix).
    #[usage(long)]
    workspace: Option<String>,
    #[usage(long)]
    light: bool,
    /// Capture the synthetic workspace as a PNG.
    #[usage(long)]
    capture: Option<String>,
}

#[derive(Debug, snafu::Snafu)]
pub enum Error {
    #[snafu(display("Cannot open workspace: {source}"))]
    Restore { source: std::io::Error },
    #[snafu(display("Cannot start terminal: {source}"))]
    Desktop { source: plico_desktop::DesktopError },
    #[snafu(display("Cannot capture demo: {source}"))]
    Capture { source: plico_desktop::CaptureError },
}

pub fn run() -> Result<(), Error> {
    use snafu::ResultExt;
    let opts = Args::parse();
    let mut app = Workspace::new(opts.demo || opts.capture.is_some(), opts.light);
    if let Some(path) = opts.capture {
        // Offscreen captures have no desktop compositor behind them.
        app.glass.enabled = false;
        let mut source = TreeSource::new(app);
        plico_desktop::capture(
            &mut source,
            plico_desktop::CaptureOptions {
                width: 1200,
                height: 800,
                ..Default::default()
            },
        )
        .and_then(|frame| frame.write_png(path))
        .context(CaptureSnafu)?;
        return Ok(());
    }
    if !opts.demo {
        if let Some(name) = opts.workspace {
            app.restore(&name).context(RestoreSnafu)?;
        } else {
            app.load_glass_preferences();
        }
    }
    plico_desktop::run_tree_with_services(
        app,
        WindowOptions::new()
            .title("Nex · Plico")
            .initial_inner_size(1200, 800)
            .min_inner_size(640, 380)
            .background(WindowBackground::Blurred)
            .decorations(false)
            .linux_csd(cfg!(target_os = "linux"))
            .corner_radius(16),
        plico_desktop::DesktopServices::interactive()
            .clipboard()
            .open_url(),
    )
    .context(DesktopSnafu)?;
    Ok(())
}

type Id = u64;
struct Pane {
    terminal: Rc<RefCell<TerminalWidget>>,
    title: String,
    rev: u64,
    status: Option<String>,
    ended: bool,
    cwd: Option<String>,
}
impl Pane {
    fn configure(&mut self, light: bool, font: f32) {
        let mut t = self.terminal.borrow_mut();
        let (fg, bg) = if light {
            ([34, 38, 43], [255, 255, 255])
        } else {
            ([225, 234, 241], [24, 26, 28])
        };
        t.set_default_colors(
            TerminalColor::rgb(fg[0], fg[1], fg[2]),
            TerminalColor::rgb(bg[0], bg[1], bg[2]),
        );
        t.set_transparent_background(true);
        t.set_font_size(font);
        t.set_line_height(Some(font + 3.));
        self.rev += 1;
    }
    fn poll(&mut self) -> bool {
        let mut t = self.terminal.borrow_mut();
        let mut dirty = t.poll_native_events();
        while let Some(ev) = t.take_event() {
            dirty = true;
            match ev {
                TerminalEvent::Exit => {
                    self.ended = true;
                    self.status = Some("Exited".into());
                }
                TerminalEvent::TitleChange {
                    title: Some(title), ..
                } if !title.is_empty() => self.title = title,
                TerminalEvent::CurrentDirectoryChange { path } => self.cwd = Some(path),
                TerminalEvent::Bell => self.status = Some("Bell".into()),
                TerminalEvent::Progress { progress, .. } => {
                    self.status = progress.map(|p| format!("{p}%"))
                }
                _ => {}
            }
        }
        if dirty {
            self.rev += 1;
        }
        dirty
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
enum Layout {
    Leaf(Id),
    Split {
        down: bool,
        ratio: std::cell::Cell<f32>,
        a: Box<Layout>,
        b: Box<Layout>,
    },
}
impl Layout {
    fn pair(a: Self, b: Self, down: bool, ratio: f32) -> Self {
        Self::Split {
            down,
            ratio: ratio.into(),
            a: Box::new(a),
            b: Box::new(b),
        }
    }
    fn first(&self) -> Id {
        match self {
            Self::Leaf(id) => *id,
            Self::Split { a, .. } => a.first(),
        }
    }
    fn split(&mut self, target: Id, new: Id, down: bool) -> bool {
        match self {
            Self::Leaf(id) if *id == target => {
                *self = Self::pair(Self::Leaf(target), Self::Leaf(new), down, 50.);
                true
            }
            Self::Leaf(_) => false,
            Self::Split { a, b, .. } => a.split(target, new, down) || b.split(target, new, down),
        }
    }
    fn remove(&mut self, target: Id) -> Option<Id> {
        let Self::Split { a, b, .. } = self else {
            return None;
        };
        let sibling = match (&**a, &**b) {
            (Self::Leaf(id), _) if *id == target => b,
            (_, Self::Leaf(id)) if *id == target => a,
            _ => return a.remove(target).or_else(|| b.remove(target)),
        };
        *self = std::mem::replace(sibling.as_mut(), Self::Leaf(target));
        Some(self.first())
    }
    fn visit(&self, f: &mut impl FnMut(Id)) {
        match self {
            Self::Leaf(id) => f(*id),
            Self::Split { a, b, .. } => {
                a.visit(f);
                b.visit(f);
            }
        }
    }
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Tab {
    id: Id,
    group: Id,
    session: String,
    name: Option<String>,
    layout: Layout,
    active: Id,
    zoom: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Dialog {
    Commands,
    Settings,
    Activity,
    Rename,
}
#[derive(Clone, Copy)]
enum Action {
    Select(Id),
    New(bool),
    CloseTab(Id),
    Split(Id, bool),
    Zoom(Id),
    Find,
    Close(Id),
    SelectPane(Id),
    Focus(Id),
    Sidebar,
    Dialog(Dialog),
    Light,
    Font(f32),
    Rename,
    Cancel,
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct GlassSettings {
    #[serde(rename = "glass")]
    enabled: bool,
    window_opacity: f64,
    terminal_opacity: f64,
}

impl Default for GlassSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            window_opacity: 65.,
            terminal_opacity: 45.,
        }
    }
}

struct Workspace {
    store: Option<persistent::Store>,
    tabs: Vec<Tab>,
    current: usize,
    panes: HashMap<Id, Pane>,
    next: Id,
    sidebar: bool,
    width: f32,
    light: bool,
    glass: GlassSettings,
    saved_glass: Option<GlassSettings>,
    font: f32,
    demo: bool,
    wake: Option<WakeCallback>,
    focus: bool,
    choice: usize,
    find: Option<find::Find>,
    dialog: Option<Dialog>,
    last_dialog: Option<Dialog>,
    input: String,
    autofocus: bool,
    effects: EffectQueue,
}
impl Workspace {
    fn new(demo: bool, light: bool) -> Self {
        let mut app = Self {
            store: None,
            tabs: vec![],
            current: 0,
            panes: HashMap::new(),
            next: 1,
            sidebar: true,
            width: 260.,
            light,
            glass: GlassSettings::default(),
            saved_glass: None,
            font: 13.,
            demo,
            wake: None,
            focus: true,
            choice: 0,
            find: None,
            dialog: None,
            last_dialog: None,
            input: String::new(),
            autofocus: false,
            effects: EffectQueue::default(),
        };
        if demo {
            app.populate()
        } else {
            app.add_tab(true);
        }
        app
    }
    fn pane(&mut self, cwd: Option<String>) -> Id {
        let id = self.next;
        self.next += 1;
        let mut t = if self.demo {
            TerminalWidget::headless(100, 48)
        } else {
            TerminalWidget::lazy_default_shell()
        };
        if let Some(store) = &self.store {
            store.attach(&mut t, id, cwd.clone());
        } else if !self.demo && cwd.is_some() {
            t.configure_launch(None, vec![], cwd.clone());
        }
        t.set_app_shortcuts(view::KEYS);
        t.set_keep_alive_on_unmount(true);
        t.set_sync_window_title(false);
        if let Some(w) = &self.wake {
            t.install_native_wake(w.clone());
        }
        let mut pane = Pane {
            terminal: Rc::new(RefCell::new(t)),
            title: "Shell".into(),
            status: None,
            rev: 0,
            ended: false,
            cwd,
        };
        pane.configure(self.light, self.font);
        self.panes.insert(id, pane);
        id
    }
    fn add_tab(&mut self, new_session: bool) {
        let cwd = if new_session {
            None
        } else {
            self.panes[&self.tabs[self.current].active].cwd.clone()
        };
        let id = self.pane(cwd);
        let (group, session, index) = if new_session {
            (id, format!("Session {id}"), self.tabs.len())
        } else {
            let t = &self.tabs[self.current];
            (t.group, t.session.clone(), self.current + 1)
        };
        self.tabs.insert(
            index,
            Tab {
                id,
                session,
                group,
                layout: Layout::Leaf(id),
                name: None,
                active: id,
                zoom: false,
            },
        );
        self.current = index;
        self.focus = true;
    }
    fn close_tab(&mut self, id: Id) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        self.tabs.remove(i).layout.visit(&mut |p| {
            if let Some(store) = &self.store {
                store.close(p);
            }
            self.panes.remove(&p);
        });
        if self.tabs.is_empty() {
            self.add_tab(true);
        } else if i < self.current || self.current == self.tabs.len() {
            self.current -= 1;
        }
    }
    fn apply(&mut self, action: Action) {
        if !matches!(action, Action::Find) {
            self.close_find();
        }
        let updating_settings = self.dialog == Some(Dialog::Settings)
            && matches!(action, Action::Light | Action::Font(_));
        if !updating_settings {
            self.dialog = None;
        }
        self.focus = !updating_settings;
        let i = self.current;
        match action {
            Action::Select(id) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
                    self.current = index;
                }
            }
            Action::Find => {
                self.focus = false;
                self.find
                    .get_or_insert_with(|| find::Find::new(self.tabs[i].active))
                    .focus = true;
            }
            Action::New(group) => self.add_tab(group),
            Action::CloseTab(id) => self.close_tab(id),
            Action::Split(id, down) => {
                let new = self.pane(self.panes[&id].cwd.clone());
                let tab = &mut self.tabs[i];
                if tab.layout.split(id, new, down) {
                    tab.active = new;
                    tab.zoom = false;
                } else {
                    self.panes.remove(&new);
                }
            }
            Action::Close(id) => {
                let tab = &mut self.tabs[i];
                if let Some(next) = tab.layout.remove(id) {
                    if let Some(store) = &self.store {
                        store.close(id);
                    }
                    self.panes.remove(&id);
                    if tab.active == id {
                        tab.active = next;
                    }
                    tab.zoom = false;
                } else if tab.active == id {
                    let key = tab.id;
                    self.close_tab(key);
                }
            }
            Action::SelectPane(id) => self.tabs[i].active = id,
            Action::Focus(id) => {
                self.tabs[i].active = id;
                self.focus = false;
            }
            Action::Zoom(id) => {
                self.tabs[i].active = id;
                self.tabs[i].zoom = !self.tabs[i].zoom;
            }
            Action::Sidebar => self.sidebar = !self.sidebar,
            Action::Dialog(kind) => {
                self.choice = 0;
                self.dialog = Some(kind);
                self.last_dialog = Some(kind);
                self.focus = false;
                self.autofocus = true;
                self.input = if kind == Dialog::Rename {
                    self.tabs[i].session.clone()
                } else {
                    String::new()
                };
            }
            Action::Light | Action::Font(_) => {
                if let Action::Font(delta) = action {
                    self.font = (self.font + delta).clamp(9., 28.);
                } else {
                    self.light = !self.light;
                }
                for p in self.panes.values_mut() {
                    p.configure(self.light, self.font);
                }
            }
            Action::Rename => {
                let group = self.tabs[i].group;
                if !self.input.trim().is_empty() {
                    for tab in self.tabs.iter_mut().filter(|t| t.group == group) {
                        tab.session = self.input.trim().into();
                    }
                }
            }
            Action::Cancel => {}
        }
    }
}
#[cfg(test)]
mod tests;
