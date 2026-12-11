use plico_renderer::{FrameSource, SemanticAction, SemanticRole};
use plico_tree::{Size, TreeTester, prelude::*};

#[derive(Default)]
struct Channels {
    selected: usize,
}

impl TreeView for Channels {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let labels = [
            "Stable channel",
            "Unavailable",
            "Public beta",
            "Developer beta",
            "Nightly build",
            "Release candidate with extended compatibility",
        ];
        let options = std::array::from_fn::<_, 6, _>(|index| {
            SelectOption::new(index, index, labels[index]).disabled(index == 1)
        });
        column().size_full().padding(8.).show(ui, |ui| {
            select("Channel", &mut self.selected, &options)
                .width(208.)
                .show(ui);
        });
    }
}

#[test]
fn selecting_offscreen_options_reveals_them_without_taking_focus() {
    let mut ui = TreeTester::with_viewport(Channels::default(), Size::new(180., 156.));
    ui.press_key("Tab");
    ui.press_key("Enter");

    let snapshot = ui.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Channel", None)
        .unwrap();
    let trigger_id = trigger.id;
    let disabled = snapshot
        .node_by_role(SemanticRole::Option, "Unavailable", None)
        .unwrap()
        .id;
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Focus { target: disabled })
    );

    ui.press_key("ArrowDown");
    let snapshot = ui.semantics();
    assert_eq!(
        snapshot
            .node_by_role(SemanticRole::ComboBox, "Channel", None)
            .unwrap()
            .active_descendant,
        snapshot
            .node_by_role(SemanticRole::Option, "Public beta", None)
            .map(|node| node.id),
    );
    assert_eq!(ui.view().selected, 0);

    let label = "Release candidate with extended compatibility";
    let last = snapshot
        .node_by_role(SemanticRole::Option, label, None)
        .unwrap()
        .id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target: last })
    );
    ui.frame();
    let snapshot = ui.semantics();
    let trigger = snapshot
        .node_by_role(SemanticRole::ComboBox, "Channel", None)
        .unwrap();
    let panel = snapshot
        .node_by_role(SemanticRole::ListBox, "Channel", None)
        .unwrap();
    let option = snapshot
        .node_by_role(SemanticRole::Option, label, None)
        .unwrap();
    assert_eq!(snapshot.focus, Some(trigger_id));
    assert_eq!(trigger.active_descendant, Some(last));
    assert!(option.bounds[2] - option.bounds[0] <= panel.bounds[2] - panel.bounds[0]);
    assert!(option.bounds[3] <= panel.bounds[3]);
    assert!(trigger.bounds[2] <= 180.);
    assert_eq!(ui.view().selected, 0);

    ui.press_key("Enter");
    let snapshot = ui.semantics();
    assert_eq!(ui.view().selected, 5);
    assert_eq!(snapshot.focus, Some(trigger_id));
    assert!(
        snapshot
            .node_by_role(SemanticRole::ListBox, "Channel", None)
            .is_none()
    );
}

#[derive(Default)]
struct ReleaseChannel {
    value: u8,
    changes: usize,
    reverse: bool,
    empty: bool,
}

impl TreeView for ReleaseChannel {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let mut options = [
            SelectOption::new(10u64, 0, "Stable"),
            SelectOption::new(20u64, 1, "Beta").disabled(true),
            SelectOption::new(30u64, 2, "Nightly"),
        ];
        if self.reverse {
            options.reverse();
        }
        let options = if self.empty { &[][..] } else { &options };
        column().padding(12.).show(ui, |ui| {
            self.changes +=
                usize::from(select("Release channel", &mut self.value, options).show(ui));
            button("After").show(ui);
        });
    }
}

fn node<V: TreeView>(
    ui: &TreeTester<V>,
    role: SemanticRole,
    label: &str,
) -> plico_renderer::SemanticNode {
    ui.semantics()
        .node_by_role(role, label, None)
        .unwrap()
        .clone()
}

