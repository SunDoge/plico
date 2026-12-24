use std::time::Duration;

use plico_renderer::{
    FrameSource, PaintCommand, SemanticAction, SemanticRole, UiEvent, WindowMetrics,
};
use plico_tree::{TreeTester, prelude::*};

#[derive(Default)]
struct Menus {
    open: bool,
    declarations: usize,
}

impl TreeView for Menus {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        column().align(Align::Start).padding(20.).show(ui, |ui| {
            menu("Actions", &mut self.open).show(
                ui,
                &[
                    MenuItem::new("Duplicate", "Duplicate"),
                    MenuItem::new("Archive", "Archive"),
                ],
            );
            button("Outside").show(ui);
        });
    }
}

fn alpha(ui: &TreeTester<Menus>) -> Option<f32> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| match command {
            PaintCommand::PushLayer { alpha, .. } if *alpha < 1. => Some(*alpha),
            _ => None,
        })
}

#[test]
fn projected_fade_matches_display_time_without_advancing_input_or_deadlines() {
    let lead = Duration::from_millis(4);
    let mut reference = TreeTester::new(Menus::default());
    reference.click("Actions");
    reference.advance(lead);
    let expected = alpha(&reference).expect("menu has started fading in");

    let mut ui = TreeTester::new(Menus::default());
    ui.source.set_presentation_lead(lead);
    let now = ui.source.tree.time().now;
    ui.click("Actions");
    assert_eq!(alpha(&ui), Some(expected));
    assert_eq!(ui.source.tree.time().now, now);

    // Change monitors and reverse before the predicted scanout.
    ui.source.set_presentation_lead(Duration::ZERO);
    ui.press_key("Escape");
    assert_eq!(alpha(&ui), Some(expected));
    ui.advance(Duration::from_millis(40));
    assert!(alpha(&ui).is_some_and(|a| a < expected));
    ui.advance(Duration::from_millis(100));
    assert!(alpha(&ui).is_none());
    assert!(ui.source.animation_deadline().is_none());
    assert!(!ui.frame_pending());
}

#[test]
fn reopening_reuses_the_panel_and_samples_opacity_without_layout() {
    let mut ui = TreeTester::new(Menus::default());
    ui.click("Actions");
    let panel = ui.node_id(SemanticRole::Menu, "Actions");
    let item = ui.node_id(SemanticRole::MenuItem, "Duplicate");
    let declarations = ui.view().declarations;
    // The first nontransparent frame records the panel's child scenes.
    ui.advance(Duration::from_millis(10));
    ui.advance(Duration::from_millis(40));
    let entry = alpha(&ui).expect("entrance fade");
    assert!(entry > 0. && entry < 1.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.source.tree.last_paint_runs(), 1);
    assert_eq!(ui.view().declarations, declarations);
    assert!(ui.frame_pending());

    ui.press_key("Escape");
    assert_eq!(alpha(&ui), Some(entry));
    ui.semantics().expect_absent(SemanticRole::Menu, "Actions");
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target: item })
    );
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Focus { target: item })
    );
    ui.advance(Duration::from_millis(35));
    let exit = alpha(&ui).expect("exit fade");
    assert!(exit > 0. && exit < entry);

    ui.click("Actions");
    assert_eq!(alpha(&ui), Some(exit));
    assert_eq!(ui.node_id(SemanticRole::Menu, "Actions"), panel);
    assert_eq!(ui.node_id(SemanticRole::MenuItem, "Duplicate"), item);

    ui.advance(Duration::from_millis(140));
    assert!(alpha(&ui).is_none());
    assert!(ui.source.animation_deadline().is_none());
    assert!(!ui.frame_pending());
    ui.press_key("Escape");
    ui.advance(Duration::from_millis(140));
    assert!(ui.source.animation_deadline().is_none());
    ui.click("Actions");
    assert_ne!(ui.node_id(SemanticRole::MenuItem, "Duplicate"), item);
}

#[test]
fn reduced_motion_closes_a_fading_menu_immediately() {
    let mut ui = TreeTester::new(Menus::default());
    ui.click("Actions");
    ui.advance(Duration::from_millis(50));
    ui.press_key("Escape");
    assert!(alpha(&ui).is_some());
    ui.send_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..WindowMetrics::default()
    }));
    assert!(alpha(&ui).is_none());
    assert!(ui.source.animation_deadline().is_none());
    ui.click("Actions");
    assert!(alpha(&ui).is_none());
    ui.semantics().expect_node(SemanticRole::Menu, "Actions");
}

