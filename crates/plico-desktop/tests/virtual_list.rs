#[path = "../../../tests/support/wheel.rs"]
mod wheel_events;
use plico_renderer::{Point, WheelDeltaMode};
use plico_tree::{Size, TreeTester, prelude::*, widgets::ScrollAxis::Vertical};

struct Demo {
    count: usize,
    built: Vec<usize>,
}
impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.built.clear();
        column().align(Align::Start).show(ui, |ui| {
            column().width(240.).show(ui, |ui| {
                each(0..self.count)
                    .item_height(40.)
                    .height(180.)
                    .show(ui, |ui, index| {
                        self.built.push(index);
                        button(format!("Item {index}")).height(40.).show(ui);
                    });
            });
        });
    }
}

fn wheel<V: TreeView>(ui: &mut TreeTester<V>, point: Point, delta: f64) {
    let event = wheel_events::scroll(point, [0., delta], WheelDeltaMode::Pixel);
    assert!(ui.source.dispatch(&mut ui.text, event).handled);
    ui.frame();
}

fn mount_fixed() -> TreeTester<Demo> {
    TreeTester::with_viewport(
        Demo {
            count: 10_000,
            built: Vec::new(),
        },
        Size::new(400., 300.),
    )
}

#[test]
fn large_list_scrolls_to_real_rows_and_clamps_after_shrink() {
    let mut ui = mount_fixed();
    assert_eq!(ui.view().built, (0..11).collect::<Vec<_>>());
    assert!(ui.semantics().nodes.len() < 32);
    assert_eq!(ui.scroll_viewports(Vertical)[0].2, 399_820.);
    let point = Point { x: 20., y: 20. };
    wheel(&mut ui, point, 4_000.);
    assert_eq!(ui.view().built, (97..108).collect::<Vec<_>>());
    assert_eq!(ui.find("Item 100").unwrap().bounds[1], 0.);
    assert!(ui.semantics().nodes.len() < 32);

    wheel(&mut ui, point, 1_000_000.);
    assert_eq!(ui.view().built.last(), Some(&9999));
    ui.source.update(|view| view.count = 1);
    ui.frame();
    assert_eq!(ui.view().built, [0]);
    assert_eq!(ui.scroll_offsets(Vertical), [0.]);
    ui.source.update(|view| view.count = 0);
    ui.frame();
    assert!(ui.view().built.is_empty());
}

#[test]
fn overlapping_rows_keep_retained_identity() {
    let mut ui = mount_fixed();
    let before = ui.find("Item 3").unwrap();
    wheel(&mut ui, Point { x: 20., y: 20. }, 80.);
    let after = ui.find("Item 3").unwrap();
    assert_eq!(before.id, after.id);
    assert_eq!(before.bounds[1] - after.bounds[1], 80.);
}

#[derive(Default)]
struct FillDemo {
    header: f32,
    built: Vec<usize>,
    declarations: usize,
}
impl TreeView for FillDemo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        self.built.clear();
        column().size_full().show(ui, |ui| {
            if self.header > 0. {
                box_().height(self.header).shrink(0.).show(ui);
            }
            each(0..10_000).item_height(40.).show(ui, |ui, index| {
                self.built.push(index);
                text(format!("Item {index}")).show(ui);
            });
        });
    }
}

#[test]
fn fill_mode_windows_from_the_observed_viewport_and_tracks_resize() {
    let mut ui = TreeTester::with_viewport(
        FillDemo {
            header: 52.,
            ..FillDemo::default()
        },
        Size::new(400., 300.),
    );
    let (viewport, _, _) = ui.scroll_viewports(Vertical)[0];
    assert_eq!(viewport.y0, 52.);
    assert_eq!(viewport.height(), 248.);
    assert_eq!(ui.view().built.len(), 13);
    let before = ui.find("Item 3").unwrap().id;

    ui.resize(400, 500);
    assert_eq!(ui.find("Item 3").unwrap().id, before);
    assert_eq!(ui.scroll_viewports(Vertical)[0].0.height(), 448.);
    assert_eq!(ui.view().built.len(), 18);
    wheel(&mut ui, Point { x: 20., y: 72. }, 400.);
    assert_eq!(ui.scroll_offsets(Vertical), [400.]);
    assert_eq!(ui.view().built.first(), Some(&7));
}

#[test]
fn retained_resize_refreshes_observed_rows_before_returning_to_idle() {
    let mut ui = TreeTester::with_viewport(FillDemo::default(), Size::new(400., 300.));
    assert_eq!(ui.view().built.len(), 14);
    ui.resize(400, 500);
    assert_eq!(ui.view().built.len(), 19);
    assert!(!ui.frame_pending());
    let declarations = ui.view().declarations;
    ui.frame();
    assert_eq!(ui.view().declarations, declarations);
}

#[test]
fn fill_inside_unbounded_content_keeps_the_mounted_window_small() {
    #[derive(Default)]
    struct Nested(usize);
    impl TreeView for Nested {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0 = 0;
            column().align(Align::Start).show(ui, |ui| {
                scroll().size(240., 128.).show(ui, |ui| {
                    each(0..10_000)
                        .item_height(40.)
                        .standalone()
                        .show(ui, |ui, index| {
                            self.0 += 1;
                            text(format!("Item {index}")).show(ui);
                        });
                });
            });
        }
    }

    let mut ui = TreeTester::with_viewport(Nested::default(), Size::new(400., 300.));
    assert_eq!(ui.scroll_viewports(Vertical)[1].0.height(), 300.);
    assert_eq!(ui.view().0, 14);
    ui.resize(400, 500);
    assert_eq!(ui.scroll_viewports(Vertical)[1].0.height(), 500.);
    assert_eq!(ui.view().0, 19);
    assert!(!ui.frame_pending());
}
