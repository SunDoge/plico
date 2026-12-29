use plico_shadcn::{self as shadcn, SelectionState};
use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Controls {
    dark: bool,
    enabled: bool,
    value: String,
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        shadcn::theme(self.dark)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        shadcn::card().show(ui, |ui| {
            shadcn::sidebar_item("Account", SelectionState::Inactive, 0).show(ui);
            shadcn::field(text_input("Name", &mut self.value)).show(ui);
            shadcn::switch("Enabled", &mut self.enabled).show(ui);
            row().gap(8.).show(ui, |ui| {
                shadcn::button("Save").primary().show(ui);
                shadcn::button("Reset").ghost().show(ui);
                shadcn::icon_button("More").show_children(ui, |_| {});
            });
        });
    }
}

#[test]
fn nova_metrics_can_be_applied_without_replacing_the_palette() {
    for dark in [false, true] {
        let mut desktop = plico_ui::desktop_theme(dark);
        let nova = shadcn::theme(dark);
        assert_ne!(desktop.accent, nova.accent);
        desktop.metrics = shadcn::metrics();
        assert_eq!(desktop.metrics, nova.metrics);
        assert_eq!(desktop.metrics.collection_row_height, 32);
        assert_eq!(desktop.metrics.label_size, 12);
        assert_eq!(desktop.metrics.font_size, 14);
        assert_eq!(desktop.metrics.focus_ring_width, 3.);
        assert!(!desktop.metrics.desktop_chrome);
    }
}

#[test]
fn nova_sizes_and_switch_hit_testing_survive_theme_changes() {
    let mut ui = TreeTester::new(Controls::default());
    let bounds = |ui: &TreeTester<Controls>| {
        ["Account", "Save", "Reset", "More"].map(|name| ui.node_bounds(SemanticRole::Button, name))
    };
    let base = bounds(&ui);
    for [_, top, _, bottom] in base {
        assert_eq!(bottom - top, 32.);
    }
    assert_eq!(base[3][2] - base[3][0], 32.);
    let [_, top, _, bottom] = ui.node_bounds(SemanticRole::TextInput, "Name");
    assert_eq!(bottom - top, 32.);
    let [l, t, r, b] = ui.node_bounds(SemanticRole::Switch, "Enabled");
    ui.click_point((l + r) / 2., (t + b) / 2.);
    assert!(ui.view().enabled);
    ui.view_mut().dark = true;
    ui.advance(Duration::from_millis(250));
    assert_eq!(bounds(&ui), base);
    let [l, t, r, b] = ui.node_bounds(SemanticRole::Switch, "Enabled");
    ui.click_point((l + r) / 2., (t + b) / 2.);
    assert!(!ui.view().enabled);
}

#[derive(Debug, PartialEq)]
enum Action {
    Open(u32),
}

struct Props<'a> {
    id: u32,
    label: &'a str,
    hint: Option<&'a str>,
}

fn entry(props: Props<'_>) -> impl Component<Response = Option<Action>> + '_ {
    component_view(move |ui| render_entry(ui, props))
}

#[rustfmt::skip]
#[component]
fn render_entry(ui: &mut Ui<'_>, props: Props<'_>) -> Option<Action> {
    row().gap(8.).show(ui, |ui| {
        if let Some(hint) = props.hint {
            text(hint).show(ui);
        }
        shadcn::button(props.label).show(ui).clicked().then_some(Action::Open(props.id))
    }).inner
}

#[test]
fn borrowed_props_and_typed_actions_keep_identity_and_settle_without_polling() {
    #[derive(Default)]
    struct Page {
        hint: Option<String>,
        last: Option<Action>,
        declarations: usize,
    }

    impl TreeView for Page {
        fn theme(&self) -> Theme {
            shadcn::theme(false)
        }

        #[rustfmt::skip]
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.declarations += 1;
            column().show(ui, |ui| {
                let first = entry(Props {
                    id: 1,
                    label: "First",
                    hint: self.hint.as_deref(),
                }).show(ui);
                let second = entry(Props {
                    id: 2,
                    label: "Second",
                    hint: None,
                }).show(ui);
                if let Some(action) = first.or(second) {
                    self.last = Some(action);
                }
            });
        }
    }

    let mut ui = TreeTester::new(Page::default());
    let ids = |ui: &TreeTester<Page>| ["First", "Second"].map(|label| ui.expect(label).id);
    let before = ids(&ui);
    assert_ne!(before[0], before[1]);
    ui.update(|page| page.hint = Some("Recent".into()));
    assert_eq!(ids(&ui), before);
    ui.click_button("Second");
    assert_eq!(ui.view().last, Some(Action::Open(2)));
    ui.click_button("First");
    assert_eq!(ui.view().last, Some(Action::Open(1)));
    assert!(ui.settle_for(32, Duration::from_millis(8)));
    let settled = ui.view().declarations;
    ui.advance(Duration::from_secs(1));
    assert_eq!(ui.view().declarations, settled);
    assert!(!ui.frame_pending());
}

#[test]
fn toolbar_material_is_scoped_and_respects_accessibility() {
    use plico_ui::SurfaceRole::{self, Content, OverGlass, Toolbar};
    #[component]
    fn show(roles: &mut Vec<SurfaceRole>, ui: &mut Ui<'_>) {
        roles.clear();
        row().show(ui, |ui| {
            plico_ui::toolbar_surface(LiquidGlass::window()).show(ui, |ui| {
                shadcn::toolbar_button(ui, "Back").show(ui);
                shadcn::toolbar_button(ui, "Next").show(ui);
                roles.push(SurfaceRole::current(ui));
                Content.show(ui, |ui| roles.push(SurfaceRole::current(ui)));
                roles.push(SurfaceRole::current(ui));
            });
        });
        roles.push(SurfaceRole::current(ui));
    }
    let mut tree = TreeTester::new(TestState::new(Default::default(), show));
    assert_ne!(
        tree.node(SemanticRole::Button, "Back").bounds,
        tree.node(SemanticRole::Button, "Next").bounds
    );
    assert_eq!(tree.view().model, [OverGlass, Content, OverGlass, Content]);
    let glass_faces = |tree: &TreeTester<TestState<Vec<SurfaceRole>>>| {
        tree.scene.count_commands(|command| {
            matches!(command, PaintCommand::Shader { effect, .. } if effect.reads_backdrop())
        })
    };
    assert_eq!(glass_faces(&tree), 2);
    for reduce_transparency in [true, false] {
        tree.source
            .tree
            .set_display_preferences(DisplayPreferences {
                reduce_transparency,
                high_contrast: !reduce_transparency,
                ..Default::default()
            });
        tree.frame();
        assert_eq!(tree.view().model, [Toolbar, Content, Toolbar, Content]);
        assert_eq!(glass_faces(&tree), 0);
    }
    tree.source.tree.set_display_preferences(Default::default());
    tree.frame();
    assert_eq!(glass_faces(&tree), 2);
}
