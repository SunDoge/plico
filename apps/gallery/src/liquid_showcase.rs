//! Native component exhibition after onemorethink.dev's landing grid.
//! Upstream MIT attribution and revision are in third_party/liquid-glass.md.
mod retained;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Showcase {
    playing: bool,
    deployed: bool,
    #[serde(skip)]
    deployment_due: Option<std::time::Duration>,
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
    brightness: f64,
    notifications: bool,
    remember: bool,
    remember_circle: bool,
    delivery: usize,
    reminder_choice: Option<usize>,
    action: String,
}
impl Default for Showcase {
    fn default() -> Self {
        Self {
            playing: false,
            deployed: false,
            deployment_due: None,
            tab: 1,
            confirmed: false,
            clock_readout: None,
            card_date: None,
            card_link: None,
            alarm_reset: None,
            brightness: 40.,
            notifications: true,
            remember: true,
            remember_circle: false,
            delivery: usize::MAX,
            reminder_choice: None,
            action: String::new(),
        }
    }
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
