//! Native window zoom maps the retained tree's layout, input, and IME together.
use std::{cell::RefCell, rc::Rc};

use plico_desktop::{WindowOptions, ZoomController, ZoomSource};
use plico_editor::{CodeEditor, CodeEditorState};
use plico_tree::prelude::*;

struct Demo {
    zoom: ZoomController,
    count: u32,
    editor: Rc<RefCell<CodeEditor>>,
}

impl Demo {
    fn new(zoom: ZoomController) -> Self {
        Self {
            zoom,
            count: 0,
            editor: Rc::new(RefCell::new(CodeEditor::new(CodeEditorState::new("")))),
        }
    }
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().show(ui, |ui| {
            column().width_full().padding(28.).gap(20.).show(ui, |ui| {
                text("Window zoom").font_size(28.).weight(700).show(ui);
                text("Native scale, layout, hit testing and IME geometry share one zoom factor.")
                    .font_size(15.)
                    .color(Color::Muted)
                    .show(ui);
                row().gap(10.).align(Align::Center).show(ui, |ui| {
                    let factor = self.zoom.factor();
                    if button("−").aria_label("Zoom out").show(ui).clicked() {
                        self.zoom.set((factor - 0.25).max(0.5));
                    }
                    fmt!("{:.0}%", factor * 100.)
                        .font_size(20.)
                        .weight(600)
                        .show(ui);
                    if button("+").aria_label("Zoom in").show(ui).clicked() {
                        self.zoom.set((factor + 0.25).min(3.));
                    }
                    if button("Reset").show(ui).clicked() {
                        self.zoom.set(1.);
                    }
                });
                text("Ctrl + / Ctrl − / Ctrl 0 · macOS also supports Command")
                    .font_size(14.)
                    .color(Color::Muted)
                    .show(ui);
                column()
                    .padding(22.)
                    .gap(16.)
                    .radius(12.)
                    .background(Color::Panel)
                    .border(1., Color::Border)
                    .show(ui, |ui| {
                        text("Try the controls at every scale")
                            .font_size(20.)
                            .weight(600)
                            .show(ui);
                        if button(format!("Clicked {} times", self.count))
                            .primary()
                            .show(ui)
                            .clicked()
                        {
                            self.count += 1;
                        }
                        text("Zoomed editor · Type, select and try an IME here").show(ui);
                        hosted(&self.editor)
                            .aria_label("Zoomed editor")
                            .width_full()
                            .height(72.)
                            .radius(8.)
                            .clip(true)
                            .show(ui);
                        for index in 0u64..12 {
                            ui.keyed(index, |ui| {
                                fmt!("Scrollable row {index:02}").font_size(15.).show(ui)
                            });
                        }
                    });
            });
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    let zoom = ZoomController::default();
    let source = TreeSource::with_clock(Demo::new(zoom.clone()), plico::SystemClock::default());
    plico_desktop::run_source(
        ZoomSource::with_controller(Box::new(source), zoom),
        WindowOptions::new()
            .title("Plico gallery · Window zoom")
            .initial_inner_size(900, 760),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::{
        FrameSource, ImeEvent, Modifiers, Point, PointerButton, PointerEvent, PointerPhase,
        PointerProperties, Scene, TextContext, UiEvent,
    };

    fn click(source: &mut ZoomSource, text: &mut TextContext, point: Point) {
        for phase in [PointerPhase::Down, PointerPhase::Up] {
            let event = UiEvent::Pointer(PointerEvent {
                phase,
                position: point,
                button: Some(PointerButton::Primary),
                buttons: if phase == PointerPhase::Down { 1 } else { 0 },
                modifiers: Modifiers::empty(),
                properties: PointerProperties::default(),
            });
            source.prepare_for_input(text, &event).unwrap();
            source.handle_event(event);
        }
    }

    fn node_center(source: &ZoomSource, label: &str) -> Point {
        let snapshot = source.semantic_snapshot().unwrap();
        let node = snapshot
            .nodes
            .iter()
            .find(|node| node.label.as_deref() == Some(label))
            .unwrap();
        let [x0, y0, x1, y1] = node.bounds;
        Point {
            x: f64::from((x0 + x1) * 0.5),
            y: f64::from((y0 + y1) * 0.5),
        }
    }

    #[test]
    fn retained_zoom_maps_input_and_ime_geometry_into_window_space() {
        let zoom = ZoomController::default();
        let mut inner = TreeSource::new(Demo::new(zoom.clone()));
        inner.set_semantics_enabled(true);
        let editor = Rc::clone(&inner.view().editor);
        let mut source = ZoomSource::with_controller(Box::new(inner), zoom.clone());
        let mut text = TextContext::new();

        let render = |source: &mut ZoomSource, text: &mut TextContext| {
            source
                .render_frame(&mut Scene::new(), text, (900, 760), 1.)
                .unwrap()
        };
        assert!(render(&mut source, &mut text).0 > 0);
        let increase = node_center(&source, "Zoom in");
        click(&mut source, &mut text, increase);
        assert_eq!(zoom.factor(), 1.25);

        render(&mut source, &mut text);
        let counter = node_center(&source, "Clicked 0 times");
        click(&mut source, &mut text, counter);
        render(&mut source, &mut text);
        let _ = node_center(&source, "Clicked 1 times");

        let editor_center = node_center(&source, "Zoomed editor");
        click(&mut source, &mut text, editor_center);
        assert!(
            source
                .handle_event(UiEvent::Ime(ImeEvent::Commit("世界".into())))
                .handled
        );
        render(&mut source, &mut text);
        let ime = source
            .ime_state()
            .expect("focused editor has window-space IME state");
        assert_eq!(ime.surrounding_text, "世界");
        assert!(ime.cursor_area[1] > counter.y);
        let relative = plico_renderer::Widget::ime_cursor_area(&*editor.borrow()).unwrap();
        let caret_height = ime.cursor_area[3] - ime.cursor_area[1];
        assert!((caret_height - f64::from(relative[3] - relative[1]) * 1.25).abs() < 0.01);

        let reset = node_center(&source, "Reset");
        click(&mut source, &mut text, reset);
        assert_eq!(zoom.factor(), 1.);
    }
}
