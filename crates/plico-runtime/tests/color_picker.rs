use plico::prelude::*;
use plico_renderer::SemanticRole;
use plico_runtime::{
    HostView,
    testing::{Command, Tester},
};

struct Tint {
    color: Color,
    open: bool,
}

impl HostView for Tint {
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .align(Align::Start)
            .gap(8)
            .padding(12)
            .children(|cx| {
                color_well(cx, "Tint", &mut self.color, &mut self.open);
                button(cx).text("Outside");
            });
    }
}

#[test]
fn color_well_anchors_its_picker_and_restores_focus_on_close() {
    let mut ui = Tester::new(
        Tint {
            color: Color::Literal(0xff0000),
            open: false,
        },
        500,
        450,
    )
    .unwrap();
    let well = ui.get_by_role(SemanticRole::ColorWell, "Tint").unwrap();
    let outside = ui.get_by_role(SemanticRole::Button, "Outside").unwrap();
    assert_eq!(well.value.as_deref(), Some("#ff0000"));
    assert_eq!(well.relations.as_ref().unwrap().description, well.value);

    ui.click("Tint").unwrap();
    ui.settle().unwrap();
    assert!(ui.view().open);
    let square = ui
        .get_by_role(SemanticRole::Slider, "Saturation and brightness")
        .unwrap();
    assert!(square.bounds[1] >= well.bounds[3]);
    ui.move_to("Saturation and brightness").unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Crosshair);
    ui.move_to("Hex").unwrap();
    assert_eq!(ui.pointer_cursor(), CursorStyle::Text);
    assert_eq!(
        square.value.as_deref(),
        Some("100% saturation, 100% brightness")
    );
    let hex_field = ui.get_by_role(SemanticRole::TextInput, "Hex").unwrap();
    assert!((hex_field.bounds[2] - square.bounds[2]).abs() <= 0.5);
    assert!(ui.shader_diagnostics().next().is_none());
    ui.execute(Command::SetValue {
        label: "Opacity".into(),
        value: 0.5,
    })
    .unwrap();
    assert_eq!(ui.view().color, Color::Rgba(0xff000080));

    ui.execute(Command::Focus {
        role: "slider".into(),
        label: "Saturation and brightness".into(),
        occurrence: None,
    })
    .unwrap();
    ui.key("ArrowLeft").unwrap();
    assert!(
        ui.get_by_role(SemanticRole::Slider, "Saturation and brightness")
            .unwrap()
            .numeric_value
            .unwrap()
            < 100.
    );
    ui.key("ArrowDown").unwrap();
    let rgba = Theme::default().resolve_rgba(ui.view().color);
    assert_eq!(rgba as u8, 128);
    assert!(rgba >> 24 < 255);

    ui.key("Escape").unwrap();
    ui.settle().unwrap();
    assert!(!ui.view().open);
    assert_eq!(ui.snapshot().focus, Some(well.id));
    assert_eq!(
        ui.get_by_role(SemanticRole::Button, "Outside")
            .unwrap()
            .bounds,
        outside.bounds
    );
    let hex = format!("#{rgba:08x}");
    assert_eq!(
        ui.get_by_role(SemanticRole::ColorWell, "Tint")
            .unwrap()
            .value
            .as_deref(),
        Some(hex.as_str())
    );

    ui.key("Enter").unwrap();
    ui.settle().unwrap();
    assert!(ui.view().open);
    ui.press_at(485., 425.).unwrap();
    ui.release_at(485., 425.).unwrap();
    ui.settle().unwrap();
    assert!(!ui.view().open);

    ui.key(" ").unwrap();
    ui.settle().unwrap();
    assert!(ui.view().open);
    let square = ui
        .get_by_role(SemanticRole::Slider, "Saturation and brightness")
        .unwrap();
    let x = square.bounds[0] + (square.bounds[2] - square.bounds[0]) * 0.25;
    let y = square.bounds[1] + (square.bounds[3] - square.bounds[1]) * 0.75;
    ui.press_at(
        f64::from(square.bounds[2] - 2.),
        f64::from(square.bounds[1] + 2.),
    )
    .unwrap();
    ui.release_at(f64::from(x), f64::from(y)).unwrap();
    ui.settle().unwrap();
    let square = ui
        .get_by_role(SemanticRole::Slider, "Saturation and brightness")
        .unwrap();
    assert!((square.numeric_value.unwrap() - 25.).abs() < 1.);
    assert_eq!(Theme::default().resolve_rgba(ui.view().color) as u8, 128);
}

