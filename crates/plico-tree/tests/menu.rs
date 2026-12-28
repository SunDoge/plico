#[path = "support/highlight.rs"]
mod highlight;

use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Demo {
    open: bool,
    rtl: bool,
    chosen: Option<&'static str>,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let direction = Direction::from_rtl(self.rtl);
        let formats = [
            MenuItem::new("pdf", "PDF"),
            MenuItem::new("svg", "SVG").radio(true),
            MenuItem::new("png", "PNG"),
            MenuItem::new("bmp", "BMP"),
        ];
        let items = [
            MenuItem::submenu("export", "Export", &formats),
            MenuItem::new("duplicate", "Duplicate"),
            MenuItem::new("delete", "Delete").disabled(true).destructive(true),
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

#[test]
fn submenu_keys_mirror_in_rtl_and_close_the_correct_level() {
    for rtl in [false, true] {
        let mut ui = TreeTester::with_viewport(
            Demo {
                rtl,
                ..Default::default()
            },
            (600., 400.),
        );
        let (forward, back) = if rtl {
            ("ArrowLeft", "ArrowRight")
        } else {
            ("ArrowRight", "ArrowLeft")
        };
        ui.click("Actions");
        let export = ui.node(SemanticRole::MenuItem, "Export");
        ui.assert_focused(export.id);

        ui.press_key(forward);
        assert_eq!(
            ui.node(SemanticRole::MenuItem, "Export").states.expanded,
            Some(true)
        );
        ui.assert_focused(ui.node(SemanticRole::MenuItem, "PDF").id);
        ui.press_key(back);
        ui.assert_focused(export.id);
        assert!(ui.view().open);
        assert_eq!(
            ui.node(SemanticRole::MenuItem, "Export").states.expanded,
            Some(false)
        );

        ui.press_key(forward);
        ui.press_key("s");
        ui.assert_focused(ui.node(SemanticRole::MenuItemRadio, "SVG").id);
        ui.press_key("Enter");
        assert_eq!(ui.view().chosen, Some("svg"));
        assert!(!ui.view().open);

        ui.click("Actions");
        ui.press_key(forward);
        ui.press_key("Tab");
        assert!(!ui.view().open);
        ui.assert_focused(ui.node(SemanticRole::Button, "After").id);
    }
}

#[test]
fn submenu_preserves_a_diagonal_pointer_path_for_its_grace_period() {
    let mut ui = TreeTester::with_viewport(Demo::default(), (650., 440.));
    ui.click("Actions");
    let export = ui.node(SemanticRole::MenuItem, "Export").bounds;
    let duplicate = ui.node(SemanticRole::MenuItem, "Duplicate").bounds;
    let move_to = |ui: &mut TreeTester<Demo>, x: f32, y: f32| {
        ui.dispatch_event(UiEvent::mouse_move(Point::new(x.into(), y.into())));
    };
    move_to(&mut ui, export[0] + 8., (export[1] + export[3]) * 0.5);
    let submenu = ui.node(SemanticRole::Menu, "Export");
    assert!(submenu.bounds[0] >= export[2]);
    move_to(&mut ui, duplicate[2] - 5., duplicate[1] + 3.);
    assert_eq!(
        ui.node(SemanticRole::MenuItem, "Export").states.expanded,
        Some(true)
    );
    ui.advance(Duration::from_millis(299));
    assert_eq!(
        ui.node(SemanticRole::MenuItem, "Export").states.expanded,
        Some(true)
    );
    ui.advance(Duration::from_millis(1));
    assert_eq!(
        ui.node(SemanticRole::MenuItem, "Export").states.expanded,
        Some(false)
    );
    ui.assert_focused(ui.node(SemanticRole::MenuItem, "Duplicate").id);
}

#[test]
fn menu_skips_disabled_commands_wraps_and_restores_focus_after_activation() {
    let mut ui = TreeTester::with_viewport(Demo::default(), (600., 400.));
    let target = ui.node(SemanticRole::Button, "Actions").id;
    ui.focus(target);

    for (opening_key, label) in [("ArrowDown", "Export"), ("ArrowUp", "Duplicate")] {
        ui.press_key(opening_key);
        let _ = ui.node(SemanticRole::Menu, "Actions");
        ui.assert_focused(ui.node(SemanticRole::MenuItem, label).id);
        ui.press_keys(&["Home", "ArrowUp"]);
        ui.assert_focused(ui.node(SemanticRole::MenuItem, "Duplicate").id);
        highlight::assert_highlight(&mut ui, SemanticRole::MenuItem, "Duplicate");
        ui.press_key("Enter");
        assert_eq!(ui.view().chosen, Some("duplicate"));
        assert!(!ui.view().open);
        ui.assert_focused(target);
    }
}
