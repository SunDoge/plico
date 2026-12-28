//! Native component exhibition after onemorethink.dev's landing grid.
//! Upstream MIT attribution and revision are in third_party/liquid-glass.md.
mod retained;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, plico::Defaults)]
#[serde(default)]
pub struct Showcase {
    playing: bool,
    deployed: bool,
    #[serde(skip)]
    deployment_due: Option<std::time::Duration>,
    #[initial(1)]
    tab: usize,
    confirmed: bool,
    #[serde(skip)]
    pub(crate) clock_readout: Option<(u32, u32, u32)>,
    #[serde(skip)]
    pub(crate) card_date: Option<(usize, u32)>,
    #[serde(skip)]
    pub(crate) card_link: Option<&'static str>,
    #[serde(skip)]
    alarm_reset: Option<std::time::Duration>,
    #[initial(40.)]
    brightness: f64,
    #[initial(true)]
    notifications: bool,
    #[initial(true)]
    remember: bool,
    remember_circle: bool,
    #[initial(usize::MAX)]
    delivery: usize,
    reminder_choice: Option<usize>,
    action: String,
}

fn trace_autoplay_phase(_phase: Option<plico::LoopPhase>) {
    #[cfg(feature = "profiling")]
    tracing::trace!(
        target: "plico::perf::showcase",
        phase = if _phase.is_some_and(|phase| phase.index == 0) { "active" } else { "reset" },
        cycle = _phase.map(|phase| phase.cycle),
        "showcase.phase"
    );
}

const TILES: [&str; 12] = [
    "Action Button",
    "Tabs",
    "Badge",
    "Slide to Confirm",
    "Card",
    "Slider",
    "Switch",
    "Checkbox",
    "Select",
    "Button Group",
    "Dropdown Menu",
    "Popover",
];

const PANELS: [&str; 14] = [
    "Button",
    "Action Button",
    "Tabs",
    "Badge",
    "Card",
    "Slider",
    "Switch & Checkbox",
    "Slide to Confirm",
    "Select",
    "Button Group",
    "Dropdown Menu",
    "Popover",
    "Glass Reflection",
    "Cloth Photo",
];
const PANEL_HEIGHT: f32 = 280.;
