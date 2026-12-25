use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};
use plico_ui::{SelectionState, nova};

#[derive(Default)]
struct Controls {
    dark: bool,
    enabled: bool,
    value: String,
}

impl TreeView for Controls {
    fn theme(&self) -> Theme {
        nova::theme(self.dark)
    }

    #[rustfmt::skip]
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        nova::card().show(ui, |ui| {
            nova::sidebar_item("Account", SelectionState::Inactive, 0).show(ui);
            nova::field(text_input("Name", &mut self.value)).show(ui);
            nova::switch("Enabled", &mut self.enabled).show(ui);
            row().gap(8.).show(ui, |ui| {
                nova::button("Save").primary().show(ui);
                nova::button("Reset").ghost().show(ui);
                nova::icon_button("More").show_children(ui, |_| {});
            });
        });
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
    ui.advance(std::time::Duration::from_millis(250));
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
        nova::button(props.label).show(ui).clicked().then_some(Action::Open(props.id))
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
            nova::theme(false)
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
    let ids = |ui: &TreeTester<Page>| ["First", "Second"].map(|label| ui.find(label).unwrap().id);
    let before = ids(&ui);
    assert_ne!(before[0], before[1]);
    ui.source.update(|page| page.hint = Some("Recent".into()));
    ui.frame();
    assert_eq!(ids(&ui), before);
    ui.click_button("Second");
    assert_eq!(ui.view().last, Some(Action::Open(2)));
    ui.click_button("First");
    assert_eq!(ui.view().last, Some(Action::Open(1)));
    assert!(ui.settle_for(32, std::time::Duration::from_millis(8)));
    let settled = ui.view().declarations;
    ui.advance(std::time::Duration::from_secs(1));
    assert_eq!(ui.view().declarations, settled);
    assert!(!ui.frame_pending());
}
