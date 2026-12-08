use std::time::Duration;

use plico::Direction;
use plico_renderer::{Point, PointerEvent, PointerPhase, SemanticNode, SemanticRole, UiEvent};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Demo {
    open: bool,
    rtl: bool,
    chosen: Option<&'static str>,
}

impl TreeView for Demo {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let direction = if self.rtl {
            Direction::Rtl
        } else {
            Direction::Ltr
        };
        let formats = [
            MenuItem::new("pdf", "PDF"),
            MenuItem::new("svg", "SVG").radio(true),
            MenuItem::new("png", "PNG"),
            MenuItem::new("bmp", "BMP"),
        ];
        let items = [
            MenuItem::submenu("export", "Export", &formats),
            MenuItem::new("duplicate", "Duplicate"),
            MenuItem::new("delete", "Delete")
                .disabled(true)
                .destructive(true),
        ];
        column().padding(32.).gap(8.).show(ui, |ui| {
            ui.provide(direction, |ui| {
                if let Some(command) = menu("Actions", &mut self.open).show(ui, &items) {
                    self.chosen = Some(command);
                }
            });
            button("After").show(ui);
        });
    }
}

fn control(t: &TreeTester<Demo>, role: SemanticRole, label: &str) -> SemanticNode {
    t.semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .clone()
}

#[test]
fn submenu_keys_mirror_in_rtl_and_close_the_correct_level() {
    for rtl in [false, true] {
        let mut ui = TreeTester::with_viewport(
            Demo {
                rtl,
                ..Default::default()
            },
            Size::new(600., 400.),
        );
        let (forward, back) = if rtl {
            ("ArrowLeft", "ArrowRight")
        } else {
            ("ArrowRight", "ArrowLeft")
        };
        ui.click("Actions");
        let export = control(&ui, SemanticRole::MenuItem, "Export");
        assert_eq!(ui.semantics().focus, Some(export.id));

        ui.press_key(forward);
        assert_eq!(
            control(&ui, SemanticRole::MenuItem, "Export")
                .states
                .expanded,
            Some(true)
        );
        assert_eq!(
            ui.semantics().focus,
            Some(control(&ui, SemanticRole::MenuItem, "PDF").id)
        );
        ui.press_key(back);
        assert_eq!(ui.semantics().focus, Some(export.id));
        assert!(ui.view().open);
        assert_eq!(
            control(&ui, SemanticRole::MenuItem, "Export")
                .states
                .expanded,
            Some(false)
        );

        ui.press_key(forward);
        ui.press_key("s");
        assert_eq!(
            ui.semantics().focus,
            Some(control(&ui, SemanticRole::MenuItemRadio, "SVG").id)
        );
        ui.press_key("Enter");
        assert_eq!(ui.view().chosen, Some("svg"));
        assert!(!ui.view().open);

        ui.click("Actions");
        ui.press_key(forward);
        ui.press_key("Tab");
        assert!(!ui.view().open);
        assert_eq!(
            ui.semantics().focus,
            Some(control(&ui, SemanticRole::Button, "After").id)
        );
    }
}

#[test]
fn submenu_preserves_a_diagonal_pointer_path_for_its_grace_period() {
    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(650., 440.));
    ui.click("Actions");
    let export = control(&ui, SemanticRole::MenuItem, "Export").bounds;
    let duplicate = control(&ui, SemanticRole::MenuItem, "Duplicate").bounds;
    let move_to = |ui: &mut TreeTester<Demo>, x: f32, y: f32| {
        ui.source.dispatch(
            &mut ui.text,
            UiEvent::Pointer(PointerEvent {
                phase: PointerPhase::Move,
                position: Point {
                    x: x.into(),
                    y: y.into(),
                },
                button: None,
                buttons: 0,
                modifiers: Default::default(),
                properties: Default::default(),
            }),
        );
        ui.frame();
    };
    move_to(&mut ui, export[0] + 8., (export[1] + export[3]) * 0.5);
    let submenu = control(&ui, SemanticRole::Menu, "Export");
    assert!(submenu.bounds[0] >= export[2]);
    move_to(&mut ui, duplicate[2] - 5., duplicate[1] + 3.);
    assert_eq!(
        control(&ui, SemanticRole::MenuItem, "Export")
            .states
            .expanded,
        Some(true)
    );
    ui.advance(Duration::from_millis(299));
    assert_eq!(
        control(&ui, SemanticRole::MenuItem, "Export")
            .states
            .expanded,
        Some(true)
    );
    ui.advance(Duration::from_millis(1));
    assert_eq!(
        control(&ui, SemanticRole::MenuItem, "Export")
            .states
            .expanded,
        Some(false)
    );
    assert_eq!(
        ui.semantics().focus,
        Some(control(&ui, SemanticRole::MenuItem, "Duplicate").id)
    );
}

#[test]
fn menu_skips_disabled_commands_wraps_and_restores_focus_after_activation() {
    use plico_renderer::{FrameSource, SemanticAction};

    let mut ui = TreeTester::with_viewport(Demo::default(), Size::new(600., 400.));
    let target = control(&ui, SemanticRole::Button, "Actions").id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();

    for (opening_key, label) in [("ArrowDown", "Export"), ("ArrowUp", "Duplicate")] {
        ui.press_key(opening_key);
        let _ = control(&ui, SemanticRole::Menu, "Actions");
        assert_eq!(
            ui.semantics().focus,
            Some(control(&ui, SemanticRole::MenuItem, label).id)
        );
        ui.press_key("Home");
        ui.press_key("ArrowUp");
        assert_eq!(
            ui.semantics().focus,
            Some(control(&ui, SemanticRole::MenuItem, "Duplicate").id)
        );
        assert_duplicate_highlight_paints_legibly(&mut ui);
        ui.press_key("Enter");
        assert_eq!(ui.view().chosen, Some("duplicate"));
        assert!(!ui.view().open);
        assert_eq!(ui.semantics().focus, Some(target));
    }
}

fn assert_duplicate_highlight_paints_legibly(ui: &mut TreeTester<Demo>) {
    use kurbo::{Point, Rect};
    use peniko::Brush;
    use plico_renderer::PaintCommand;
    use plico_tree::style::resolve_color;

    ui.advance(Duration::from_millis(350));
    let [left, top, right, bottom] = control(ui, SemanticRole::MenuItem, "Duplicate")
        .bounds
        .map(f64::from);
    let row = Rect::new(left, top, right, bottom);
    let theme = ui.source.tree.theme();
    let ink = resolve_color(theme, Color::OnAccent);
    assert!(theme.contrast_ratio(Color::Accent, Color::OnAccent) >= 4.5);
    assert!(
        ui.scene
            .flattened()
            .commands
            .iter()
            .any(|command| match command {
                PaintCommand::Paragraph { request, .. } => {
                    request.text.as_ref() == "Duplicate"
                        && request.color == ink.to_rgba8().to_u8_array()
                }
                PaintCommand::GlyphRun {
                    brush: Brush::Solid(color),
                    transform,
                    glyphs,
                    ..
                } => {
                    *color == ink
                        && glyphs.first().is_some_and(|glyph| {
                            row.contains(
                                *transform * Point::new(f64::from(glyph.x), f64::from(glyph.y)),
                            )
                        })
                }
                _ => false,
            })
    );
}
