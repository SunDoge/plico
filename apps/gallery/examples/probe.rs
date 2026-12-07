//! Retained Gallery work counters with GPU submission and vsync excluded.
use gallery::{Page, retained_gallery::RetainedGallery};
use plico_desktop::testing::{Command, dispatch};
use plico_renderer::{
    FrameSource, GesturePhase, Modifiers, Point, Scene, TextContext, UiEvent, WheelDeltaMode,
    WheelEvent,
};
use plico_tree::TreeSource;

#[derive(usage_rs::Cli)]
struct Options {
    /// Measure the Controls page during the counter, preferences and theme actions.
    #[usage(long)]
    controls_script: bool,
}

struct Probe {
    source: TreeSource<RetainedGallery>,
    text: TextContext,
    scene: Scene,
    viewport: (u32, u32),
}

impl Probe {
    fn new(page: Page, viewport: (u32, u32)) -> Self {
        let mut view = RetainedGallery::default();
        view.shell.navigation.go(page);
        Self {
            source: TreeSource::new(view),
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

    fn action(&mut self, command: Command) {
        dispatch(&mut self.source, &mut self.text, &command).unwrap();
    }
}

fn probe_page(page: Page) -> Vec<serde_json::Value> {
    let mut probe = Probe::new(page, (1120, 820));
    let mut report = vec![probe.frame("cold"), probe.frame("idle")];
    probe.source.dispatch(
        &mut probe.text,
        UiEvent::Wheel(WheelEvent {
            position: Point { x: 560., y: 410. },
            delta_x: 0.,
            delta_y: 480.,
            delta_mode: WheelDeltaMode::Pixel,
            phase: GesturePhase::Changed,
            modifiers: Modifiers::empty(),
        }),
    );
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

fn main() {
    let options = Options::parse();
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
