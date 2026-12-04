use plico::{Engine, Entity, UiContext};

pub fn find(engine: &Engine, label: &str) -> Entity {
    fn walk(engine: &Engine, id: Entity, label: &str) -> Option<Entity> {
        let node = engine.node(id).unwrap();
        if node.text == label {
            return Some(id);
        }
        node.children.iter().find_map(|id| walk(engine, *id, label))
    }
    walk(engine, engine.root(), label).unwrap()
}

pub fn check_identity(view: fn(&mut UiContext, bool, &mut usize)) {
    let mut engine = Engine::default();
    let mut clicks = 0;
    engine
        .frame_declarations(|cx| view(cx, true, &mut clicks))
        .unwrap();
    let stable = find(&engine, "Stable");
    let nested = find(&engine, "Nested");
    engine.queue_click(stable);
    engine
        .frame_declarations(|cx| view(cx, false, &mut clicks))
        .unwrap();
    assert_eq!(find(&engine, "Stable"), stable);
    assert_eq!(find(&engine, "Nested"), nested);
    assert_eq!(clicks, 1);
}

pub fn check_renamed_context(view: fn(&mut UiContext, bool)) {
    let mut engine = Engine::default();
    engine.frame_declarations(|cx| view(cx, true)).unwrap();
    let stable = find(&engine, "Stable");
    engine.frame_declarations(|cx| view(cx, false)).unwrap();
    assert_eq!(find(&engine, "Stable"), stable);
}
