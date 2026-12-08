use super::controls::dispatch_pointer;
use super::*;
use plico_renderer::{PaintCommand, PointerPhase::*, SemanticRole::*};

#[test]
fn group_press_shades_one_shared_face_and_keeps_menu_commands_clickable() {
    let mut ui = exhibition();
    let [left, top, right, bottom] = bounds(&ui, Button, "Archive");
    let (x, y) = (
        f64::from((left + right) * 0.5),
        f64::from((top + bottom) * 0.5),
    );
    dispatch_pointer(&mut ui, Move, x, y);
    dispatch_pointer(&mut ui, Down, x, y);
    ui.advance(Duration::from_millis(180));
    let layers: Vec<_> = ui
        .scene
        .flattened()
        .commands
        .into_iter()
        .filter_map(|command| {
            if let PaintCommand::Shader { effect, .. } = command
                && effect.values().get(23) == Some(&-1.)
                && effect.values().get(17) == Some(&1.)
            {
                Some(effect.logical_size()[0])
            } else {
                None
            }
        })
        .collect();
    assert_eq!(layers.len(), 1);
    assert!(layers[0] > right - left + 40.);
    assert_eq!(bounds(&ui, Button, "Archive"), [left, top, right, bottom]);
    dispatch_pointer(&mut ui, Up, x, y);

    for (label, role, choice) in [
        ("More", MenuItem, "Mute thread"),
        ("Remind me", Button, "Tonight at 8"),
    ] {
        let opener = bounds(&ui, Button, label);
        tap(&mut ui, opener);
        ui.advance(Duration::from_millis(900));
        let item = bounds(&ui, role, choice);
        tap(&mut ui, item);
        ui.advance(Duration::from_millis(800));
    }
    assert!(
        ui.semantics()
            .node_by_role(Button, "Tonight at 8", None)
            .is_some()
    );
}

fn clear_optics(ui: &TreeTester<RetainedGallery>) -> [f32; 3] {
    ui.scene
        .flattened()
        .commands
        .iter()
        .find_map(|command| {
            let PaintCommand::Shader { effect, .. } = command else {
                return None;
            };
            let values = effect.values();
            (values.get(13) == Some(&6.) && values.get(23) == Some(&0.))
                .then(|| [values[17], values[25], values[26]])
        })
        .expect("clear glass button")
}

#[test]
fn pointer_and_preview_use_the_same_clear_button_springs() {
    let mut pointer = gallery(Page::LiquidGlass);
    let [left, top, right, bottom] = bounds(&pointer, Button, "Play");
    let (x, y) = (
        f64::from((left + right) * 0.5),
        f64::from((top + bottom) * 0.5),
    );
    assert_eq!(clear_optics(&pointer), [0.; 3]);
    dispatch_pointer(&mut pointer, Move, x, y);
    pointer.advance(Duration::from_millis(100));
    let [press, horizontal, vertical] = clear_optics(&pointer);
    assert_eq!(press, 0.);
    assert!(horizontal > vertical && vertical > 0.);
    pointer.advance(Duration::from_millis(100));
    assert!(clear_optics(&pointer)[1] > 5.12);
    dispatch_pointer(&mut pointer, Down, x, y);
    pointer.advance(Duration::from_millis(100));
    let manual = clear_optics(&pointer)[0];
    assert!(manual > 0.5);
    assert_eq!(bounds(&pointer, Button, "Play"), [left, top, right, bottom]);
    dispatch_pointer(&mut pointer, Up, x, y);
    assert!(pointer.find("Pause").is_some());
    dispatch_pointer(&mut pointer, Leave, x, y);
    pointer.advance(Duration::from_secs(2));
    assert!(
        clear_optics(&pointer)
            .into_iter()
            .all(|value| value.abs() < 0.01)
    );

    let mut autoplay = gallery(Page::LiquidGlassShowcase);
    autoplay.click_toggle("Autoplay animations");
    autoplay.advance(Duration::from_millis(300));
    autoplay.advance(Duration::from_millis(100));
    assert!((clear_optics(&autoplay)[0] - manual).abs() < 0.001);
    let focus = autoplay.source.focused();
    autoplay.advance(Duration::from_millis(60));
    assert!(autoplay.find("Pause").is_some());
    assert_eq!(autoplay.source.focused(), focus);
}
