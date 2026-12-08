use std::{cell::RefCell, rc::Rc};

use plico_desktop::WindowOptions;
use plico_tree::{NodeId, prelude::*};
use plico_water::{WaterController, WaterSurface};

mod water_icons;

struct WaterDemo {
    water: WaterController,
    surface: Rc<RefCell<WaterSurface>>,
    stage: Option<NodeId>,
    message: &'static str,
    toolbar_offset: (f64, f64),
}

const TOOLBAR_TOP: f64 = 210.;
const TOOLBAR_WIDTH: f64 = 360.;
const TOOLBAR_HEIGHT: f64 = 46.;
const TOOLBAR_MARGIN: f64 = 12.;

impl TreeView for WaterDemo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(18.).gap(12.).background(Color::Literal(0x09131c)).show(ui, |ui| {
            row().width_full().align(Align::Center).gap(12.).show(ui, |ui| {
                text("GPU Water").font_size(20.).color(Color::Literal(0xe7f7ff)).show(ui);
                text("Drag across the surface to make waves").font_size(13.).color(Color::Literal(0x8ca9b8))
                    .show(ui);
            });
            let (stage, _) = column().width_full().height(0.).grow(1.).min_height(320.).radius(18.).clip(true)
                .border(1., Color::Literal(0x315267)).show_id(ui, |ui| {
                hosted(&self.surface).absolute(0., 0.).size_full().show(ui);
                water_controls(ui, self);
            });
            self.stage = Some(stage);
        });
    }
}

#[component]
#[rustfmt::skip]
fn water_controls(ui: &mut Ui<'_>, demo: &mut WaterDemo) {
    let bounds = demo.stage.and_then(|stage| ui.rect_of(stage));
    let [width, height] = ui.viewport_size().map(f64::from);
    let water_width = width - 36.;
    let stage_top = bounds.map_or(58., |rect| rect.y0);
    let water_height = (height - stage_top - 18.).max(320.);
    let horizontal_limit = ((water_width - TOOLBAR_WIDTH) * 0.5 - TOOLBAR_MARGIN).max(0.);
    let vertical_min = TOOLBAR_MARGIN - TOOLBAR_TOP;
    let vertical_max =
        (water_height - TOOLBAR_TOP - TOOLBAR_HEIGHT - TOOLBAR_MARGIN).max(vertical_min);
    demo.toolbar_offset.0 = demo.toolbar_offset.0.clamp(-horizontal_limit, horizontal_limit);
    demo.toolbar_offset.1 = demo.toolbar_offset.1.clamp(vertical_min, vertical_max);

    row().absolute(0., TOOLBAR_TOP as f32).width_full().justify(Justify::Center).show(ui, |ui| {
        row().gap(9.).padding(7.).radius(14.).background(Color::rgba(0x15, 0x2a, 0x3b, 209))
            .translate(demo.toolbar_offset.0 as f32, demo.toolbar_offset.1 as f32)
            .border(1., Color::Literal(0x7895a6)).show(ui, |ui| {
                let drag = drag_area("Move water controls").width(24.).height(32.).radius(8.).align(Align::Center)
                    .justify(Justify::Center).background(Color::Literal(0x294354)).show(ui, |ui| {
                        icon(&water_icons::GRIP_VERTICAL).size(15., 15.).color(Color::Literal(0x9bb2c0)).show(ui);
                    });
                let offset = (
                    (demo.toolbar_offset.0 + drag.delta.0).clamp(-horizontal_limit, horizontal_limit),
                    (demo.toolbar_offset.1 + drag.delta.1).clamp(vertical_min, vertical_max),
                );
                if offset != demo.toolbar_offset {
                    demo.toolbar_offset = offset;
                    ui.request_rebuild();
                }

                if button("Soft ripple").show(ui).clicked() {
                    demo.water.drop_at([0.28, 0.36], 0.05, 0.012);
                    demo.message = "Soft ripple at upper left";
                }
                if button("Deep drop").primary().show(ui).clicked() {
                    demo.water.drop_at([0.68, 0.52], 0.07, 0.034);
                    demo.message = "Deep drop beside the sphere";
                }
                if button("Reverse").show(ui).clicked() {
                    demo.water.drop_at([0.5, 0.72], 0.09, -0.026);
                    demo.message = "Reverse displacement near the front";
                }
            });
    });
    row().absolute(22., 20.).padding(7.).radius(9.).background(Color::rgba(0x10, 0x23, 0x32, 194)).show(ui, |ui| {
        text(demo.message).font_size(12.).color(Color::Literal(0xe4f5fb)).show(ui);
    });
}

impl WaterDemo {
    fn new() -> Self {
        let (water, surface) = WaterSurface::controlled();
        Self {
            water,
            surface: Rc::new(RefCell::new(surface)),
            stage: None,
            message: "The buttons are ordinary clickable Plico widgets",
            toolbar_offset: (0., 0.),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    plico_desktop::run_tree(
        WaterDemo::new(),
        WindowOptions::new()
            .title("Plico GPU Water")
            .initial_inner_size(960, 680)
            .min_inner_size(640, 480),
    )?;
    Ok(())
}

#[test]
fn retained_toolbar_activates_and_follows_the_pointer() {
    use plico_renderer::{
        Modifiers, Point, PointerButton, PointerEvent, PointerPhase, PointerProperties, UiEvent,
    };
    use plico_tree::TreeTester;

    let mut ui = TreeTester::new(WaterDemo::new());
    for (button, message) in [
        ("Soft ripple", "Soft ripple at upper left"),
        ("Deep drop", "Deep drop beside the sphere"),
        ("Reverse", "Reverse displacement near the front"),
    ] {
        let [x0, y0, x1, y1] = ui.find(button).unwrap().bounds;
        ui.click_point((x0 + x1) / 2., (y0 + y1) / 2.);
        assert!(ui.has_text(message));
    }

    let [x0, y0, x1, y1] = ui.find("Move water controls").unwrap().bounds;
    let x = f64::from((x0 + x1) / 2.);
    let y = f64::from((y0 + y1) / 2.);
    for (phase, dx, dy) in [
        (PointerPhase::Down, 0., 0.),
        (PointerPhase::Move, 28., 22.),
        (PointerPhase::Up, 28., 22.),
    ] {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x: x + dx,
                    y: y + dy,
                },
                button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
                buttons: if phase == PointerPhase::Up { 0 } else { 1 },
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            }),
        );
        ui.frame();
    }
    let [moved_x, moved_y, ..] = ui.find("Move water controls").unwrap().bounds;
    assert!((moved_x - x0 - 28.).abs() < 0.1);
    assert!((moved_y - y0 - 22.).abs() < 0.1);
}
