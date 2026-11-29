//! MyGO's color picker: named swatches, saturation/value field, hue control
//! and editable hex input write an RGB literal into the caller's color.
use plico::prelude::*;
use plico::{Engine, Entity};

fn frame(engine: &mut Engine, view: impl FnOnce(&mut UiContext<'_>)) {
    engine.frame_declarations(view).unwrap();
}

fn find(engine: &Engine, label: &str) -> Option<Entity> {
    fn walk(engine: &Engine, id: Entity, label: &str, found: &mut Option<Entity>) {
        let node = engine.node(id).unwrap();
        if node.text == label && node.kind != plico::Kind::TooltipAnchor && found.is_none() {
            *found = Some(id);
        }
        let children = node.children.to_vec();
        for child in children {
            walk(engine, child, label, found);
        }
    }
    let mut found = None;
    walk(engine, engine.root(), label, &mut found);
    found
}

fn named(engine: &Engine, label: &str) -> Entity {
    find(engine, label).unwrap_or_else(|| panic!("no node named {label:?}"))
}

fn input_text(engine: &Engine, label: &str) -> String {
    engine
        .input(named(engine, label))
        .and_then(|(buffer, _)| buffer.text())
        .unwrap_or_default()
}

#[test]
fn swatches_set_an_rgb_literal_and_the_hex_readout_follows() {
    let mut color = Color::Literal(0xef4444);
    let mut engine = Engine::default();
    let mut changed = true;
    frame(&mut engine, |cx| {
        changed = color_picker(cx, &mut color);
    });
    assert!(!changed, "declaring a picker does not change the color");
    assert_eq!(color, Color::Literal(0xef4444));
    assert_eq!(input_text(&engine, "Hex"), "#ef4444");

    engine.queue_click(named(&engine, "Blue"));
    frame(&mut engine, |cx| {
        changed = color_picker(cx, &mut color);
    });
    assert!(changed);
    assert_eq!(color, Color::Literal(0x3b82f6));
    frame(&mut engine, |cx| {
        color_picker(cx, &mut color);
    });
    assert_eq!(input_text(&engine, "Hex"), "#3b82f6");

    // Clicking the selected swatch keeps the color and reports no change.
    engine.queue_click(named(&engine, "Blue"));
    frame(&mut engine, |cx| {
        changed = color_picker(cx, &mut color);
    });
    assert!(!changed);
    assert_eq!(color, Color::Literal(0x3b82f6));

    let hex = named(&engine, "Hex");
    engine.input(hex).unwrap().0.set("#0f0".to_owned().into());
    frame(&mut engine, |cx| {
        changed = color_picker(cx, &mut color);
    });
    assert!(changed);
    assert_eq!(color, Color::Literal(0x00ff00));
}

#[test]
fn the_hue_slider_rebuilds_the_literal_and_external_changes_reset_the_hue() {
    let mut color = Color::Literal(0xff0000);
    let mut engine = Engine::default();
    frame(&mut engine, |cx| {
        color_picker(cx, &mut color);
    });
    let hue = named(&engine, "Hue");
    let mut changed = false;
    engine.queue_value(hue, 120.);
    frame(&mut engine, |cx| {
        changed = color_picker(cx, &mut color);
    });
    assert!(changed);
    assert_eq!(
        color,
        Color::Literal(0x00ff00),
        "hue 120 of full value is green"
    );

    // The application replaced the color: the picker derives its hue again.
    color = Color::Literal(0x0000ff);
    frame(&mut engine, |cx| {
        color_picker(cx, &mut color);
    });
    engine.queue_value(hue, 0.);
    frame(&mut engine, |cx| {
        color_picker(cx, &mut color);
    });
    assert_eq!(
        color,
        Color::Literal(0xff0000),
        "the external blue moved the picker to hue 240"
    );
}

#[test]
fn color_well_discloses_the_picker_and_reports_color_edits() {
    let mut color = Color::Literal(0xef4444);
    let mut open = false;
    let mut engine = Engine::default();
    let mut changed = false;
    let view = |cx: &mut UiContext, color: &mut Color, open: &mut bool, changed: &mut bool| {
        *changed = color_well(cx, "Tint", color, open);
    };
    frame(&mut engine, |cx| {
        view(cx, &mut color, &mut open, &mut changed)
    });
    assert!(!open);
    assert!(!changed);
    assert!(find(&engine, "Tint").is_some());
    let tint = named(&engine, "Tint");
    assert_eq!(engine.accessible_value(tint), Some("#ef4444"));
    assert!(find(&engine, "Hue").is_none(), "the picker starts folded");

    engine.queue_click(named(&engine, "Tint"));
    frame(&mut engine, |cx| {
        view(cx, &mut color, &mut open, &mut changed)
    });
    assert!(open);
    assert!(find(&engine, "Hue").is_some());

    engine.queue_click(named(&engine, "Blue"));
    frame(&mut engine, |cx| {
        view(cx, &mut color, &mut open, &mut changed)
    });
    assert_eq!(color, Color::Literal(0x3b82f6));
    assert!(changed);

    engine.queue_click(named(&engine, "Tint"));
    frame(&mut engine, |cx| {
        view(cx, &mut color, &mut open, &mut changed)
    });
    assert!(!open);
    engine.set_time(plico::FrameTime {
        now: std::time::Duration::from_secs(1),
        delta: std::time::Duration::from_secs(1),
    });
    frame(&mut engine, |cx| {
        view(cx, &mut color, &mut open, &mut changed)
    });
    assert!(
        find(&engine, "Hue").is_none(),
        "the picker folds with the well"
    );
}

#[test]
fn alpha_round_trips_through_hex_and_is_preserved_by_hue_edits() {
    let mut color = Color::Accent;
    let mut engine = Engine::default();
    let view = |cx: &mut UiContext, color: &mut Color| {
        color_picker(cx, color);
    };
    frame(&mut engine, |cx| view(cx, &mut color));
    let hex = named(&engine, "Hex");
    engine.input(hex).unwrap().0.set("#f008".to_owned().into());
    frame(&mut engine, |cx| view(cx, &mut color));
    assert_eq!(color, Color::rgba(255, 0, 0, 136));

    let hue = named(&engine, "Hue");
    engine.queue_value(hue, 120.);
    frame(&mut engine, |cx| view(cx, &mut color));
    assert_eq!(color, Color::rgba(0, 255, 0, 136));
    assert_eq!(input_text(&engine, "Hex"), "#00ff0088");

    let opacity = named(&engine, "Opacity");
    engine.queue_value(opacity, 0.5);
    frame(&mut engine, |cx| view(cx, &mut color));
    assert_eq!(color, Color::Rgba(0x00ff0080));
    assert_eq!(
        serde_json::from_str::<Color>(&serde_json::to_string(&color).unwrap()).unwrap(),
        color
    );
    assert_eq!(Theme::default().resolve_rgba(color), 0x00ff0080);

    engine.queue_click(named(&engine, "Blue"));
    frame(&mut engine, |cx| view(cx, &mut color));
    assert_eq!(color, Color::Literal(0x3b82f6));
}