fn focus_channel(ui: &mut TreeTester<ReleaseChannel>) -> u64 {
    let target = node(ui, SemanticRole::ComboBox, "Release channel").id;
    assert!(
        ui.source
            .handle_semantic_action(SemanticAction::Focus { target })
    );
    ui.frame();
    target
}

fn assert_active_channel(ui: &TreeTester<ReleaseChannel>, label: &str) {
    let trigger = node(ui, SemanticRole::ComboBox, "Release channel");
    let option = node(ui, SemanticRole::Option, label);
    assert_eq!(ui.semantics().focus, Some(trigger.id));
    assert_eq!(trigger.active_descendant, Some(option.id));
    assert_eq!(option.states.selected, Some(true));
}

fn assert_channel_closed(ui: &TreeTester<ReleaseChannel>) {
    assert!(
        ui.semantics()
            .node_by_role(SemanticRole::ListBox, "Release channel", None)
            .is_none()
    );
}

#[test]
fn select_keyboard_skips_disabled_cancels_then_commits_once() {
    let mut ui = TreeTester::with_viewport(ReleaseChannel::default(), Size::new(600., 400.));
    let trigger = focus_channel(&mut ui);
    assert_eq!(
        node(&ui, SemanticRole::ComboBox, "Release channel")
            .value
            .as_deref(),
        Some("Stable")
    );
    for (key, label) in [
        ("ArrowDown", "Stable"),
        ("ArrowUp", "Stable"),
        ("ArrowDown", "Nightly"),
        ("ArrowDown", "Nightly"),
    ] {
        ui.press_key(key);
        assert_active_channel(&ui, label);
    }
    let nightly = node(&ui, SemanticRole::Option, "Nightly");
    assert_eq!(nightly.states.set_position, Some(3));
    assert_eq!(nightly.states.set_size, Some(3));
    ui.press_key("Escape");
    assert_channel_closed(&ui);
    assert_eq!(ui.semantics().focus, Some(trigger));
    assert_eq!((ui.view().value, ui.view().changes), (0, 0));

    for key in ["Enter", "End", "Space"] {
        ui.press_key(key);
    }
    assert_channel_closed(&ui);
    assert_eq!((ui.view().value, ui.view().changes), (2, 1));
    ui.frame();
    assert_eq!(ui.view().changes, 1);
}

#[test]
fn option_keys_preserve_focus_across_reorder_and_first_letter_search() {
    let mut ui = TreeTester::with_viewport(ReleaseChannel::default(), Size::new(600., 400.));
    focus_channel(&mut ui);
    ui.press_key("Enter");
    ui.press_key("n");
    assert_active_channel(&ui, "Nightly");
    let nightly = node(&ui, SemanticRole::Option, "Nightly").id;

    ui.source.update(|view| view.reverse = true);
    ui.frame();
    assert_eq!(node(&ui, SemanticRole::Option, "Nightly").id, nightly);
    assert_active_channel(&ui, "Nightly");
    ui.press_key("Enter");
    assert_eq!((ui.view().value, ui.view().changes), (2, 1));
}

#[test]
fn empty_options_disable_trigger_and_unknown_value_is_preserved() {
    let view = ReleaseChannel {
        value: 99,
        empty: true,
        ..Default::default()
    };
    let mut ui = TreeTester::with_viewport(view, Size::new(600., 400.));
    let target = node(&ui, SemanticRole::ComboBox, "Release channel").id;
    assert!(
        !ui.source
            .handle_semantic_action(SemanticAction::Click { target })
    );
    assert_eq!(ui.view().value, 99);

    ui.source.update(|view| view.empty = false);
    ui.frame();
    focus_channel(&mut ui);
    ui.press_key("Enter");
    assert_active_channel(&ui, "Stable");
    assert_eq!((ui.view().value, ui.view().changes), (99, 0));
}

