//! A native command palette. The catalog is synthetic; application entries are
//! previews, never shell commands.
pub mod icons;
use plico::{InputEdit, SvgAsset};
use plico_desktop::{EffectPayload, EffectQueue, EffectRequest, WindowCommand};
use plico_tree::{fmt, prelude::*};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    All,
    Applications,
    Commands,
}

#[derive(Clone, Copy)]
enum Action {
    Preview,
    Theme,
    Clear,
    Close,
}

struct Entry {
    id: &'static str,
    title: &'static str,
    detail: &'static str,
    keywords: &'static str,
    icon: &'static SvgAsset,
    action: Action,
}

static ENTRIES: &[Entry] = &[
    Entry {
        id: "code",
        title: "Visual Studio Code",
        detail: "代码与项目",
        keywords: "vscode editor code 编辑器 代码",
        icon: &icons::CODE,
        action: Action::Preview,
    },
    Entry {
        id: "terminal",
        title: "Terminal",
        detail: "终端",
        keywords: "terminal shell console 终端",
        icon: &icons::TERMINAL,
        action: Action::Preview,
    },
    Entry {
        id: "files",
        title: "Files",
        detail: "文件与目录",
        keywords: "files folder 文件 目录",
        icon: &icons::FOLDER,
        action: Action::Preview,
    },
    Entry {
        id: "browser",
        title: "Browser",
        detail: "浏览器",
        keywords: "browser web internet 浏览器",
        icon: &icons::GLOBE,
        action: Action::Preview,
    },
    Entry {
        id: "notes",
        title: "Notes",
        detail: "笔记",
        keywords: "notes writing 笔记",
        icon: &icons::NOTEBOOK,
        action: Action::Preview,
    },
    Entry {
        id: "calculator",
        title: "Calculator",
        detail: "计算器",
        keywords: "calculator math 计算器",
        icon: &icons::CALCULATOR,
        action: Action::Preview,
    },
    Entry {
        id: "calendar",
        title: "Calendar",
        detail: "日历",
        keywords: "calendar schedule 日历",
        icon: &icons::CALENDAR,
        action: Action::Preview,
    },
    Entry {
        id: "settings",
        title: "Settings",
        detail: "系统设置",
        keywords: "settings preferences 设置",
        icon: &icons::SETTINGS,
        action: Action::Preview,
    },
    Entry {
        id: "theme",
        title: "切换明暗主题",
        detail: "外观",
        keywords: "theme dark light 主题",
        icon: &icons::SUN_MOON,
        action: Action::Theme,
    },
    Entry {
        id: "clear",
        title: "清除搜索",
        detail: "回到全部结果",
        keywords: "clear reset 清除 搜索",
        icon: &icons::ROTATE_CCW,
        action: Action::Clear,
    },
    Entry {
        id: "close",
        title: "关闭启动器",
        detail: "Escape",
        keywords: "close quit exit 退出 关闭",
        icon: &icons::X,
        action: Action::Close,
    },
];

#[derive(Default)]
struct LauncherModel {
    query: String,
    composing: bool,
    dark: bool,
    category: Category,
    matches: Vec<usize>,
    selected: Option<usize>,
    last_query: String,
    last_category: Category,
    reveal: Option<usize>,
    focus_search: bool,
    feedback: String,
    effects: EffectQueue,
}

impl LauncherModel {
    fn new() -> Self {
        Self {
            dark: true,
            matches: (0..ENTRIES.len()).collect(),
            selected: Some(0),
            last_category: Category::All,
            ..Self::default()
        }
    }

    fn refresh(&mut self) {
        if self.query == self.last_query && self.category == self.last_category {
            return;
        }
        let normalized = self.query.trim().to_lowercase();
        self.matches.clear();
        for (i, entry) in ENTRIES.iter().enumerate() {
            let application = matches!(entry.action, Action::Preview);
            if (self.category == Category::Applications && !application)
                || (self.category == Category::Commands && application)
            {
                continue;
            }
            let matches = normalized.split_whitespace().all(|token| {
                entry.title.to_lowercase().contains(token)
                    || entry.keywords.contains(token)
                    || entry.detail.contains(token)
            });
            if matches {
                self.matches.push(i);
            }
        }
        // Prefix matches first; stable catalog order breaks ties deterministically.
        self.matches
            .sort_by_key(|i| !ENTRIES[*i].title.to_lowercase().starts_with(&normalized));
        self.selected = (!self.matches.is_empty()).then_some(0);
        self.last_query.clone_from(&self.query);
        self.last_category = self.category;
        self.feedback.clear();
        self.reveal = self.selected;
    }