#[derive(Default)]
struct GlassMenu {
    open: bool,
    declarations: usize,
}

impl TreeView for GlassMenu {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.declarations += 1;
        column().align(Align::Start).padding(20.).show(ui, |ui| {
            liquid::dropdown_menu(
                ui,
                "Glass",
                &mut self.open,
                &[
                    MenuItem::new("copy", "Copy"),
                    MenuItem::new("share", "Share"),
                ],
            );
        });
    }
}

fn glass_halves(ui: &TreeTester<GlassMenu>) -> Vec<(plico_renderer::ShaderEffectId, [f32; 12])> {
    ui.scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Shader { effect, .. } => Some((
                effect.id(),
                effect.values().get(28..40)?.try_into().unwrap(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn stretched_glass_retargets_at_current_pose_and_animates_only_paint() {
    let mut ui = TreeTester::new(GlassMenu::default());
    ui.click("Glass");
    let declarations = ui.view().declarations;
    let entry_id = ui.find("Copy").unwrap().id;
    ui.advance(Duration::from_millis(45));
    let first = glass_halves(&ui);
    assert_eq!(first.len(), 2);
    assert_eq!([first[0].1[11], first[1].1[11]], [-1., 1.]);
    assert!(first[0].1[10] > 0.);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);
    assert_eq!(ui.view().declarations, declarations);
    ui.press_key("Escape");
    assert_eq!(glass_halves(&ui), first);
    assert!(ui.find("Copy").is_none());
    ui.advance(Duration::from_millis(8));
    let leaving = glass_halves(&ui);
    assert_eq!(leaving.len(), 2);
    assert_ne!(leaving[1].1, first[1].1);

    ui.click("Glass");
    assert_eq!(glass_halves(&ui), leaving);
    assert_eq!(ui.find("Copy").unwrap().id, entry_id);
    ui.advance(Duration::from_secs(1));
    assert!(glass_halves(&ui).is_empty());
    assert!(!ui.frame_pending());
}

fn text_runs(ui: &TreeTester<impl TreeView>) -> usize {
    ui.scene
        .flattened()
        .commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                PaintCommand::Paragraph { .. } | PaintCommand::GlyphRun { .. }
            )
        })
        .count()
}

#[test]
fn switching_an_open_morph_to_a_plain_popover_restores_its_trigger() {
    #[derive(Default)]
    struct Popover {
        open: bool,
        glass: bool,
    }

    impl TreeView for Popover {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let popup = anchored_popover("Details", &mut self.open);
            let popup = if self.glass {
                popup.glass_centered()
            } else {
                popup
            };
            popup.show(ui, |ui| {
                text("Body").show(ui);
            });
        }
    }

    let mut ui = TreeTester::new(Popover::default());
    let trigger = ui.node_id(SemanticRole::Button, "Details");
    let initial = text_runs(&ui);
    assert!(initial > 0);
    ui.source.update(|p| p.glass = true);
    ui.frame();
    ui.click("Details");
    ui.advance(Duration::from_secs(1));
    assert!(ui.view().open);
    ui.source.update(|p| p.glass = false);
    ui.frame();
    assert_eq!(ui.node_id(SemanticRole::Button, "Details"), trigger);
    assert!(ui.find("Body").is_some());
    assert!(text_runs(&ui) > initial);
    ui.press_key("Escape");
    ui.advance(Duration::from_secs(1));
    assert_eq!(text_runs(&ui), initial);
}

