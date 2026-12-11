//! nav_menu composes Route-derived metadata with Router navigation.
use plico::Router;
use plico_renderer::{FrameSource, SemanticAction, SemanticRole, TextContext};
use plico_tree::prelude::{TreeSource, TreeView, Ui, nav_menu};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, plico::Route)]
enum Nav {
    #[default]
    #[route(id = "home", label = "Home")]
    Home,
    #[route(id = "settings", label = "Settings")]
    Settings,
}
struct Menu {
    router: Router<Nav>,
}
impl TreeView for Menu {
    fn show(&mut self, ui: &mut Ui<'_>) {
        nav_menu(ui, &mut self.router);
    }
}

#[test]
fn nav_menu_renders_every_route_and_navigates_on_click() {
    let mut s = TreeSource::new(Menu {
        router: Router::new(Nav::Home),
    });
    s.set_semantics_enabled(true);
    let mut tcx = TextContext::new();
    s.prepare_layout(&mut tcx, 300, 400).unwrap();

    let semantics = s.semantics();
    let home = semantics
        .node_by_role(SemanticRole::Button, "Home", None)
        .unwrap();
    let settings = semantics
        .node_by_role(SemanticRole::Button, "Settings", None)
        .unwrap();
    assert_eq!(home.states.selected, Some(true));
    assert_eq!(settings.states.selected, Some(false));

    assert!(s.handle_semantic_action(SemanticAction::Click {
        target: settings.id
    }));
    s.prepare_layout(&mut tcx, 300, 400).unwrap();
    assert!(s.view().router.show(Nav::Settings));
    let semantics = s.semantics();
    assert_eq!(
        semantics
            .node_by_role(SemanticRole::Button, "Settings", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
    assert_eq!(
        semantics
            .node_by_role(SemanticRole::Button, "Home", None)
            .unwrap()
            .states
            .selected,
        Some(false)
    );
    s.update(|view| {
        view.router.back();
    });
    s.prepare_layout(&mut tcx, 300, 400).unwrap();
    assert_eq!(s.view().router.current(), Nav::Home);
    assert_eq!(
        s.semantics()
            .node_by_role(SemanticRole::Button, "Home", None)
            .unwrap()
            .states
            .selected,
        Some(true)
    );
}
