//! Retained Gallery work counters with GPU submission and vsync excluded.
use gallery::{Page, retained_gallery::RetainedGallery};
use plico::{Route, VirtualClock};
use plico_desktop::testing::{Command, dispatch};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, TextContext, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_tree::TreeSource;

#[derive(usage_rs::Cli)]
struct Options {
    /// Emit CPU samples as JSONL for every offline page at a virtual 120 Hz.
    #[usage(long)]
    sweep: bool,
    /// Measure the Controls page during the counter, preferences and theme actions.
    #[usage(long)]
    controls_script: bool,
}

struct Probe {
    clock: VirtualClock,
    source: TreeSource<RetainedGallery>,
    text: TextContext,
    scene: Scene,
    viewport: (u32, u32),
}

impl Probe {
    fn new(page: Page, viewport: (u32, u32)) -> Self {
        let mut view = RetainedGallery::default();
        view.shell.navigation.go(page);
        let clock = VirtualClock::default();
        Self {
            clock: clock.clone(),
            source: TreeSource::with_clock(view, clock),
            text: TextContext::new(),
            scene: Scene::new(),
            viewport,
        }
    }

    fn frame(&mut self, phase: &str) -> serde_json::Value {
        let (nodes, build_ms, paint_ms) = self
            .source
            .render_frame(&mut self.scene, &mut self.text, self.viewport, 1.)
            .unwrap();
        serde_json::json!({
            "phase": phase, "nodes": nodes, "build_ms": build_ms, "paint_ms": paint_ms,
            "layout_runs": self.source.tree.last_layout_runs(),
            "paint_runs": self.source.tree.last_paint_runs(),
        })
    }

    fn scroll(&mut self, delta_y: f64) {
        self.source.dispatch(
            &mut self.text,
            UiEvent::Wheel(WheelEvent {
                position: Point { x: 560., y: 410. },
                delta_x: 0.,
                delta_y,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }),
        );
    }

    fn action(&mut self, command: Command) {
        dispatch(&mut self.source, &mut self.text, &command).unwrap();
    }
}

fn probe_page(page: Page) -> Vec<serde_json::Value> {
    let mut probe = Probe::new(page, (1120, 820));
    let mut report = vec![probe.frame("cold"), probe.frame("idle")];
    probe.scroll(480.);
    report.extend([probe.frame("scroll"), probe.frame("idle-after-scroll")]);
    report
}

fn controls_script() -> Vec<serde_json::Value> {
    let mut probe = Probe::new(Page::Controls, (920, 780));
    probe.source.set_semantics_enabled(true);
    let mut results = vec![probe.frame("cold"), probe.frame("idle")];
    for (phase, role, label) in [
        ("counter", "button", "Increment"),
        ("notifications", "switch", "Notifications"),
        ("large-text", "checkbox", "Large text"),
        ("theme", "switch", "Dark theme"),
    ] {
        probe.action(Command::Click {
            role: role.into(),
            label: label.into(),
            occurrence: None,
        });
        results.push(probe.frame(phase));
    }
    results.push(probe.frame("idle-dark"));
    results
}

fn sweep() {
    for &page in Page::ALL {
        // The images page depends on live network requests.
        if page == Page::Images {
            continue;
        }
        let mut probe = Probe::new(page, (1120, 820));
        for (phase, count) in [("cold", 1), ("tick", 30), ("scroll", 24), ("resize", 24)] {
            for frame in 0..count {
                if phase == "scroll" {
                    probe.scroll(if frame < 12 { 24. } else { -24. });
                } else if phase == "resize" {
                    probe.viewport.0 = 1120 - 8 * (frame + 1).min(23 - frame);
                }
                let mut sample = probe.frame(phase);
                sample["page"] = format!("{page:?}").into();
                sample["frame"] = frame.into();
                println!("{sample}");
                probe
                    .clock
                    .advance(std::time::Duration::from_secs_f64(1. / 120.))
                    .unwrap();
            }
        }
    }
}

fn main() {
    let options = Options::parse();
    if options.sweep {
        return sweep();
    }
    let mut report = serde_json::Map::new();
    if options.controls_script {
        report.insert("frames".into(), controls_script().into());
    } else {
        for (name, page) in [
            ("workspace", Page::Workspace),
            ("layout", Page::Layout),
            ("controls", Page::Controls),
            ("motion", Page::Motion),
            ("lists", Page::Lists),
            ("2048", Page::Game2048),
            ("markdown", Page::Markdown),
            ("glass", Page::Glass),
        ] {
            report.insert(name.into(), probe_page(page).into());
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "note": "Retained declaration, layout and scene preparation on the CPU.",
            "report": report,
        }))
        .unwrap()
    );
}
