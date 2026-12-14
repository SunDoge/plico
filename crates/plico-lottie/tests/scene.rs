use kurbo::{Rect, Shape};
use plico_lottie::Animation;
use plico_renderer::{PaintCommand, Scene};
use std::time::Duration;

fn sample(a: &Animation, ms: u64) -> Rect {
    let mut scene = Scene::new();
    a.paint(
        &mut scene,
        Rect::new(0., 0., 100., 100.),
        Duration::from_millis(ms),
        true,
    );
    let PaintCommand::Fill { shape, .. } = &scene.commands[1] else {
        panic!("expected path")
    };
    assert_eq!(scene.commands.len(), 3);
    shape.bounding_box()
}

#[test]
fn animated_parent_precomposition_and_repeat_use_the_same_clock() {
    let data = br##"{"fr":10,"ip":0,"op":10,"w":100,"h":100,
        "assets":[{"id":"a","layers":[{"ty":1,"sw":20,"sh":10,"sc":"#00ff00"}]}],
        "layers":[{"ind":1,"ty":3,"ks":{"p":{"k":[{"t":0,"s":[0,0]},{"t":10,"s":[60,40]}]}}},
        {"ind":2,"parent":1,"ty":0,"refId":"a"}]}"##;
    let a = Animation::load(data).unwrap();
    assert_eq!(sample(&a, 0), Rect::new(0., 0., 20., 10.));
    assert_eq!(sample(&a, 500), Rect::new(30., 20., 50., 30.));
    assert_eq!(sample(&a, 1500), sample(&a, 500));
}

#[test]
fn rotated_group_is_baked_into_vector_geometry() {
    let a = Animation::load(
        br#"{"fr":30,"ip":0,"op":30,"w":100,"h":100,
      "layers":[{"ty":4,"shapes":[{"ty":"gr","it":[
        {"ty":"rc","s":{"k":[20,10]}},{"ty":"fl","c":{"k":[1,0,0,1]}},
        {"ty":"tr","p":{"k":[50,50]},"r":{"k":90}}]}]}]}"#,
    )
    .unwrap();
    assert_eq!(sample(&a, 0), Rect::new(45., 40., 55., 60.));
}

#[test]
fn rejects_invalid_timing_cycles_and_unsupported_images() {
    for layers in [r#"[{"ty":3,"ind":0,"parent":0}]"#, r#"[{"ty":2}]"#] {
        let data = format!(r#"{{"w":10,"h":10,"fr":24,"ip":0,"op":24,"layers":{layers}}}"#);
        assert!(Animation::load(data.as_bytes()).is_err());
    }
    assert!(Animation::load(br#"{"w":10,"h":10,"fr":0,"ip":0,"op":24,"layers":[]}"#).is_err());
}
