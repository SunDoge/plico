use kurbo::Shape;
use peniko::Brush;

use plico_tree::style::resolve_color;
use plico_tree::testing::prelude::*;

#[derive(Default)]
struct Demo {
    roomy: bool,
    locked: bool,
    calls: usize,
}

impl TreeView for Demo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.calls += 1;
        column().align(Align::Start).show(ui, |ui| {
            column().width(200.).padding([6., if self.roomy { 30. } else { 10. }]).border(2., Color::Border)
                .animate_style(Animation::tween(Duration::from_millis(240), Easing::Linear))
                .child(button("Action").height(32.).disabled(self.locked)).show(ui);
            column().size(80., 24.).clip(true).radius(6.).group("Clip").child(
                column().height(100.).shrink(0.).child(text("Clipped content").wrap(true))).show(ui);
        });
    }
}

#[test]
fn borders_padding_clips_and_keyboard_only_focus_are_real_backend_properties() {
    let mut ui = TreeTester::with_viewport(Demo::default(), (400., 300.));
    ui.set_reduced_motion(true);
    let action = ui.expect("Action").rect();
    assert_eq!(action.origin(), kurbo::Point::new(12., 8.));
    let border = resolve_color(ui.source.tree.theme(), Color::Border);
    let scene = ui.scene.flattened();
    assert!(scene.commands.iter().any(|command| {
        if let PaintCommand::Fill {
            brush: Brush::Solid(color),
            shape,
            transform,
            ..
        } = command
        {
            let bounds = transform.transform_rect_bbox(shape.bounding_box());
            *color == border
                && (bounds.width() - action.width()).abs() < 0.01
                && bounds.contains(action.center())
        } else {
            false
        }
    }));
    let clip = ui.expect("Clip").rect();
    plico_renderer::assert_draws!(
        scene.commands,
        PaintCommand::PushClip { clip: shape, transform }
        if (transform.transform_rect_bbox(shape.bounding_box()).width() - clip.width()).abs() < 0.01
            && transform.transform_rect_bbox(shape.bounding_box()).contains(clip.center())
    );

    let send = |ui: &mut TreeTester<Demo>, phase| {
        let event = PointerButton::Primary.at(phase, Point::new(24., 18.));
        ui.dispatch_event(event);
    };
    let focus_ring = |ui: &TreeTester<Demo>| {
        let focus = resolve_color(ui.source.tree.theme(), Color::Focus);
        ui.scene.any_command(|cmd| {
            matches!(cmd, PaintCommand::Stroke { style, brush: Brush::Solid(color), .. }
                if style.width == 2. && *color == focus)
        })
    };
    send(&mut ui, PointerPhase::Down);
    let pressed_color = resolve_color(ui.source.tree.theme(), Color::ControlPressed);
    plico_renderer::assert_draws!(
        ui.scene,
        PaintCommand::Fill { brush: Brush::Solid(color), shape, transform, .. }
        if *color == pressed_color
        && shape.contains(transform.inverse() * action.center())
    );
    assert!(!focus_ring(&ui));
    send(&mut ui, PointerPhase::Up);
    let target = ui.expect("Action").id;
    ui.focus(target);
    assert!(focus_ring(&ui));

    ui.update(|view| view.locked = true);
    assert_eq!(ui.semantics().focus, None);
    assert!(!ui.handle_action(SemanticAction::Click { target }));
}

#[test]
fn axis_padding_animates_with_virtual_clock_without_redeclaring_view() {
    let mut ui = TreeTester::with_viewport(Demo::default(), (400., 300.));
    ui.update(|view| view.roomy = true);
    let calls = ui.view().calls;
    assert_eq!(ui.expect("Action").rect().x0, 12.);
    ui.advance(Duration::from_millis(120));
    assert_eq!(ui.expect("Action").rect().x0, 22.);
    ui.advance(Duration::from_millis(120));
    assert_eq!(ui.expect("Action").rect().x0, 32.);
    assert_eq!(ui.view().calls, calls);
}

