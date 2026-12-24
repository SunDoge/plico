use plico_renderer::{PaintCommand, Point, SemanticRole, UiEvent};
use plico_tree::{TreeTester, prelude::*};
use plico_ui::nova;
use std::time::Duration;

#[derive(Default)]
struct Panel {
    open: bool,
    value: String,
}

impl TreeView for Panel {
    fn theme(&self) -> Theme {
        nova::theme(false)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(16.).gap(12.).show(ui, |ui| {
            nova::button("Open").primary().tooltip_immediate("Show details").show(ui);
            nova::field(text_input("Name", &mut self.value)).show(ui);
        });
        nova::dialog("Example", self.open).width(300.).show(ui, |ui| {
            text("Details").show(ui);
        });
    }
}

fn scale(ui: &TreeTester<Panel>) -> Option<f64> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            PaintCommand::Fill {
                shape, transform, ..
            } if shape.continuous_geometry()?.rect.width() == 300. => {
                Some(transform.as_coeffs()[0])
            }
            _ => None,
        })
}

fn open(ui: &mut TreeTester<Panel>, value: bool) {
    ui.source.update(|v| v.open = value);
    ui.frame();
}

#[test]
fn dialog_can_reverse_during_entry_and_exit() {
    let mut ui = TreeTester::new(Panel::default());
    open(&mut ui, true);
    ui.advance(Duration::from_millis(30));
    let entering = scale(&ui).unwrap();
    assert!(entering > 0.95 && entering < 1.);
    open(&mut ui, false);
    assert_eq!(scale(&ui), Some(entering));
    ui.advance(Duration::from_millis(25));
    let exiting = scale(&ui).unwrap();
    assert!(exiting < entering && exiting > 0.95);
    open(&mut ui, true);
    assert_eq!(scale(&ui), Some(exiting));
    ui.advance(Duration::from_millis(120));
    assert_eq!(scale(&ui), Some(1.));
    open(&mut ui, false);
    ui.advance(Duration::from_millis(120));
    assert_eq!(scale(&ui), None);
}

fn button_y(ui: &TreeTester<Panel>) -> f64 {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            PaintCommand::Fill {
                shape, transform, ..
            } if shape.continuous_geometry()?.rect.height() == 32. => {
                Some(shape.continuous_geometry()?.rect.y0 + transform.as_coeffs()[5])
            }
            _ => None,
        })
        .unwrap()
}

fn has_ring(ui: &TreeTester<Panel>) -> bool {
    ui.scene.flattened().commands.iter().any(|cmd| {
        matches!(cmd, PaintCommand::Fill {shape,..}
        if shape.continuous_geometry().is_some_and(|g| g.width==3. && g.rect.height()==38.))
    })
}

#[test]
fn press_moves_only_paint_and_focus_draws_a_three_pixel_ring() {
    let mut ui = TreeTester::new(Panel::default());
    let bounds = ui.node_bounds(SemanticRole::Button, "Open");
    let [down, up] = UiEvent::click(Point {
        x: f64::from(bounds[0]) + 4.,
        y: f64::from(bounds[1]) + 4.,
    });
    let rest = button_y(&ui);
    ui.dispatch_event(down);
    ui.advance(Duration::from_millis(50));
    assert!(button_y(&ui) > rest && button_y(&ui) < rest + 1.);
    ui.advance(Duration::from_millis(150));
    assert_eq!(button_y(&ui), rest + 1.);
    assert_eq!(ui.node_bounds(SemanticRole::Button, "Open"), bounds);
    ui.dispatch_event(up);
    ui.advance(Duration::from_millis(160));
    assert_eq!(button_y(&ui), rest);
    assert!(!has_ring(&ui));
    ui.focus_input("Name");
    ui.advance(Duration::from_millis(60));
    assert!(has_ring(&ui));
}

#[test]
fn reduced_motion_skips_zoom_and_press_but_keeps_focus_feedback() {
    let mut ui = TreeTester::new(Panel::default());
    ui.set_reduced_motion(true);
    let rest = button_y(&ui);
    let [down, up] = UiEvent::click(Point { x: 21., y: 21. });
    ui.dispatch_event(down);
    ui.advance(Duration::from_millis(200));
    assert_eq!(button_y(&ui), rest);
    ui.dispatch_event(up);
    ui.focus_input("Name");
    assert!(has_ring(&ui));
    open(&mut ui, true);
    assert_eq!(scale(&ui), Some(1.));
    open(&mut ui, false);
    assert_eq!(scale(&ui), None);
}

#[test]
fn tooltip_follows_hover_and_reverses_before_disappearing() {
    let mut ui = TreeTester::new(Panel::default());
    let zoomed = |ui: &TreeTester<Panel>| {
        ui.scene.flattened().commands.iter().any(|cmd|
        matches!(cmd,PaintCommand::BoxShadow {transform,..} if transform.as_coeffs()[0]<1.))
    };
    ui.move_pointer(21., 21.);
    ui.advance(Duration::from_millis(40));
    assert!(zoomed(&ui));
    ui.move_pointer(1., 1.);
    ui.advance(Duration::from_millis(40));
    assert!(zoomed(&ui));
    ui.advance(Duration::from_millis(160));
    assert!(!zoomed(&ui));
    assert!(!ui.frame_pending());
}

#[test]
fn flipped_popup_enters_from_the_bottom_edge() {
    struct Popup(bool);
    impl TreeView for Popup {
        fn theme(&self) -> Theme {
            nova::theme(false)
        }

        #[rustfmt::skip]
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().justify(Justify::End).show(ui, |ui| {
                anchored_popover("Options", &mut self.0).show(ui, |ui| {
                    nova::button("Choice").primary().show(ui);
                });
            });
        }
    }
    let mut ui = TreeTester::new(Popup(false));
    ui.source.update(|v| v.0 = true);
    ui.frame();
    let bounds = ui.node_bounds(SemanticRole::Button, "Choice");
    ui.advance(Duration::from_millis(35));
    let scene = ui.scene.flattened();
    let (scale, bottom) = scene
        .commands
        .iter()
        .find_map(|cmd| {
            let PaintCommand::Fill {
                shape, transform, ..
            } = cmd
            else {
                return None;
            };
            let g = shape.continuous_geometry()?;
            let scale = transform.as_coeffs()[0];
            (scale < 1. && g.rect.height() == 32.)
                .then(|| (scale, transform.as_coeffs()[5] + scale * g.rect.y1))
        })
        .unwrap();
    assert!(scale > 0.95);
    assert!(bottom > f64::from(bounds[3]));
    ui.advance(Duration::from_millis(250));
    assert_eq!(ui.node_bounds(SemanticRole::Button, "Choice"), bounds);
}
