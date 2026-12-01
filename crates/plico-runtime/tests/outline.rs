use plico::{Key, prelude::*};
use plico_renderer::{Point, PointerButton, PointerEvent, PointerPhase, SemanticRole, UiEvent};
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};
use std::{cell::Cell, collections::HashSet};

struct Project {
    tree: OutlineState<u64>,
    roots: Vec<u64>,
    files: Vec<u64>,
    generation: u64,
    lookups: usize,
    built: usize,
    opened: Vec<u64>,
    custom_prefix: bool,
    direction: Direction,
}

fn label(id: &u64) -> String {
    match id {
        1 => "Project".into(),
        2 => "Source".into(),
        3 => "Main".into(),
        4 => "Assets".into(),
        9 => "Readme".into(),
        _ => format!("File {id}"),
    }
}

impl HostView for Project {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        let lookups = Cell::new(0);
        self.built = 0;
        column(cx).direction(self.direction).children(|cx| {
            let tree = outline(cx)
                .height(150.)
                .aria_label("Project files")
                .generation(self.generation);
            let tree = if self.custom_prefix {
                tree.prefix(|cx, details| {
                    row(cx).children(|cx| {
                        details.arrow(cx, 22., 28., |cx| {
                            if details.branch {
                                text(cx, if details.open { "-" } else { "+" });
                            }
                        });
                    });
                })
            } else {
                tree
            };
            let response = tree.rows(
                &mut self.tree,
                &self.roots,
                |id| {
                    lookups.set(lookups.get() + 1);
                    match id {
                        1 => Some(&self.files),
                        2 => Some(&[3]),
                        _ => None,
                    }
                },
                |id| Key::Number(*id),
                label,
                |cx, id| {
                    self.built += 1;
                    text(cx, label(id)).ellipsis(true);
                },
            );
            self.opened.extend(response.submitted);
            button(cx).text("Next");
        });
        self.lookups += lookups.get();
    }
}

fn project(files: Vec<u64>) -> Tester<Project> {
    Tester::new(
        Project {
            tree: OutlineState::default(),
            roots: vec![1, 9],
            files,
            generation: 1,
            lookups: 0,
            built: 0,
            opened: vec![],
            custom_prefix: false,
            direction: Direction::Ltr,
        },
        360,
        220,
    )
    .unwrap()
}

#[test]
fn an_alt_click_on_a_custom_disclosure_recursively_expands_without_moving_selection() {
    let mut ui = project(vec![2, 4]);
    ui.update_view(|view| view.custom_prefix = true).unwrap();
    ui.click("Readme").unwrap();
    let before = ui.snapshot().focus;
    let root = ui.get_by_role(SemanticRole::TreeItem, "Project").unwrap();
    for phase in [PointerPhase::Down, PointerPhase::Up] {
        ui.dispatch_event(UiEvent::Pointer(PointerEvent {
            phase,
            position: Point {
                x: f64::from(root.bounds[0]) + 10.,
                y: f64::from(root.bounds[1]) + 10.,
            },
            button: Some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Modifiers::ALT,
            properties: Default::default(),
        }))
        .unwrap();
    }
    assert!(ui.view().tree.is_expanded(&1));
    assert!(ui.view().tree.is_expanded(&2));
    assert_eq!(ui.view().tree.selected, Some(9));
    assert_eq!(ui.snapshot().focus, before);
    assert!(ui.has_text("Main"));
}

#[test]
fn outline_keeps_one_focus_and_retains_selection_by_key_as_rows_move() {
    let mut ui = project(vec![2, 4]);
    ui.key("Tab").unwrap();
    let owner = ui.get_by_role(SemanticRole::Tree, "Project files").unwrap();
    assert_eq!(ui.snapshot().focus, Some(owner.id));
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowRight").unwrap();
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().tree.selected, Some(2));
    ui.key("ArrowRight").unwrap();
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().tree.selected, Some(3));
    ui.key("Enter").unwrap();
    assert_eq!(ui.view().opened, [3]);
    let main = ui.get_by_role(SemanticRole::TreeItem, "Main").unwrap();
    assert_eq!(main.states.tree_level, Some(3));
    assert_eq!(main.states.set_position, Some(3));
    assert_eq!(
        ui.get_by_role(SemanticRole::Tree, "Project files")
            .unwrap()
            .active_descendant,
        Some(main.id)
    );
    ui.execute(Command::SetExpanded {
        label: "Project".into(),
        expanded: false,
    })
    .unwrap();
    assert_eq!(ui.view().tree.selected, Some(1));
    assert!(!ui.has_text("Main"));
    ui.key("End").unwrap();
    ui.execute(Command::SetExpanded {
        label: "Project".into(),
        expanded: true,
    })
    .unwrap();
    assert_eq!(ui.view().tree.selected, Some(9));
    ui.key("Tab").unwrap();
    let next = ui.get_by_role(SemanticRole::Button, "Next").unwrap();
    assert_eq!(ui.snapshot().focus, Some(next.id));
}

