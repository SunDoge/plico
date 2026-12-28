//! Desktop paradigms demo: tab strips, toolbars, toasts, drag surfaces,
//! breadcrumbs, indicators, steppers, split panes, a source list, a search
//! field, radios, links, router history, date and time inputs, and a find bar
//! using the retained Tree widgets.
mod retained;
pub(crate) use retained::NavigationAction;

use plico::{
    CalendarDate, Color, TimeOfDay,
    widgets::{OutlineState, TableState, ToastHost},
};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, plico::Defaults)]
pub struct Patterns {
    tab: usize,
    toasts: ToastHost,
    toast_count: u32,
    #[serde(default)]
    export_metadata: bool,
    dot: (f64, f64),
    crumb: usize,
    #[initial(42.)]
    disk: f64,
    #[initial(200.)]
    price_low: f64,
    #[initial(800.)]
    price_high: f64,
    #[initial(3)]
    stars: u8,
    #[initial(1.)]
    copies: f64,
    #[serde(skip)]
    refresh_until: Option<std::time::Duration>,
    #[serde(default = "default_amount")]
    #[initial(default_amount())]
    amount: String,
    #[serde(default = "default_font")]
    #[initial(default_font())]
    font: String,
    #[serde(default)]
    city: String,
    #[serde(default = "default_tags")]
    #[initial(default_tags())]
    tags: Vec<String>,
    #[serde(default = "default_filename")]
    #[initial(default_filename())]
    filename: String,
    #[serde(default)]
    grid_item: Option<usize>,
    #[serde(default)]
    grid_opened: Option<usize>,
    #[serde(default = "default_grid_order")]
    #[initial(default_grid_order())]
    grid_order: Vec<usize>,
    #[serde(default)]
    grid_names: std::collections::HashMap<usize, String>,
    #[serde(skip, default = "default_outline")]
    #[initial(default_outline())]
    project_outline: OutlineState<u64>,
    #[serde(skip, default = "default_outline")]
    #[initial(default_outline())]
    project_outline_table: OutlineState<u64>,
    #[serde(skip)]
    #[initial(TableState {
            selection: Some(Default::default()),
            ..Default::default()
        })]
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
    #[initial(default_build_order())]
    build_order: Vec<u64>,
    #[serde(default)]
    build_names: std::collections::HashMap<u64, String>,
    #[serde(default)]
    formatting: (bool, bool),
    #[serde(default)]
    hide_sample: bool,
    #[serde(default = "default_notification_channels")]
    #[initial(default_notification_channels())]
    notification_channels: (bool, bool),
    #[serde(default)]
    print_alerts: bool,
    #[initial(200.)]
    pane: f32,
    #[initial("inbox".into())]
    mailbox: String,
    #[initial(true)]
    mail_open: bool,
    query: String,
    #[initial("main.go".into())]
    file: String,
    #[initial(true)]
    file_open: bool,
    #[initial(Color::Literal(0x3b82f6))]
    tint: Color,
    email: String,
    #[initial("Medium".into())]
    size: String,
    #[initial(CalendarDate::new(2026, 11, 6).expect("demo date"))]
    birthday: CalendarDate,
    finding: bool,
    find_query: String,
    find_current: usize,
    #[initial(TimeOfDay::new(15, 4).expect("demo time"))]
    meeting: TimeOfDay,
    deleted: usize,
    dismissed: usize,
    #[initial(true)]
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
