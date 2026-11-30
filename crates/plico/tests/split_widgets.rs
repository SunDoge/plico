//! The split binding consumes numeric input independently of any window host.
use plico::{Engine, WidgetRole, prelude::*};

#[test]
fn splits_convert_divider_input_to_the_binding_unit() {
    for (percent, second, expected) in [
        (false, false, 200.0),
        (false, true, 399.0),
        (true, false, 200.0 / 599.0 * 100.0),
        (true, true, 399.0 / 599.0 * 100.0),
    ] {
        let mut engine = Engine::default();
        engine.set_viewport(600., 300.).unwrap();
        let mut value = if percent { 30. } else { 120. };
        let mut changed = false;
        let mut declare = |cx: &mut UiContext<'_>| {
            let mut split = split_pane(cx, &mut value);
            if percent {
                split = split.percent();
            }
            if second {
                split = split.second();
            }
            changed = split.panes(
                |cx| {
                    text(cx, "First");
                },
                |cx| {
                    text(cx, "Second");
                },
            );
        };
        engine.frame_declarations(&mut declare).unwrap();
        let root = engine.node(engine.root()).unwrap().children[0];
        let divider = engine.node(root).unwrap().children[1];
        let node = engine.node(divider).unwrap();
        assert_eq!(node.style.role, Some(WidgetRole::Separator));
        assert_eq!(node.text, "Divider");
        engine.queue_value(divider, 200.);
        engine.frame_declarations(&mut declare).unwrap();
        assert!(changed);
        assert!((value - expected).abs() < 0.001);
    }
}
