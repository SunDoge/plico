use plico_renderer::{SemanticNode, SemanticRole, SemanticToggleState};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Document {
    saves: usize,
    pinned: bool,
    menu: bool,
    exports: usize,
    view: usize,
    wraps: bool,
}

impl TreeView for Document {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().gap(8.).show(ui, |ui| {
            toolbar().aria_label("Document").wrap(self.wraps).show(ui, |ui| {
                if button("Save").show(ui).clicked() {
                    self.saves += 1;
                }
                spacer().show(ui);
                row().group("Flags").gap(4.).show(ui, |ui| {
                    toggle_button("Keep pinned", &mut self.pinned).show(ui);
                    button("Locked").disabled(true).show(ui);
                });
                segmented(&mut self.view, &["List", "Grid", "Columns"]).show(ui);
                if menu("Format", &mut self.menu).show(ui, &[MenuItem::new("Export PDF", "Export PDF")]).is_some() {
                    self.exports += 1;
                }
            });
            button("Outside").show(ui);
        });
    }
}

fn control(ui: &TreeTester<Document>, role: SemanticRole, label: &str) -> Option<SemanticNode> {
    ui.semantics()
        .nodes
        .iter()
        .find(|node| node.role == role && node.label.as_deref() == Some(label))
        .cloned()
}

#[test]
fn toolbar_overflow_preserves_identity_and_forwards_stateful_actions() {
    let mut ui = TreeTester::with_viewport(Document::default(), Size::new(620., 300.));
    let pinned = control(&ui, SemanticRole::Button, "Keep pinned").unwrap();
    assert!(control(&ui, SemanticRole::Button, "More").is_none());
    ui.click("Save");
    assert_eq!(ui.view().saves, 1);

    ui.resize(166, 300);
    assert!(control(&ui, SemanticRole::Button, "Keep pinned").is_none());
    assert!(control(&ui, SemanticRole::Button, "Save").is_some());
    ui.click("More");
    let overflow = control(&ui, SemanticRole::MenuItemCheckBox, "Keep pinned").unwrap();
    assert_eq!(overflow.states.checked, Some(SemanticToggleState::Off));
    assert!(
        control(&ui, SemanticRole::MenuItem, "Locked")
            .unwrap()
            .disabled
    );
    ui.click("Keep pinned");
    assert!(ui.view().pinned);

    ui.click("More");
    let overflow = control(&ui, SemanticRole::MenuItemCheckBox, "Keep pinned").unwrap();
    assert_eq!(overflow.states.checked, Some(SemanticToggleState::On));
    ui.click("Columns");
    assert_eq!(ui.view().view, 2);

    ui.click("More");
    ui.resize(620, 300);
    assert!(control(&ui, SemanticRole::Menu, "More").is_none());
    assert!(control(&ui, SemanticRole::Button, "More").is_none());
    let restored = control(&ui, SemanticRole::Button, "Keep pinned").unwrap();
    assert_eq!(restored.id, pinned.id);
    assert_eq!(restored.states.pressed, Some(SemanticToggleState::On));
    assert_eq!(
        control(&ui, SemanticRole::RadioButton, "Columns")
            .unwrap()
            .states
            .checked,
        Some(SemanticToggleState::On)
    );
}

#[test]
fn a_wrapping_toolbar_keeps_commands_inline() {
    let ui = TreeTester::with_viewport(
        Document {
            wraps: true,
            ..Default::default()
        },
        Size::new(166., 300.),
    );
    assert!(control(&ui, SemanticRole::Button, "More").is_none());
    assert!(control(&ui, SemanticRole::Button, "Keep pinned").is_some());
    assert!(control(&ui, SemanticRole::RadioButton, "Columns").is_some());
}

#[test]
fn overflow_menu_opens_a_hidden_trigger_menu_from_more_and_closes_on_resize() {
    let mut ui = TreeTester::with_viewport(Document::default(), Size::new(166., 300.));
    assert!(control(&ui, SemanticRole::Button, "Format").is_none());
    let more = control(&ui, SemanticRole::Button, "More").unwrap();
    ui.click("More");
    ui.click("Format");
    assert!(ui.view().menu);
    let popup = control(&ui, SemanticRole::Menu, "Format").unwrap();
    assert!(popup.bounds[1] >= more.bounds[3]);
    assert_eq!(
        ui.semantics().focus,
        Some(
            control(&ui, SemanticRole::MenuItem, "Export PDF")
                .unwrap()
                .id
        )
    );
    ui.click("Export PDF");
    assert_eq!(ui.view().exports, 1);
    assert!(!ui.view().menu);
    assert_eq!(ui.semantics().focus, Some(more.id));

    ui.click("More");
    ui.click("Format");
    ui.resize(620, 300);
    assert!(!ui.view().menu);
    let trigger = control(&ui, SemanticRole::Button, "Format").unwrap();
    assert_eq!(ui.semantics().focus, Some(trigger.id));
    assert!(control(&ui, SemanticRole::Menu, "Format").is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn native_overflow_command_uses_the_visible_anchor_and_rejects_a_late_reply() {
    use plico_renderer::{
        EffectCompletion, FrameSource,
        platform::{EffectPayload, EffectResult},
    };

    #[derive(Default)]
    struct Native {
        picked: Option<String>,
    }

    impl TreeView for Native {
        fn show(&mut self, ui: &mut Ui<'_>) {
            toolbar().show(ui, |ui| {
                button("A command with a longer name").show(ui);
                let picked = native_menu_button("Export").show(ui, || {
                    vec![plico::ContextMenuCommand::new("pdf", "PDF").into()]
                });
                if picked.is_some() {
                    self.picked = picked;
                }
            });
        }
    }

    let mut ui = TreeTester::with_viewport(Native::default(), Size::new(165., 280.));
    let snapshot = ui.semantics();
    let more = snapshot
        .node_by_role(SemanticRole::Button, "More", None)
        .unwrap();
    let selected = |request: &plico_renderer::EffectRequest| EffectCompletion {
        id: request.id,
        op: request.payload.op(),
        result: EffectResult::ContextMenuSelection(Some("pdf".into())),
    };

    ui.click("More");
    ui.click("Export");
    let request = ui.source.take_effect().unwrap();
    let EffectPayload::ContextMenuShow(menu) = &request.payload else {
        panic!("expected the native menu")
    };
    let position = menu.position.as_ref().unwrap();
    assert_eq!(position.x, more.bounds[0].round() as i32);
    assert_eq!(position.y, more.bounds[3].round() as i32);
    ui.source.complete_effect(selected(&request));
    assert_eq!(ui.view().picked.as_deref(), Some("pdf"));

    ui.view_mut().picked = None;
    ui.frame();
    ui.click("More");
    ui.click("Export");
    let request = ui.source.take_effect().unwrap();
    ui.resize(620, 280);
    ui.source.complete_effect(selected(&request));
    assert_eq!(ui.view().picked, None);
}