#[test]
fn square_applies_the_release_even_if_the_pointer_moves_before_the_next_frame() {
    use plico_renderer::{
        FrameSource, Point, PointerButton, PointerEvent, PointerPhase, PointerProperties,
        TextContext, UiEvent,
    };
    use plico_runtime::Source;

    let mut source = Source::new(Tint {
        color: Color::Rgba(0x3b82f680),
        open: true,
    });
    source.set_reduced_motion(true);
    let mut text = TextContext::new();
    source.build_frame(&mut text, 500, 450);
    let semantics = source.semantics();
    let square = semantics
        .node_by_role(SemanticRole::Slider, "Saturation and brightness", None)
        .unwrap();
    let [x0, y0, x1, y1] = square.bounds.map(f64::from);
    let top_right = Point {
        x: x1 - 1.,
        y: y0 + 1.,
    };
    let bottom_left = Point {
        x: x0 + 1.,
        y: y1 - 1.,
    };
    let event = |phase, position| {
        UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: plico::Modifiers::empty(),
            properties: PointerProperties::default(),
        })
    };
    source.handle_event(event(PointerPhase::Down, top_right));
    source.build_frame(&mut text, 500, 450);
    source.handle_event(event(PointerPhase::Up, bottom_left));
    source.handle_event(event(PointerPhase::Move, top_right));
    source.build_frame(&mut text, 500, 450);
    let [r, g, b, a] = Theme::default()
        .resolve_rgba(source.view().color)
        .to_be_bytes();
    assert!(r.max(g).max(b) <= 3);
    assert_eq!(a, 128);
}

#[test]
fn saturation_range_uses_whole_percent_steps_without_quantizing_the_color() {
    // 254/255 saturation rounds to 100%, but the source still has one unit of green.
    let original = Color::Rgba(0xff010180);
    let mut ui = Tester::new(
        Tint {
            color: original,
            open: true,
        },
        500,
        450,
    )
    .unwrap();
    ui.settle().unwrap();
    let label = "Saturation and brightness";
    let square = ui.get_by_role(SemanticRole::Slider, label).unwrap();
    assert_eq!(square.numeric_value, Some(100.));
    assert_eq!(square.numeric_value_step, Some(1.));
    assert_eq!(ui.view().color, original);

    ui.execute(Command::SetValue {
        label: label.into(),
        value: 62.,
    })
    .unwrap();
    ui.settle().unwrap();
    let square = ui.get_by_role(SemanticRole::Slider, label).unwrap();
    assert_eq!(square.numeric_value, Some(62.));
    assert_eq!(
        square.value.as_deref(),
        Some("62% saturation, 100% brightness")
    );
    assert_eq!(ui.view().color, Color::Rgba(0xff616180));
}

#[test]
fn opacity_hits_follow_the_checkerboard_to_opaque_gradient_in_rtl() {
    struct Picker(Color);
    impl HostView for Picker {
        fn show(&mut self, cx: &mut UiContext<'_>) {
            column(cx).direction(Direction::Rtl).children(|cx| {
                color_picker(cx, &mut self.0);
            });
        }
    }
    let mut ui = Tester::new(Picker(Color::Literal(0xff0000)), 360, 400).unwrap();
    let slider = ui.get_by_role(SemanticRole::Slider, "Opacity").unwrap();
    let [left, top, right, bottom] = slider.bounds.map(f64::from);
    let y = (top + bottom) / 2.;
    for (x, alpha) in [(left + 1., 0), (right - 1., 255)] {
        ui.press_at(x, y).unwrap();
        ui.release_at(x, y).unwrap();
        assert_eq!(Theme::default().resolve_rgba(ui.view().0) as u8, alpha);
    }
}