    fn navigate(&mut self, action: InputNavigation) {
        self.focus_search = false;
        if action == InputNavigation::Cancel {
            if !self.query.is_empty() {
                self.query.clear();
                self.refresh();
            } else {
                self.effects
                    .push(EffectPayload::window(WindowCommand::Close));
            }
            return;
        }
        if self.matches.is_empty() {
            return;
        }
        let step = match action {
            InputNavigation::Previous => -1,
            InputNavigation::Next => 1,
            InputNavigation::PageUp => -6,
            InputNavigation::PageDown => 6,
            InputNavigation::EmptyBackspace => return,
            InputNavigation::Cancel => unreachable!(),
        };
        self.selected = Some(
            self.selected
                .unwrap_or(0)
                .saturating_add_signed(step)
                .min(self.matches.len() - 1),
        );
        self.reveal = self.selected;
    }

    fn activate(&mut self, index: usize) {
        let Some(&id) = self.matches.get(index) else {
            return;
        };
        self.selected = Some(index);
        let entry = &ENTRIES[id];
        match entry.action {
            Action::Preview => {
                self.feedback = format!("已预览 {} · 演示不会启动外部程序", entry.title);
            }
            Action::Theme => {
                self.dark = !self.dark;
                self.feedback = "已切换主题".into();
            }
            Action::Clear => {
                self.query.clear();
                self.refresh();
            }
            Action::Close => {
                self.effects
                    .push(EffectPayload::window(WindowCommand::Close));
            }
        }
        self.focus_search = true;
    }
}

pub struct Launcher {
    model: LauncherModel,
}

impl Default for Launcher {
    fn default() -> Self {
        Self {
            model: LauncherModel::new(),
        }
    }
}

impl Launcher {
    pub fn selected_id(&self) -> Option<&'static str> {
        self.model
            .selected
            .and_then(|i| self.model.matches.get(i))
            .map(|i| ENTRIES[*i].id)
    }

    pub fn result_count(&self) -> usize {
        self.model.matches.len()
    }

    pub fn feedback(&self) -> String {
        self.model.feedback.clone()
    }

    pub fn dark(&self) -> bool {
        self.model.dark
    }

    pub fn query_is_empty(&self) -> bool {
        self.model.query.is_empty()
    }

    pub fn query_is_composing(&self) -> bool {
        self.model.composing
    }

    pub fn clear_query(&mut self) {
        self.model.query.clear();
        self.model.refresh();
    }

    pub fn set_category(&mut self, category: Category) {
        self.model.category = category;
        self.model.refresh();
        self.model.focus_search = true;
    }

    pub fn set_dark(&mut self, dark: bool) {
        self.model.dark = dark;
    }

    #[doc(hidden)]
    pub fn select_result(&mut self, index: usize) {
        self.model.selected = Some(index);
        self.model.reveal = Some(index);
    }

    pub fn edit_query(&mut self, edit: InputEdit) {
        match edit {
            InputEdit::Insert(s) => self.model.query.push_str(&s),
            InputEdit::Backspace => {
                self.model.query.pop();
            }
            _ => {}
        }
        self.model.refresh();
    }
}

#[rustfmt::skip]
#[component]
fn application(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    column().size_full().background(Color::Surface).show(ui, |ui| {
        component_view(|ui| search(ui, model)).show(ui);
        divider().show(ui);
        component_view(|ui| filters(ui, model)).show(ui);
        component_view(|ui| results(ui, model)).show(ui);
        spacer().show(ui);
        divider().show(ui);
        row().width_full().height(30.).padding_x(22.).gap(8.).align(Align::Center).show(ui, |ui| {
            text(if model.feedback.is_empty() { "应用目录为演示数据" } else { &model.feedback }).font_size(11.)
                .color(Color::Muted).show(ui);
        });
        row().width_full().height(40.).padding_x(22.).gap(8.).align(Align::Center).background(Color::Panel)
            .show(ui, |ui| {
                icon(&icons::COMMAND).size(14., 14.).color(Color::Muted).show(ui);
                text("Plico").font_size(12.).weight(650).show(ui);
                spacer().show(ui);
                text("↑ ↓ 选择    ↵ 确认    esc 返回 / 关闭").font_size(11.).color(Color::Muted).show(ui);
            });
    });
}