#[test]
fn outline_virtualizes_large_branches_and_reuses_rows_until_generation_changes() {
    let mut ui = project((100..20_100).collect());
    ui.execute(Command::SetExpanded {
        label: "Project".into(),
        expanded: true,
    })
    .unwrap();
    assert_eq!(ui.view().tree.row_count(), 20_002);
    assert!(ui.view().built < 12);
    let calls = ui.view().lookups;
    ui.frame().unwrap();
    assert_eq!(ui.view().lookups, calls);
    ui.key("Tab").unwrap();
    ui.key("End").unwrap();
    ui.settle().unwrap();
    assert_eq!(ui.view().tree.selected, Some(9));
    assert!(ui.view().built < 12);
    ui.update_view(|view| {
        view.files.push(20_100);
        view.generation += 1;
    })
    .unwrap();
    assert_eq!(ui.view().tree.row_count(), 20_003);
    assert_eq!(ui.view().tree.selected, Some(9));
    assert!(ui.view().lookups > calls);
}

#[test]
fn recursive_keyboard_disclosure_and_range_selection_use_visible_rows() {
    let mut ui = project(vec![2, 4]);
    ui.update_view(|view| view.tree.selection = Some(HashSet::new()))
        .unwrap();
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    let all = if cfg!(target_os = "macos") {
        Modifiers::ALT
    } else {
        Modifiers::SHIFT
    };
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "ArrowRight",
        all,
    )))
    .unwrap();
    assert!(ui.view().tree.is_expanded(&2));
    ui.dispatch_event(UiEvent::Key(KeyEvent::logical(
        KeyPhase::Down,
        "ArrowDown",
        Modifiers::SHIFT,
    )))
    .unwrap();
    assert_eq!(ui.view().tree.selection, Some(HashSet::from([1, 2])));
    ui.key("m").unwrap();
    assert_eq!(ui.view().tree.selected, Some(3));
    assert_eq!(ui.view().tree.selection, Some(HashSet::from([3])));
}

#[test]
fn changing_the_parent_direction_reverses_disclosure_keys_on_the_focused_tree() {
    let mut ui = project(vec![2, 4]);
    ui.key("Tab").unwrap();
    ui.key("ArrowDown").unwrap();
    ui.key("ArrowRight").unwrap();
    assert!(ui.view().tree.is_expanded(&1));
    let focus = ui.snapshot().focus;
    ui.update_view(|project| project.direction = Direction::Rtl)
        .unwrap();
    ui.key("ArrowRight").unwrap();
    assert!(!ui.view().tree.is_expanded(&1));
    ui.key("ArrowLeft").unwrap();
    assert!(ui.view().tree.is_expanded(&1));
    assert_eq!(ui.snapshot().focus, focus);
    assert_eq!(ui.view().tree.selected, Some(1));
}

#[test]
fn generation_zero_updates_rows_and_keyboard_navigation_without_a_revision_bump() {
    let mut ui = project(vec![2]);
    ui.update_view(|view| {
        view.generation = 0;
        view.tree.set_expanded(1, true);
    })
    .unwrap();
    ui.click("Source").unwrap();
    ui.update_view(|view| view.files = vec![4]).unwrap();
    assert!(!ui.has_text("Source"));
    assert!(ui.has_text("Assets"));
    assert_eq!(ui.view().tree.selected, Some(1));
    ui.key("ArrowRight").unwrap();
    assert_eq!(ui.view().tree.selected, Some(4));
}
