use plico::{Engine, Entity};

pub fn find(engine: &Engine, label: &str) -> Option<Entity> {
    fn walk(engine: &Engine, id: Entity, label: &str) -> Option<Entity> {
        let node = engine.node(id).unwrap();
        if node.text == label {
            return Some(id);
        }
        node.children
            .iter()
            .find_map(|&child| walk(engine, child, label))
    }

    walk(engine, engine.root(), label)
}
