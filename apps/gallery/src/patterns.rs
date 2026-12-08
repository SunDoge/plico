//! Desktop paradigms demo: tab strips, toolbars, toasts, drag surfaces,
//! breadcrumbs, indicators, steppers, split panes, a source list, a search
//! field, radios, links, router history, date and time inputs, and a find bar
//! using the retained Tree widgets.
mod retained;
pub(crate) use retained::NavigationAction;

use plico::{
    CalendarDate, Color, TimeOfDay,
    widgets::{OutlineState, OutlineTableState, TableState, ToastHost},
};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Patterns {
    tab: usize,
    toasts: ToastHost,
    toast_count: u32,
    #[serde(default)]
    export_metadata: bool,
    dot: (f64, f64),
    crumb: usize,
    disk: f64,
    price_low: f64,
    price_high: f64,
    stars: u8,
    copies: f64,
    #[serde(skip)]
    refresh_until: Option<std::time::Duration>,
    #[serde(default = "default_amount")]
    amount: String,
    #[serde(default = "default_font")]
    font: String,
    #[serde(default)]
    city: String,
    #[serde(default = "default_tags")]
    tags: Vec<String>,
    #[serde(default = "default_filename")]
    filename: String,
    #[serde(default)]
    grid_item: Option<usize>,
    #[serde(default)]
    grid_opened: Option<usize>,
    #[serde(default = "default_grid_order")]
    grid_order: Vec<usize>,
    #[serde(default)]
    grid_names: std::collections::HashMap<usize, String>,
    #[serde(skip, default = "default_outline")]
    project_outline: OutlineState<u64>,
    #[serde(skip, default = "default_outline_table")]
    project_outline_table: OutlineTableState<u64>,
    #[serde(skip)]
    build_table: TableState,
    #[serde(skip)]
    build_interaction: usize,
    #[serde(skip)]
    dropped_builds: Vec<u64>,
    #[serde(skip)]
    dropped_label: Option<&'static str>,
    #[serde(skip)]
    native_drop: Option<String>,
    #[serde(skip)]
    native_drag_result: Option<String>,
    #[serde(skip, default = "default_build_order")]
    build_order: Vec<u64>,
    #[serde(default)]
    build_names: std::collections::HashMap<u64, String>,
    #[serde(default)]
    formatting: (bool, bool),
    #[serde(default)]
    hide_sample: bool,
    #[serde(default = "default_notification_channels")]
    notification_channels: (bool, bool),
    #[serde(default)]
    print_alerts: bool,
    pane: f32,
    mailbox: String,
    mail_open: bool,
    query: String,
    file: String,
    file_open: bool,
    tint: Color,
    email: String,
    size: String,
    birthday: CalendarDate,
    finding: bool,
    find_query: String,
    find_current: usize,
    meeting: TimeOfDay,
    deleted: usize,
    dismissed: usize,
    general_open: bool,
    privacy_open: bool,
}

fn default_amount() -> String {
    "1234.50".into()
}

fn default_notification_channels() -> (bool, bool) {
    (true, false)
}

fn default_font() -> String {
    "Inter".into()
}

fn default_tags() -> Vec<String> {
    vec!["Print".into(), "Proof".into()]
}

fn default_filename() -> String {
    "Untitled.md".into()
}

fn default_build_order() -> Vec<u64> {
    (0_u64..120).collect()
}

fn default_grid_order() -> Vec<usize> {
    (0..120).collect()
}

fn default_outline() -> OutlineState<u64> {
    let mut state = OutlineState::default();
    state.set_expanded(1, true);
    state
}

fn default_outline_table() -> OutlineTableState<u64> {
    let mut state = OutlineTableState::default();
    state.set_expanded(1, true);
    state
}

fn project_children(id: &u64) -> Option<&'static [u64]> {
    match id {
        1 => Some(&[2, 4]),
        2 => Some(&[3]),
        4 => Some(&[5]),
        _ => None,
    }
}

const fn project_label(id: &u64) -> &'static str {
    match id {
        1 => "Example project",
        2 => "src",
        3 => "main.rs",
        4 => "assets",
        5 => "logo.svg",
        _ => "README.md",
    }
}

impl Default for Patterns {
    fn default() -> Self {
        let build_table = TableState {
            selection: Some(Default::default()),
            ..Default::default()
        };
        Self {
            tab: 0,
            toasts: ToastHost::default(),
            toast_count: 0,
            export_metadata: false,
            dot: (0., 0.),
            crumb: 0,
            disk: 42.,
            price_low: 200.,
            price_high: 800.,
            stars: 3,
            copies: 1.,
            refresh_until: None,
            amount: default_amount(),
            font: default_font(),
            city: String::new(),
            tags: default_tags(),
            filename: default_filename(),
            grid_item: None,
            grid_opened: None,
            grid_order: default_grid_order(),
            grid_names: Default::default(),
            project_outline: default_outline(),
            project_outline_table: default_outline_table(),
            build_table,
            build_interaction: 0,
            dropped_builds: Vec::new(),
            dropped_label: None,
            native_drop: None,
            native_drag_result: None,
            build_order: default_build_order(),
            build_names: Default::default(),
            formatting: (false, false),
            hide_sample: false,
            notification_channels: default_notification_channels(),
            print_alerts: false,
            pane: 200.,
            mailbox: "inbox".into(),
            mail_open: true,
            query: String::new(),
            file: "main.go".into(),
            file_open: true,
            tint: Color::Literal(0x3b82f6),
            email: String::new(),
            size: "Medium".into(),
            birthday: CalendarDate::new(2026, 11, 6).expect("demo date"),
            finding: false,
            find_query: String::new(),
            find_current: 0,
            meeting: TimeOfDay::new(15, 4).expect("demo time"),
            deleted: 0,
            dismissed: 0,
            general_open: true,
            privacy_open: false,
        }
    }
}
