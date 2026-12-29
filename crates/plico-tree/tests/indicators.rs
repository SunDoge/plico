use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Activity {
    shows: usize,
    hidden: bool,
    offset: f32,
}

impl TreeView for Activity {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shows += 1;
        column().width(200.).show(ui, |ui| {
            text("Background stays cached").show(ui);
            box_().height(self.offset).shrink(0.).show(ui);
            if !self.hidden {
                spinner(24.).label("Working").color(Color::Accent).show(ui);
            }
        });
    }
}

fn spoke_colors(tester: &TreeTester<Activity>) -> Vec<peniko::Color> {
    tester.scene.collect_commands(|command| match command {
        PaintCommand::Stroke {
            brush: peniko::Brush::Solid(color),
            ..
        } => Some(*color),
        _ => None,
    })
}

#[test]
fn activity_deadlines_only_repaint_the_due_widget_and_its_ancestors() {
    let mut tester = TreeTester::new(Activity::default());
    let initial = spoke_colors(&tester);
    assert_eq!(initial.len(), 12);
    assert!(tester.source.animation_deadline().is_some());
    let shows = tester.view().shows;

    tester.advance(Duration::from_millis(74));
    assert_eq!(spoke_colors(&tester), initial);
    assert_eq!(tester.source.tree.last_paint_runs(), 0);

    tester.advance(Duration::from_millis(1));
    let next = spoke_colors(&tester);
    assert_ne!(next, initial);
    assert_eq!(next[1], initial[0]);
    assert_eq!(tester.view().shows, shows);
    assert_eq!(tester.source.tree.last_layout_runs(), 0);

    tester.send_event(UiEvent::WindowMetrics(
        WindowMetrics::default().with_reduced_motion(true),
    ));
    assert_eq!(spoke_colors(&tester), initial);
    assert!(tester.source.animation_deadline().is_none());

    tester.send_event(UiEvent::WindowMetrics(WindowMetrics::default()));
    assert!(tester.source.animation_deadline().is_some());

    tester.view_mut().hidden = true;
    tester.source.request_rebuild();
    tester.frame();
    assert!(spoke_colors(&tester).is_empty());
    assert!(tester.source.animation_deadline().is_none());
}

#[test]
fn clipped_activity_resumes_at_the_current_clock_phase() {
    let mut tester = TreeTester::new(Activity {
        offset: 100.,
        ..Activity::default()
    });
    let initial = spoke_colors(&tester);
    tester.resize(800, 60);
    assert!(tester.source.animation_deadline().is_none());

    tester.advance(Duration::from_millis(75));
    assert_eq!(spoke_colors(&tester), initial);

    tester.resize(800, 600);
    assert_eq!(spoke_colors(&tester)[1], initial[0]);
    assert!(tester.source.animation_deadline().is_some());
}

#[test]
fn segmented_ring_keeps_partial_fill_and_accessible_progress() {
    let tester = TreeTester::render((120., 120.), |ui| {
        column()
            .child(progress_ring(0.5, 51.).steps(5).gap(0.).stroke(4.2))
            .show(ui);
    });
    assert_eq!(tester.expect("50% complete").numeric_value, Some(0.5));
    // Five track segments, two full segments and one half segment.
    let strokes = tester
        .scene
        .count_commands(|command| matches!(command, PaintCommand::Stroke { .. }));
    assert_eq!(strokes, 8);
}