#[derive(Default)]
struct FocusDemo {
    checked: bool,
    value: f64,
    input: String,
}

impl TreeView for FocusDemo {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().align(Align::Start).gap(8.).show(ui, |ui| {
            button_base("Custom").size(100., 28.).child(text("Custom")).show(ui);
            checkbox("Check", &mut self.checked).show(ui);
            slider("Level", &mut self.value, 0.0..=1.0).width(150.).show(ui);
            text_input("Editor", &mut self.input).width(170.).show(ui);
            button("Keep editor").keep_pointer_focus().show(ui);
            scroll().size(190., 90.).aria_label("Scroll area").child(box_().size(165., 270.)).show(ui);
        });
    }
}

fn painted_color(ui: &TreeTester<FocusDemo>, color: Color) -> bool {
    let color = resolve_color(ui.source.tree.theme(), color);
    ui.scene.any_command(
        |cmd| matches!(cmd, PaintCommand::Stroke { brush: Brush::Solid(ink), .. } if *ink == color),
    )
}

#[test]
fn pointer_keeps_control_focused_without_painting_the_keyboard_ring() {
    let mut ui = TreeTester::with_viewport(FocusDemo::default(), (400., 360.));
    for label in ["Custom", "Check", "Level"] {
        ui.press_key("Tab");
        let node = ui.expect(label);
        assert_eq!(ui.semantics().focus, Some(node.id), "{label}");
        ui.advance(Duration::from_millis(250));
        assert!(
            painted_color(&ui, Color::Focus),
            "keyboard ring for {label}"
        );

        let [x0, y0, x1, y1] = node.bounds;
        ui.click_point((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        ui.advance(Duration::from_millis(250));
        assert_eq!(ui.semantics().focus, Some(node.id), "{label}");
        assert!(
            !painted_color(&ui, Color::Focus),
            "pointer ring for {label}"
        );
    }
}

#[test]
fn window_focus_hides_and_restores_the_retained_keyboard_ring() {
    let mut ui = TreeTester::with_viewport(FocusDemo::default(), (400., 360.));
    ui.press_key("Tab");
    let focused = ui.semantics().focus.unwrap();
    ui.advance(Duration::from_millis(250));
    assert!(painted_color(&ui, Color::Focus));

    ui.dispatch_event(UiEvent::Focus(false));
    assert!(!painted_color(&ui, Color::Focus));

    ui.dispatch_event(UiEvent::Focus(true));
    ui.advance(Duration::from_millis(250));
    ui.assert_focused(focused);
    assert!(painted_color(&ui, Color::Focus));
}

#[test]
fn scroll_body_blurs_an_editor_but_its_scrollbar_and_keep_focus_button_do_not() {
    let mut ui = TreeTester::with_viewport(FocusDemo::default(), (400., 360.));
    ui.focus_input("Editor");
    let editor = ui.expect("Editor").id;
    ui.assert_focused(editor);
    assert!(
        painted_color(&ui, Color::Accent),
        "pointer-focused editor caret"
    );

    ui.click_button("Keep editor");
    ui.assert_focused(editor);
    assert!(painted_color(&ui, Color::Accent));

    let [x0, y0, x1, y1] = ui.expect("Scroll area").bounds;
    let track = Point::new(f64::from(x1) - 5., f64::from(y1) - 10.);
    ui.dispatch_event(UiEvent::mouse_move(track));
    ui.click_point(track.x as f32, track.y as f32);
    assert_eq!(ui.semantics().focus, Some(editor), "scrollbar keeps focus");
    assert!(ui.scroll_offsets(ScrollAxis::Vertical)[0] > 0.);

    ui.click_point(x0 + 15., y0 + 15.);
    assert_eq!(
        ui.semantics().focus,
        None,
        "scroll content blurs the editor"
    );
    assert!(!painted_color(&ui, Color::Accent));
}
