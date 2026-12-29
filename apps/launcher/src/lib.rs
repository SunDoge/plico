//! A native command palette. The catalog is synthetic; application entries are
//! previews, never shell commands.
pub mod icons;
use plico::{InputEdit, SvgAsset};
use plico_desktop::{EffectPayload, EffectQueue, EffectRequest, WindowCommand};
use plico_tree::prelude::*;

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

// One stable id doubles as the first search term for each entry.
macro_rules! catalog {
    ($($id:ident => ($action:ident, $icon:ident, $title:literal, $detail:literal, $aliases:literal)),+ $(,)?) => {
        &[$(Entry {
            id: stringify!($id),
            title: $title,
            detail: $detail,
            keywords: concat!(stringify!($id), " ", $aliases),
            icon: &icons::$icon,
            action: Action::$action,
        }),+]
    };
}

static ENTRIES: &[Entry] = catalog! {
    code => (Preview, CODE, "Visual Studio Code", "代码与项目", "vscode editor 编辑器"),
    terminal => (Preview, TERMINAL, "Terminal", "终端", "shell console"),
    files => (Preview, FOLDER, "Files", "文件与目录", "folder"),
    browser => (Preview, GLOBE, "Browser", "浏览器", "web internet"),
    notes => (Preview, NOTEBOOK, "Notes", "笔记", "writing"),
    calculator => (Preview, CALCULATOR, "Calculator", "计算器", "math"),
    calendar => (Preview, CALENDAR, "Calendar", "日历", "schedule"),
    settings => (Preview, SETTINGS, "Settings", "系统设置", "preferences"),
    theme => (Theme, SUN_MOON, "切换明暗主题", "外观", "dark light"),
    clear => (Clear, ROTATE_CCW, "清除搜索", "回到全部结果", "reset"),
    close => (Close, X, "关闭启动器", "Escape", "quit exit 退出"),
};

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
            let title = entry.title.to_lowercase();
            let matches = normalized.split_whitespace().all(|token| {
                title.contains(token)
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

    plico::field_getters! {
        (&self);
        result_count: usize => self.model.matches.len(),
        feedback: String => self.model.feedback.clone(),
        dark: bool => self.model.dark,
        query_is_empty: bool => self.model.query.is_empty(),
        query_is_composing: bool => self.model.composing,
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
        search(ui, model);
        divider().show(ui);
        filters(ui, model);
        results(ui, model);
        spacer().show(ui);
        divider().show(ui);
        control_row(8.).size(FULL, 30.).padding_x(22.).child(
            text(if model.feedback.is_empty() { "应用目录为演示数据" } else { &model.feedback }).font_size(11.)
                .color(Color::Muted),
        ).show(ui);
        control_row(8.).size(FULL, 40.).padding_x(22.).background(Color::Panel).show(ui, |ui| {
            icon(&icons::COMMAND).square(14.).color(Color::Muted).show(ui);
            text("Plico").font_size(12.).weight(650).show(ui);
            spacer().show(ui);
            text("↑ ↓ 选择    ↵ 确认    esc 返回 / 关闭").font_size(11.).color(Color::Muted).show(ui);
        });
    });
}

#[rustfmt::skip]
fn search(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    control_row(16.).size(FULL, 74.).padding_x(22.).show(ui, |ui| {
        icon(&icons::SEARCH).square(22.).color(Color::Muted).show(ui);
        let response = text_input("搜索应用与命令", &mut model.query).placeholder("搜索应用与命令…").autofocus(true)
            .request_focus(model.focus_search).navigation(true).flex_width().height(48.).font_size(20.).borderless()
            .padding(0.).background(Color::Surface).show(ui);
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
        button("").icon(&icons::X).aria_label("关闭").ghost().padding(8.).radius(6.).on_click(|| {
            model.effects.push(EffectPayload::window(WindowCommand::Close));
        }).show(ui);
    });
}

#[rustfmt::skip]
fn filters(ui: &mut Ui<'_>, model: &mut LauncherModel) {
    control_row(6.).width_full().padding_x(16.).height(42.).show(ui, |ui| {
        for (category, label) in [
            (Category::All, "全部"),
            (Category::Applications, "应用"),
            (Category::Commands, "命令"),
        ] {
            let active = model.category == category;
            if button_base(label).key(label).selected(active).padding([5., 12.]).radius(6.)
                .background(if active { Color::Control } else { Color::Surface }).hover_background(Color::Control)
                .child(text(label).font_size(12.).weight(600)).show(ui).clicked()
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
        column().size(FULL, 336.).center().gap(12.).show(ui, |ui| {
            icon(&icons::SEARCH).square(28.).color(Color::Muted).show(ui);
            text("没有找到匹配项").font_size(16.).weight(600).show(ui);
            text("试试应用名称，或按 Escape 清除搜索").font_size(12.).color(Color::Muted).show(ui);
        });
        return;
    }
    let matches = model.matches.clone();
    let selected = model.selected;
    let reveal = model.reveal.take();
    let mut activate = None;
    scroll().size(FULL, 336.).gap(2.).reveal_item(reveal, 56.).show(ui, |ui| {
        for (i, &entry_idx) in matches.iter().enumerate() {
            let entry = &ENTRIES[entry_idx];
            let is_selected = selected == Some(i);
            column().key(entry.id).width_full().padding_x(10.).show(ui, |ui| {
                if button_base(entry.title).size(FULL, 54.).padding_x(14.).gap(14.).radius(8.)
                    .align(Align::Center).selected(is_selected)
                    .background(if is_selected { Color::Selection } else { Color::Surface })
                    .hover_background(Color::Control).show_children(ui, |ui| {
                        column().square(32.).radius(8.).center().background(Color::Panel)
                            .child(icon(entry.icon).square(19.)).show(ui);
                        column().flex_width().gap(3.).show(ui, |ui| {
                            text(entry.title).font_size(14.).weight(600).ellipsis(true).show(ui);
                            text(entry.detail).font_size(11.).color(Color::Muted).ellipsis(true).show(ui);
                        });
                        text(if matches!(entry.action, Action::Preview) { "预览" } else { "执行" }).font_size(11.)
                            .color(Color::Muted).show(ui);
                        if is_selected {
                            icon(&icons::CORNER_DOWN_LEFT).square(15.).color(Color::Muted).show(ui);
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
    fn on_unhandled_key(&mut self, key: &plico_desktop::KeyEvent, _now: Duration) -> bool {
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
        application(ui, &mut self.model);
    }
}
