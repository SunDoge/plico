use super::*;
use plico_renderer::{SemanticRole, UiEvent, WindowMetrics};
use plico_tree::{NodeId, Tree, TreeTester};

struct Demo {
    height: f32,
    bar: HeaderBar<'static>,
    commands: Vec<WindowCommand>,
}

impl TreeView for Demo {
    #[component]
    fn show(&mut self, ui: &mut Ui) {
        column().size_full().show(ui, |ui| {
            if let Some(command) = self.bar.show(ui, |ui| {
                button("Content").size(FULL, self.height).show(ui);
            }) {
                self.commands.push(command);
            }
        });
    }
}

fn preview(layout: Layout, zoom: f32) -> TreeTester<Demo> {
    preview_height(layout, zoom, 42.)
}

fn preview_height(layout: Layout, zoom: f32, height: f32) -> TreeTester<Demo> {
    TreeTester::new(Demo {
        height,
        bar: HeaderBar {
            layout,
            ..header_bar().zoom(zoom)
        },
        commands: vec![],
    })
}

fn find_node(tree: &Tree, id: NodeId, raw: u64) -> Option<NodeId> {
    if id.raw() == raw {
        return Some(id);
    }
    tree.mounted_children(id)
        .find_map(|child| find_node(tree, child, raw))
}

#[test]
fn caption_buttons_use_screen_edges_and_dispatch_once() {
    for zoom in [0.75, 1., 1.5] {
        for height in [44. / zoom, 40_f32.max(36. / zoom) + 6., 64.] {
            let mut ui = preview_height(Layout::Windows, zoom, height);
            let content = ui.node(SemanticRole::Button, "Content").bounds;
            assert!((content[2] - (800. - 138. / zoom)).abs() < 1.);
            for (i, (label, command)) in [
                ("Close window", WindowCommand::Close),
                ("Maximize or restore window", WindowCommand::ToggleMaximized),
                ("Minimize window", WindowCommand::Minimize),
            ]
            .into_iter()
            .enumerate()
            {
                let [x, y, right, bottom] = ui.node(SemanticRole::Button, label).bounds;
                assert!(
                    (right - (800. - i as f32 * 46. / zoom)).abs() < 1.,
                    "{label} at {zoom}: {x}..{right}"
                );
                assert!((x - content[2]) >= -0.5);
                assert!((x - right + 46. / zoom).abs() < 1.);
                assert!(
                    y.abs() < 0.5 && (bottom - height).abs() < 1.,
                    "{label} at {zoom}, header {height}: {y}..{bottom}"
                );
                // A full-height hit target alone would still allow a top-aligned glyph.
                let tree = &ui.source.tree;
                let button = ui.node_id(SemanticRole::Button, label);
                let control = find_node(tree, tree.root(), button).unwrap();
                let face = tree.mounted_children(control).next().unwrap();
                let symbol = tree.mounted_children(face).next().unwrap();
                let face = tree.rect_of(face).unwrap();
                let symbol = tree.rect_of(symbol).unwrap();
                assert!((face.height() - f64::from(height)).abs() < 1.);
                assert!((symbol.center().y - face.center().y).abs() < 0.6);
                assert!((symbol.height() * f64::from(zoom) - 12.).abs() < 1.);
                ui.click_point((x + right) / 2., bottom - 2.);
                assert_eq!(ui.view().commands.len(), i + 1);
                assert_eq!(ui.view().commands[i], command);
            }
        }
    }
}

#[test]
fn desktop_layout_respects_button_order_and_fullscreen() {
    let buttons = Buttons::parse("close,close:menu,minimize,maximize").unwrap();
    let mut ui = preview(Layout::Linux(buttons), 1.);
    let bounds = |u: &TreeTester<Demo>, label: &str| u.node(SemanticRole::Button, label).bounds;
    assert!(bounds(&ui, "Close window")[2] <= bounds(&ui, "Content")[0]);
    assert!(bounds(&ui, "Minimize window")[0] >= bounds(&ui, "Content")[2]);
    assert!(bounds(&ui, "Maximize or restore window")[0] >= bounds(&ui, "Minimize window")[2]);
    ui.click_button("Close window");
    assert_eq!(ui.view().commands, [WindowCommand::Close]);
    ui.send_event(UiEvent::WindowMetrics(WindowMetrics {
        fullscreen: true,
        ..Default::default()
    }));
    assert_eq!(bounds(&ui, "Content")[2], 800.);
    assert!(
        !ui.semantics()
            .nodes
            .iter()
            .any(|n| n.label.as_deref() == Some("Close window"))
    );
    ui.send_event(UiEvent::WindowMetrics(WindowMetrics {
        maximized: true,
        ..Default::default()
    }));
    assert!(bounds(&ui, "Content")[2] < 800.);
}

#[test]
fn appkit_reserves_native_controls_without_drawing_duplicates() {
    let ui = preview(Layout::AppKit, 1.);
    assert_eq!(ui.node(SemanticRole::Button, "Content").bounds[0], 78.);
    assert_eq!(
        ui.semantics()
            .nodes
            .iter()
            .filter(|n| n.role == SemanticRole::Button)
            .count(),
        1
    );
    assert_eq!(header_bar().linux_layout(":").insets(), [0., 0.]);
}

#[test]
fn title_drag_preserves_focus_and_never_steals_tools() {
    use plico_renderer::{Modifiers, Point, PointerPhase};

    #[derive(Default)]
    struct Drag {
        commands: Vec<WindowCommand>,
        clicked: bool,
    }
    impl TreeView for Drag {
        #[component]
        fn show(&mut self, ui: &mut Ui) {
            row().size(FULL, 42.).show(ui, |ui| {
                self.clicked |= button("Tool").width(80.).show(ui).clicked();
                if let Some(request) = window_drag_region(ui, "Move", |_| {}) {
                    self.commands.push(request);
                }
            });
        }
    }
    let mut ui = TreeTester::new(Drag::default());
    ui.click_button("Tool");
    assert!(ui.view().clicked);
    assert!(ui.view().commands.is_empty());
    let focus = ui.semantics().focus;
    let point = Point::new(120., 20.);
    for phase in [PointerPhase::Down, PointerPhase::Up, PointerPhase::Down] {
        ui.send_event(UiEvent::mouse_drag(phase, point, Modifiers::empty()));
        ui.frame();
        assert_eq!(ui.semantics().focus, focus);
    }
    assert_eq!(
        ui.view().commands,
        [WindowCommand::StartDragging, WindowCommand::StartDragging]
    );
}

#[test]
fn appkit_reports_measured_height_once_per_change_in_window_points() {
    let mut ui = preview_height(Layout::AppKit, 1., 50.);
    assert!(ui.view().commands.is_empty());
    ui.send_event(UiEvent::WindowMetrics(WindowMetrics {
        titlebar_overlay: true,
        ..Default::default()
    }));
    assert_eq!(ui.view().commands, [WindowCommand::SetTitlebarHeight(50)]);
    ui.update(|_| {});
    ui.update(|demo| demo.bar = demo.bar.zoom(1.5));
    ui.update(|demo| demo.height = 44.);
    ui.update(|_| {});
    assert_eq!(
        ui.view().commands,
        [
            WindowCommand::SetTitlebarHeight(50),
            WindowCommand::SetTitlebarHeight(75),
            WindowCommand::SetTitlebarHeight(66),
        ]
    );
}
