use plico_tree::testing::prelude::*;

const DESCRIPTION: &str = "Preview details";

#[derive(Default)]
struct Custom {
    content_builds: usize,
    offset: f32,
}

impl TreeView for Custom {
    fn theme(&self) -> Theme {
        let mut theme = Theme::light();
        theme.metrics.tooltip_delay_ms = 30;
        theme
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(12.).align(Align::Start).show(ui, |ui| {
            column().translate(0., self.offset).show(ui, |ui| {
                let (anchor, _) = button("Anchor").show_id(ui);
                ui.tooltip_content(anchor, DESCRIPTION, |ui| {
                    text("Preview title").show(ui);
                    button("Decorative").show(ui);
                    self.content_builds += 1;
                });
            });
            button("After").show(ui);
        });
    }
}

fn bounds(ui: &TreeTester<Custom>) -> [f32; 4] {
    ui.node_bounds(SemanticRole::Tooltip, DESCRIPTION)
}

#[test]
fn measured_tooltip_builds_on_themed_deadline_reanchors_and_stays_out_of_tab_order() {
    let mut ui = TreeTester::with_viewport(Custom::default(), (320., 160.));
    let anchor = ui.expect("Anchor");
    let [l, t, r, b] = anchor.bounds;
    let event = UiEvent::mouse_move(Point::new(f64::from(l + r) / 2., f64::from(t + b) / 2.));
    ui.dispatch_event(event);
    ui.advance(Duration::from_millis(29));
    assert_eq!(ui.view().content_builds, 0);
    assert_eq!(bounds(&ui), [0.; 4]);

    ui.advance(Duration::from_millis(1));
    assert!(ui.view().content_builds > 0, "build on the deadline frame");
    let initial = bounds(&ui);
    assert!(initial[1] > b && initial[2] > initial[0]);
    assert!(ui.find("Decorative").is_none());

    ui.press_key("Tab");
    ui.assert_focused(anchor.id);
    ui.update(|view| view.offset = 16.);
    assert_eq!(bounds(&ui)[1], initial[1] + 16.);
    ui.press_key("Escape");
    assert_eq!(bounds(&ui), [0.; 4]);
    ui.press_key("Tab");
    ui.assert_focused(ui.expect("After").id);
}