#[test]
fn tab_closes_select_and_moves_past_the_trigger() {
    let mut ui = TreeTester::with_viewport(ReleaseChannel::default(), Size::new(600., 400.));
    focus_channel(&mut ui);
    ui.press_key("Enter");
    assert_active_channel(&ui, "Stable");
    ui.press_key("Tab");
    assert_channel_closed(&ui);
    assert_eq!(
        ui.semantics().focus,
        Some(node(&ui, SemanticRole::Button, "After").id)
    );
    assert_eq!(ui.view().changes, 0);
}

#[test]
fn pointer_highlight_can_be_activated_by_keyboard_without_changing_value_on_hover() {
    use plico_renderer::{Modifiers, Point, PointerEvent, PointerPhase, UiEvent};
    use std::time::Duration;

    let mut ui = TreeTester::with_viewport(ReleaseChannel::default(), Size::new(600., 400.));
    focus_channel(&mut ui);
    ui.press_key("Enter");
    ui.advance(Duration::from_millis(350));
    let [left, top, right, bottom] = node(&ui, SemanticRole::Option, "Nightly").bounds;
    let hover = UiEvent::Pointer(PointerEvent {
        phase: PointerPhase::Move,
        position: Point {
            x: f64::from((left + right) / 2.),
            y: f64::from((top + bottom) / 2.),
        },
        button: None,
        buttons: 0,
        modifiers: Modifiers::empty(),
        properties: Default::default(),
    });

    ui.source.dispatch(&mut ui.text, hover.clone());
    ui.frame();
    assert_active_channel(&ui, "Nightly");
    assert_eq!(ui.view().value, 0);
    ui.press_key("Home");
    ui.source.dispatch(&mut ui.text, hover);
    ui.frame();
    assert_active_channel(&ui, "Stable");
    ui.press_key("End");
    ui.press_key("Enter");
    assert_eq!((ui.view().value, ui.view().changes), (2, 1));
}

#[derive(Default)]
struct LongList {
    value: usize,
}

impl TreeView for LongList {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let labels: Vec<_> = (0..120).map(|index| format!("Option {index}")).collect();
        let options: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| SelectOption::new(index, index, label))
            .collect();
        column().padding(12.).show(ui, |ui| {
            select("Long list", &mut self.value, &options).show(ui);
        });
    }
}

#[test]
fn selected_option_and_keyboard_navigation_scroll_into_the_constrained_panel() {
    let mut ui = TreeTester::with_viewport(LongList { value: 110 }, Size::new(400., 900.));
    ui.press_key("Tab");
    ui.press_key("Enter");
    let panel = node(&ui, SemanticRole::ListBox, "Long list");
    assert!(panel.bounds[3] - panel.bounds[1] > 280.);
    assert!(panel.bounds[3] <= 892.);

    ui.resize(400, 260);
    let panel = node(&ui, SemanticRole::ListBox, "Long list");
    assert!(panel.bounds[3] <= 252.);
    for (key, label) in [(None, "Option 110"), (Some("Home"), "Option 0")] {
        if let Some(key) = key {
            ui.press_key(key);
        }
        let option = node(&ui, SemanticRole::Option, label);
        let trigger = node(&ui, SemanticRole::ComboBox, "Long list");
        assert_eq!(ui.semantics().focus, Some(trigger.id));
        assert_eq!(trigger.active_descendant, Some(option.id));
        assert!(
            option.bounds[1] >= panel.bounds[1] && option.bounds[3] <= panel.bounds[3],
            "{label}: option {:?}, panel {:?}",
            option.bounds,
            panel.bounds
        );
    }
    ui.press_key("Enter");
    assert_eq!(ui.view().value, 0);
}