#[rustfmt::skip]
fn search(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    row().width_full().height(74.).padding_x(22.).gap(16.).align(Align::Center).show(ui, |ui| {
        icon(&icons::SEARCH).size(22., 22.).color(Color::Muted).show(ui);
        let response = text_input("搜索应用与命令", &mut model.query).placeholder("搜索应用与命令…").autofocus(true)
            .request_focus(model.focus_search).navigation(true).width(0.).grow(1.).height(48.).font_size(20.)
            .borderless().padding_zero().background(Color::Surface).show(ui);
        model.focus_search = false;
        model.composing = response.composing();
        if response.changed() {
            model.refresh();
        }
        if let Some(action) = response.navigation() {
            model.navigate(action);
        }
        if response.submitted()
            && let Some(index) = model.selected
        {
            model.activate(index);
        }
        if button("").icon(&icons::X).aria_label("关闭").ghost().padding(8.).radius(6.).show(ui).clicked() {
            model.effects.push(EffectPayload::window(WindowCommand::Close));
        }
    });
}

#[rustfmt::skip]
fn filters(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    row().width_full().padding_x(16.).height(42.).gap(6.).align(Align::Center).show(ui, |ui| {
        for (category, label) in [
            (Category::All, "全部"),
            (Category::Applications, "应用"),
            (Category::Commands, "命令"),
        ] {
            let active = model.category == category;
            if button_base(label).key(label).selected(active).padding_x(12.).padding_y(5.).radius(6.)
                .background(if active { Color::Control } else { Color::Surface }).hover_background(Color::Control)
                .show_children(ui, |ui| {
                    text(label).font_size(12.).weight(600).show(ui);
                }).clicked()
            {
                model.category = category;
                model.refresh();
                model.focus_search = true;
            }
        }
        spacer().show(ui);
        fmt!("{} 个结果", model.matches.len()).font_size(11.).color(Color::Muted).show(ui);
    });
}

#[rustfmt::skip]
fn results(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    if model.matches.is_empty() {
        column().width_full().height(336.).justify(Justify::Center).align(Align::Center).gap(12.).show(ui, |ui| {
            icon(&icons::SEARCH).size(28., 28.).color(Color::Muted).show(ui);
            text("没有找到匹配项").font_size(16.).weight(600).show(ui);
            text("试试应用名称，或按 Escape 清除搜索").font_size(12.).color(Color::Muted).show(ui);
        });
        return;
    }
    let matches = model.matches.clone();
    let selected = model.selected;
    let reveal = model.reveal.take();
    let mut activate = None;
    scroll().width_full().height(336.).gap(2.).reveal_item(reveal, 56.).show(ui, |ui| {
        for (i, &entry_idx) in matches.iter().enumerate() {
            let entry = &ENTRIES[entry_idx];
            let is_selected = selected == Some(i);
            column().key(entry.id).width_full().padding_x(10.).show(ui, |ui| {
                if button_base(entry.title).width_full().height(54.).padding_x(14.).gap(14.).radius(8.)
                    .align(Align::Center).selected(is_selected)
                    .background(if is_selected { Color::Selection } else { Color::Surface })
                    .hover_background(Color::Control).show_children(ui, |ui| {
                        column().width(32.).height(32.).radius(8.).align(Align::Center).justify(Justify::Center)
                            .background(Color::Panel).show(ui, |ui| {
                                icon(entry.icon).size(19., 19.).show(ui);
                            });
                        column().width(0.).grow(1.).gap(3.).show(ui, |ui| {
                            text(entry.title).font_size(14.).weight(600).ellipsis(true).show(ui);
                            text(entry.detail).font_size(11.).color(Color::Muted).ellipsis(true).show(ui);
                        });
                        text(if matches!(entry.action, Action::Preview) { "预览" } else { "执行" }).font_size(11.)
                            .color(Color::Muted).show(ui);
                        if is_selected {
                            icon(&icons::CORNER_DOWN_LEFT).size(15., 15.).color(Color::Muted).show(ui);
                        }
                    }).clicked()
                {
                    activate = Some(i);
                }
            });
        }
    });
    if let Some(i) = activate {
        model.activate(i);
    }
}

impl TreeView for Launcher {
    fn on_unhandled_key(
        &mut self,
        key: &plico_desktop::KeyEvent,
        _now: std::time::Duration,
    ) -> bool {
        if key.key == "Escape" && key.modifiers.is_empty() && !key.repeat {
            self.model.navigate(InputNavigation::Cancel);
            self.model.focus_search = true;
            true
        } else {
            false
        }
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.model.effects.pop()
    }

    fn theme(&self) -> Theme {
        if self.dark() {
            Theme {
                surface: 0x20232a,
                panel: 0x2d313a,
                selection: 0x35445b,
                control: 0x2d323c,
                foreground: 0xf1f3f7,
                muted: 0xa3aebb,
                border: 0x393e48,
                ..Theme::dark()
            }
        } else {
            Theme::light()
        }
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        component_view(|ui| application(ui, &mut self.model)).show(ui);
    }
}
