//! Toolbar composition must produce real flexible layout, not an unused builder.
use plico::{
    UiContext,
    widgets::{button, toolbar, toolbar_spacer},
};
use plico_renderer::{FrameSource, TextContext};
use plico_renderer::{SemanticRole, SemanticToggleState};
use plico_runtime::testing::Tester;
use plico_runtime::{HostView, Source};

struct Toolbar;
impl HostView for Toolbar {
    fn show(&mut self, cx: &mut UiContext) {
        toolbar(cx).children(|cx| {
            button(cx).text("Leading");
            toolbar_spacer(cx);
            button(cx).text("Trailing");
        });
    }
}

#[derive(Default)]
struct Commands {
    pinned: bool,
    locked: bool,
    menu: plico::PopoverState,
    saved: usize,
    exported: usize,
    duplicated: usize,
    wraps: bool,
}

impl HostView for Commands {
    #[plico::component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        use plico::prelude::*;
        column(cx).children(|cx| {
            toolbar(cx)
                .aria_label("File actions")
                .wrap(self.wraps)
                .children(|cx| {
                    if button(cx).text("Save").clicked() {
                        self.saved += 1;
                    }
                    toolbar_spacer(cx);
                    toggle_group(cx, "Flags").children(|cx| {
                        toggle_button(cx, "Keep pinned", &mut self.pinned).response();
                        toggle_button(cx, "Locked", &mut self.locked)
                            .disabled(true)
                            .response();
                    });
                    menu(cx, &mut self.menu, "Export format")
                        .ghost_trigger()
                        .children(|cx| {
                            if menu_item(cx, "Export as PDF").clicked() {
                                self.exported += 1;
                            }
                        });
                    if button(cx).text("Duplicate").clicked() {
                        self.duplicated += 1;
                    }
                });
            button(cx).text("Outside");
        });
    }
}

#[test]
fn expanding_while_the_overflow_is_open_reveals_the_original_commands() {
    let mut ui = Tester::new(Commands::default(), 180, 210).unwrap();
    ui.settle().unwrap();
    ui.click("More").unwrap();
    ui.settle().unwrap();
    assert!(
        ui.get_by_role(SemanticRole::MenuItemCheckBox, "Keep pinned")
            .is_ok()
    );

    ui.resize(620, 210).unwrap();
    ui.settle().unwrap();
    assert!(
        ui.get_by_role(SemanticRole::MenuItemCheckBox, "Keep pinned")
            .is_err()
    );
    assert!(!ui.has_text("More"));
    ui.click("Keep pinned").unwrap();
    assert!(ui.view().pinned);
}

#[test]
fn wrapping_toolbar_keeps_its_controls_out_of_the_overflow_menu() {
    let mut ui = Tester::new(
        Commands {
            wraps: true,
            ..Default::default()
        },
        180,
        260,
    )
    .unwrap();
    ui.settle().unwrap();
    assert!(!ui.has_text("More"));
    assert!(ui.has_text("Export format"));
    assert!(ui.has_text("Keep pinned"));
}

#[test]
fn toolbar_resizes_without_losing_controls_and_forwards_overflow_actions() {
    let mut ui = Tester::new(Commands::default(), 620, 210).unwrap();
    let original = ui.get_by_role(SemanticRole::Button, "Keep pinned").unwrap();
    assert!(!ui.has_text("More"));
    ui.click("Save").unwrap();

    ui.resize(180, 210).unwrap();
    ui.settle().unwrap();
    assert!(ui.has_text("Save"));
    assert!(!ui.has_text("Keep pinned"));
    ui.click("More").unwrap();
    ui.settle().unwrap();
    let pinned = ui
        .get_by_role(SemanticRole::MenuItemCheckBox, "Keep pinned")
        .unwrap();
    let locked = ui
        .get_by_role(SemanticRole::MenuItemCheckBox, "Locked")
        .unwrap();
    let export = ui
        .get_by_role(SemanticRole::MenuItem, "Export format")
        .unwrap();
    assert_eq!(pinned.states.checked, Some(SemanticToggleState::Off));
    assert!(locked.disabled);
    assert!(pinned.bounds[1] < export.bounds[1]);
    ui.click("Keep pinned").unwrap();
    assert!(ui.view().pinned);
    assert_eq!(ui.view().saved, 1);

    ui.click("More").unwrap();
    ui.settle().unwrap();
    let pinned = ui
        .get_by_role(SemanticRole::MenuItemCheckBox, "Keep pinned")
        .unwrap();
    assert_eq!(pinned.states.checked, Some(SemanticToggleState::On));
    ui.click("Export format").unwrap();
    ui.settle().unwrap();
    assert!(ui.view().menu.is_open());
    let submenu = ui
        .get_by_role(SemanticRole::MenuItem, "Export as PDF")
        .unwrap();
    assert!(submenu.bounds[2] - submenu.bounds[0] > 0.);
    ui.click("Export as PDF").unwrap();
    assert_eq!(ui.view().exported, 1);
    assert!(!ui.view().menu.is_open());

    ui.click("More").unwrap();
    ui.settle().unwrap();
    ui.click("Duplicate").unwrap();
    assert_eq!(ui.view().duplicated, 1);

    ui.resize(620, 210).unwrap();
    ui.settle().unwrap();
    let restored = ui.get_by_role(SemanticRole::Button, "Keep pinned").unwrap();
    assert_eq!(restored.id, original.id);
    assert_eq!(restored.states.pressed, Some(SemanticToggleState::On));
    assert!(!ui.has_text("More"));
}

#[test]
fn spacer_absorbs_extra_width_and_keeps_trailing_action_at_the_end() {
    let mut source = Source::new(Toolbar);
    let mut text = TextContext::new();
    let mut edges = Vec::new();
    for width in [400, 700] {
        source.build_frame(&mut text, width, 200);
        let find = |label: &str| {
            source
                .placed_nodes()
                .iter()
                .find(|placed| placed.paint.text.as_deref() == Some(label))
                .unwrap()
                .rect
        };
        let leading = find("Leading");
        let trailing = find("Trailing");
        assert!(trailing[0] > leading[2] + 100.);
        edges.push((leading[0], width as f32 - trailing[2]));
    }
    assert!((edges[0].0 - edges[1].0).abs() < 1.);
    assert!((edges[0].1 - edges[1].1).abs() < 1.);
}