#[test]
fn keyboard_highlight_paints_the_accent_and_its_contrasting_text() {
    use kurbo::{Point, Rect, Shape};
    use peniko::Brush;
    use plico_renderer::PaintCommand;
    use plico_tree::style::resolve_color;
    use std::time::Duration;

    let mut ui = TreeTester::with_viewport(ReleaseChannel::default(), Size::new(600., 400.));
    focus_channel(&mut ui);
    ui.press_key("Enter");
    ui.press_key("End");
    ui.advance(Duration::from_millis(350));
    let night = node(&ui, SemanticRole::Option, "Nightly");
    let [left, top, right, bottom] = night.bounds.map(f64::from);
    let row = Rect::new(left, top, right, bottom);
    let theme = ui.source.tree.theme();
    let accent = resolve_color(theme, Color::Accent);
    let ink = resolve_color(theme, Color::OnAccent);
    assert!(theme.contrast_ratio(Color::Accent, Color::OnAccent) >= 4.5);
    let scene = ui.scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        matches!(command, PaintCommand::Fill { brush: Brush::Solid(color), shape, transform, .. }
            if *color == accent && transform.transform_rect_bbox(shape.bounding_box()).contains(row.center()))
    }));
    assert!(scene.commands.iter().any(|command| match command {
        PaintCommand::Paragraph { request, .. } => {
            request.text.as_ref() == "Nightly" && request.color == ink.to_rgba8().to_u8_array()
        }
        PaintCommand::GlyphRun {
            brush: Brush::Solid(color),
            transform,
            glyphs,
            ..
        } => {
            *color == ink
                && glyphs.first().is_some_and(|glyph| {
                    row.contains(*transform * Point::new(f64::from(glyph.x), f64::from(glyph.y)))
                })
        }
        _ => false,
    }));
}

const LONG_OPTION: &str = "An option that extends well beyond the trigger's minimum width";

#[derive(Default)]
struct SelectSizing {
    value: u8,
    width: Option<f32>,
}

impl TreeView for SelectSizing {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let options = [
            SelectOption::new("short", 0, "Short"),
            SelectOption::new("long", 1, LONG_OPTION),
        ];
        column()
            .width_full()
            .align(Align::End)
            .padding(16.)
            .show(ui, |ui| {
                let control = select("Size", &mut self.value, &options);
                let control = match self.width {
                    Some(width) => control.width(width),
                    None => control,
                };
                control.show(ui);
            });
    }
}

#[test]
fn intrinsic_select_sizes_trigger_to_value_and_fits_popup_to_options() {
    let mut ui = TreeTester::with_viewport(SelectSizing::default(), Size::new(580., 400.));
    let width = |bounds: [f32; 4]| bounds[2] - bounds[0];
    let trigger = node(&ui, SemanticRole::ComboBox, "Size");
    let minimum = f32::from(ui.source.tree.theme().metrics.spacing) * 35.;
    assert_eq!(width(trigger.bounds), minimum);
    ui.click("Size");
    let panel = node(&ui, SemanticRole::ListBox, "Size");
    let option = node(&ui, SemanticRole::Option, LONG_OPTION);
    assert!(width(panel.bounds) > minimum, "{:?}", panel.bounds);
    assert_eq!(panel.bounds[1] - trigger.bounds[3], 4.);
    assert_eq!(option.bounds[0] - panel.bounds[0], 4.);
    assert_eq!(panel.bounds[2] - option.bounds[2], 4.);
    assert!(panel.bounds[2] <= 572.);

    ui.resize(234, 400);
    let panel = node(&ui, SemanticRole::ListBox, "Size");
    assert!(panel.bounds[0] >= 8. && panel.bounds[2] <= 226.);
    ui.click(LONG_OPTION);
    let trigger = node(&ui, SemanticRole::ComboBox, "Size");
    assert_eq!(trigger.value.as_deref(), Some(LONG_OPTION));
    assert!(trigger.bounds[0] >= 16. && trigger.bounds[2] <= 218.);
    ui.resize(580, 400);
    let trigger = node(&ui, SemanticRole::ComboBox, "Size");
    assert_eq!(trigger.value.as_deref(), Some(LONG_OPTION));
    assert!(width(trigger.bounds) > minimum);

    ui.source.update(|view| view.width = Some(180.));
    ui.frame();
    ui.click("Size");
    assert_eq!(
        width(node(&ui, SemanticRole::ComboBox, "Size").bounds),
        180.
    );
    assert_eq!(width(node(&ui, SemanticRole::ListBox, "Size").bounds), 180.);
}
