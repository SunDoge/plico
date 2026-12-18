mod storage;

use super::{Answer, EffectResult, FileDialog, KeyEvent, KeyPhase, WindowOptions};
use crate::DialogFilter;
use plico_renderer::{Modifiers, WakeCallback};
use plico_tree::prelude::*;
use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};
use storage::{Entry, Job, Mode, Output};

pub(super) struct Picker {
    mode: Mode,
    directory: PathBuf,
    address: String,
    name: String,
    entries: Vec<Entry>,
    visible: Vec<usize>,
    selected: BTreeSet<usize>,
    show_hidden: bool,
    filters: Vec<DialogFilter>,
    filter: usize,
    focus_address: bool,
    reveal_top: bool,
    loaded: bool,
    status: Option<String>,
    overwrite: Option<PathBuf>,
    answer: Answer,
    dark: bool,
    wake: Option<WakeCallback>,
    job: Option<Receiver<io::Result<Output>>>,
}

impl Picker {
    pub(super) fn new(request: FileDialog, answer: Answer, dark: bool) -> (WindowOptions, Self) {
        let (mode, title, initial, name, mut filters) = match request {
            FileDialog::Open(r) => (
                Mode::Open {
                    multiple: r.multiple,
                },
                r.title,
                r.directory,
                None,
                r.filters,
            ),
            FileDialog::Save(r) => (Mode::Save, r.title, r.directory, r.default_name, r.filters),
            FileDialog::Directory(r) => (Mode::Directory, r.title, r.directory, None, Vec::new()),
        };
        let title = title.filter(|title| !title.is_empty()).unwrap_or_else(|| {
            match mode {
                Mode::Open { .. } => "Open File",
                Mode::Save => "Save File",
                Mode::Directory => "Select Folder",
            }
            .into()
        });
        let directory = initial
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|dir| !dir.is_empty())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| PathBuf::from("."));
        filters.retain(|item| !item.name.is_empty() && !item.extensions.is_empty());
        let options = WindowOptions::new()
            .title(title)
            .initial_inner_size(640, 450)
            .resizable(false);
        (
            options,
            Self {
                mode,
                address: directory.to_string_lossy().into_owned(),
                directory,
                name: name.unwrap_or_default(),
                entries: Vec::new(),
                visible: Vec::new(),
                selected: BTreeSet::new(),
                show_hidden: false,
                filters,
                filter: 0,
                focus_address: false,
                reveal_top: false,
                loaded: false,
                status: None,
                overwrite: None,
                answer,
                dark,
                wake: None,
                job: None,
            },
        )
    }

    fn start(&mut self, job: Job) {
        let Some(wake) = self.wake.clone() else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        let (send, receive) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name("plico-file-picker".into())
            .spawn(move || {
                if send.send(job.run()).is_ok() {
                    wake();
                }
            }) {
            Ok(_) => {
                self.job = Some(receive);
                self.status = None;
            }
            Err(error) => self.status = Some(error.to_string()),
        }
    }

    fn visit(&mut self, path: PathBuf, allow_file: bool) {
        self.overwrite = None;
        self.start(Job::Visit { path, allow_file });
    }

    fn visit_address(&mut self) {
        if self.address.is_empty() {
            self.status = Some("Enter a path".into());
            return;
        }
        let path = Path::new(&self.address);
        let path = if path.is_absolute() || !self.loaded {
            path.to_owned()
        } else {
            self.directory.join(path)
        };
        self.visit(path, matches!(self.mode, Mode::Open { .. }));
    }

    fn update_visible(&mut self) {
        let filter = self.filters.get(self.filter);
        let eligible = |entry: &Entry| {
            if entry.hidden && !self.show_hidden {
                return false;
            }
            if entry.directory {
                return true;
            }
            if self.mode == Mode::Directory {
                return false;
            }
            filter.is_none_or(|filter| {
                filter.extensions.iter().any(|extension| {
                    extension.is_empty()
                        || extension == "*"
                        || entry
                            .name
                            .len()
                            .checked_sub(extension.len() + 1)
                            .and_then(|start| entry.name.get(start..))
                            .and_then(|suffix| suffix.strip_prefix('.'))
                            .is_some_and(|actual| actual.eq_ignore_ascii_case(extension))
                })
            })
        };
        self.visible.clear();
        self.visible.extend(
            self.entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| eligible(entry).then_some(index)),
        );
        self.selected
            .retain(|index| self.visible.binary_search(index).is_ok());
        self.reveal_top = true;
    }

    fn activate(&mut self, index: usize) {
        let entry = &self.entries[index];
        if entry.directory {
            self.visit(entry.path.clone(), false);
        } else if self.mode == Mode::Save {
            self.name.clone_from(&entry.name);
            self.overwrite = None;
        } else {
            if !self.selected.remove(&index) {
                if self.mode == (Mode::Open { multiple: false }) {
                    self.selected.clear();
                }
                self.selected.insert(index);
            }
        }
    }

    fn confirm(&mut self) {
        if !self.loaded || self.job.is_some() {
            return;
        }
        match self.mode {
            Mode::Open { .. } if !self.selected.is_empty() => {
                self.start(Job::Open(
                    self.selected
                        .iter()
                        .map(|&index| self.entries[index].path.clone())
                        .collect(),
                ));
            }
            Mode::Open { .. } => {}
            Mode::Directory => self.start(Job::Directory(self.directory.clone())),
            Mode::Save => {
                let Some(name) = storage::save_name(&self.name) else {
                    self.status = Some("Enter a file name without a path".into());
                    return;
                };
                let path = self.directory.join(name);
                let approved = self.overwrite.as_ref() == Some(&path);
                self.start(Job::Save { path, approved });
            }
        }
    }

    fn complete(&self, paths: Option<Vec<String>>) {
        *self.answer.borrow_mut() = Some(EffectResult::DialogPaths(paths));
    }
}