#[test]
fn removing_a_centered_popover_during_exit_restores_the_existing_anchor() {
    struct Anchored {
        mounted: bool,
        open: bool,
    }

    impl TreeView for Anchored {
        fn show(&mut self, ui: &mut Ui<'_>) {
            let (anchor, _) = button("Anchor").show_id(ui);
            if self.mounted {
                popover_at("Details", anchor, &mut self.open)
                    .glass_centered()
                    .show(ui, |ui| text("Contents").show(ui));
            }
        }
    }

    let mut ui = TreeTester::new(Anchored {
        mounted: false,
        open: true,
    });
    let anchor = ui.node_id(SemanticRole::Button, "Anchor");
    let initial = text_runs(&ui);
    assert!(initial > 0);
    ui.source.update(|v| v.mounted = true);
    ui.frame();
    ui.advance(Duration::from_millis(50));
    assert!(ui.find("Contents").is_some());
    ui.source.update(|v| v.open = false);
    ui.frame();
    assert!(ui.frame_pending());
    ui.source.update(|v| v.mounted = false);
    ui.frame();
    assert_eq!(ui.node_id(SemanticRole::Button, "Anchor"), anchor);
    assert_eq!(text_runs(&ui), initial);
}

#[test]
fn switching_to_reduced_motion_keeps_open_menu_and_draws_only_settled_glass() {
    let mut ui = TreeTester::new(GlassMenu::default());
    ui.click("Glass");
    ui.advance(Duration::from_millis(50));
    assert_eq!(glass_halves(&ui).len(), 2);
    ui.send_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..WindowMetrics::default()
    }));
    assert_eq!(glass_halves(&ui).len(), 0);
    assert!(ui.find("Copy").is_some());
    assert!(!ui.frame_pending());
}

#[test]
fn stretched_glass_staggers_rows_without_redeclaring_the_menu() {
    let mut ui = TreeTester::new(GlassMenu::default());
    ui.click("Glass");
    let declarations = ui.view().declarations;
    let alpha = |ui: &TreeTester<GlassMenu>| {
        ui.scene
            .flattened()
            .commands
            .iter()
            .filter_map(|command| match command {
                PaintCommand::PushLayer {
                    alpha,
                    filter: None,
                    ..
                } => Some(*alpha),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    ui.advance(Duration::from_millis(350));
    let first = alpha(&ui);
    assert_eq!(first.len(), 1);
    ui.advance(Duration::from_millis(45));
    let both = alpha(&ui);
    assert_eq!(both.len(), 2);
    assert!(both[0] > both[1] && both[0] > first[0]);
    assert_eq!(ui.view().declarations, declarations);
    assert_eq!(ui.source.tree.last_layout_runs(), 0);

    ui.advance(Duration::from_millis(500));
    assert!(alpha(&ui).is_empty());
    ui.press_key("Escape");
    ui.advance(Duration::from_millis(200));
    assert_eq!(alpha(&ui).len(), 1);
    ui.advance(Duration::from_millis(160));
    assert!(alpha(&ui).is_empty());
    assert!(glass_halves(&ui).is_empty());
}

#[test]
fn glass_select_keeps_layout_still_while_the_shader_canvas_changes() {
    #[derive(Default)]
    struct GlassSelect {
        value: usize,
        builds: usize,
    }
    impl TreeView for GlassSelect {
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.builds += 1;
            column().align(Align::Start).padding(24.).show(ui, |ui| {
                text("Backdrop").show(ui);
                select(
                    "Delivery",
                    &mut self.value,
                    &[
                        SelectOption::new("regular", 0, "Regular"),
                        SelectOption::new("express", 1, "Express"),
                        SelectOption::new("overnight", 2, "Overnight"),
                    ],
                )
                .glass()
                .show(ui);
            });
        }
    }

    let mut ui = TreeTester::new(GlassSelect::default());
    ui.click("Delivery");
    let bounds = ui.node_bounds(SemanticRole::ListBox, "Delivery");
    let builds = ui.view().builds;
    let mut prior_canvas = None;
    let mut varied = false;
    for dt in [64, 110, 16, 16, 16, 16, 16] {
        ui.advance(Duration::from_millis(dt));
        let canvas = ui
            .scene
            .flattened()
            .commands
            .iter()
            .find_map(|command| {
                if let PaintCommand::Shader { effect, .. } = command
                    && effect.values().get(39) == Some(&1.)
                {
                    Some(effect.logical_size())
                } else {
                    None
                }
            })
            .unwrap();
        if let Some(prior) = prior_canvas.replace(canvas) {
            varied |= prior != canvas;
        }
        assert_eq!(ui.source.tree.last_layout_runs(), 0);
        assert_eq!(ui.view().builds, builds);
        assert_eq!(ui.node_bounds(SemanticRole::ListBox, "Delivery"), bounds);
    }
    assert!(varied);
}