#[test]
fn file_filter_keeps_directories_and_prunes_hidden_selections() {
    use crate::OpenDialogRequest;
    let (_, mut picker) = Picker::new(
        FileDialog::Open(OpenDialogRequest {
            multiple: true,
            filters: vec![DialogFilter {
                name: "Archive".into(),
                extensions: vec!["tar.gz".into()],
            }],
            ..Default::default()
        }),
        Answer::default(),
        false,
    );
    picker.entries = [
        ("folder", true),
        (".hidden.tar.gz", false),
        ("first.TAR.GZ", false),
        ("second.tar.gz", false),
        ("other.gz", false),
    ]
    .into_iter()
    .map(|(name, directory)| Entry {
        path: PathBuf::from(name),
        name: name.into(),
        directory,
        hidden: name.starts_with('.'),
    })
    .collect();
    picker.show_hidden = true;
    picker.update_visible();
    assert_eq!(picker.visible, [0, 1, 2, 3]);
    for index in [1, 2, 3] {
        picker.activate(index);
    }
    picker.show_hidden = false;
    picker.update_visible();
    assert_eq!(picker.visible, [0, 2, 3]);
    assert_eq!(picker.selected.into_iter().collect::<Vec<_>>(), [2, 3]);
}

impl TreeView for Picker {
    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        if self.wake.replace(wake).is_none() {
            self.visit(self.directory.clone(), false);
        }
    }

    fn poll_updates(&mut self) -> bool {
        let result = match self.job.as_ref().map(Receiver::try_recv) {
            Some(Ok(result)) => result,
            Some(Err(TryRecvError::Disconnected)) => {
                Err(io::Error::other("File operation stopped"))
            }
            _ => return false,
        };
        self.job = None;
        match result {
            Ok(Output::Listing(path, entries)) => {
                self.address = path.to_string_lossy().into_owned();
                self.directory = path;
                self.entries = entries;
                self.selected.clear();
                self.loaded = true;
                self.update_visible();
            }
            Ok(Output::Chosen(paths)) => self.complete(Some(paths)),
            Ok(Output::Overwrite(path)) => self.overwrite = Some(path),
            Err(error) => self.status = Some(error.to_string()),
        }
        true
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let busy = self.job.is_some();
        let parent = self
            .directory
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .map(Path::to_owned);
        let mut entry = None;
        let mut go = false;
        let mut up = false;
        let mut confirm = false;
        let mut filter_changed = false;
        let primary = match self.mode {
            Mode::Open { .. } => "Open",
            Mode::Save if self.overwrite.is_some() => "Replace",
            Mode::Save => "Save",
            Mode::Directory => "Select Folder",
        };
        column().size_full().padding(18.).gap(10.).show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .show(ui, |ui| {
                    up = button("Up")
                        .disabled(busy || parent.is_none())
                        .show(ui)
                        .clicked();
                    let (address, response) = text_input("Location", &mut self.address)
                        .grow(1.)
                        .key("location")
                        .show_id(ui);
                    if std::mem::take(&mut self.focus_address) {
                        ui.request_focus(address);
                    }
                    go = response.submitted() | button("Go").disabled(busy).show(ui).clicked();
                });
            let reveal = std::mem::take(&mut self.reveal_top).then_some(0);
            each(self.visible.as_slice())
                .item_height(32.)
                .height(248.)
                .reveal(reveal)
                .key(|&index| self.entries[index].path.as_path())
                .show(ui, |ui, &index| {
                    let item = &self.entries[index];
                    let label = if item.directory {
                        format!("{}/", item.name)
                    } else {
                        item.name.clone()
                    };
                    let button = button(label).width_full().disabled(busy);
                    let button = if self.selected.contains(&index) {
                        button.primary()
                    } else {
                        button.ghost()
                    };
                    if button.show(ui).clicked() {
                        entry = Some(index);
                    }
                });
            if self.mode == Mode::Save {
                let response = text_input("File name", &mut self.name)
                    .width_full()
                    .show(ui);
                if response.changed() {
                    self.overwrite = None;
                }
                confirm = response.submitted();
            }
            if busy {
                text("Loading…").color(Color::Muted).show(ui);
            } else if let Some(status) = self.status.as_deref() {
                text(status).ellipsis(true).color(Color::Danger).show(ui);
            } else if self.overwrite.is_some() {
                text("A file with this name exists. Replace it?")
                    .color(Color::Warning)
                    .show(ui);
            }
            row()
                .width_full()
                .align(Align::Center)
                .gap(8.)
                .show(ui, |ui| {
                    filter_changed = checkbox("Show hidden", &mut self.show_hidden)
                        .show(ui)
                        .changed();
                    if !self.filters.is_empty() {
                        let options = self
                            .filters
                            .iter()
                            .enumerate()
                            .map(|(index, item)| SelectOption::new(index, index, &item.name))
                            .collect::<Vec<_>>();
                        let before = self.filter;
                        select("File type", &mut self.filter, &options)
                            .width(160.)
                            .show(ui);
                        filter_changed |= before != self.filter;
                    }
                    spacer().grow(1.).show(ui);
                    if button("Cancel").show(ui).clicked() {
                        self.complete(None);
                    }
                    confirm |= button(primary)
                        .primary()
                        .disabled(
                            busy || !self.loaded
                                || (matches!(self.mode, Mode::Open { .. })
                                    && self.selected.is_empty()),
                        )
                        .show(ui)
                        .clicked();
                });
        });
        if filter_changed {
            self.update_visible();
        }
        if up && let Some(parent) = parent {
            self.visit(parent, false);
        } else if go {
            self.visit_address();
        } else if let Some(index) = entry {
            self.activate(index);
        } else if confirm {
            self.confirm();
        }
        if filter_changed || up || go || entry.is_some() || confirm {
            ui.request_rebuild();
        }
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent, _: Duration) -> bool {
        if key.phase != KeyPhase::Down || key.repeat {
            return false;
        }
        match key.key.as_str() {
            "Escape" => self.complete(None),
            "Enter" => self.confirm(),
            "l" | "L" if key.modifiers == Modifiers::CONTROL => self.focus_address = true,
            _ => return false,
        }
        true
    }
}
