use counter_contract::{CounterView, Frame, State};
use serde_json::{Value, json};

#[derive(Default)]
pub struct Counter;

#[xabi::module]
mod exports {
    use super::*;

    #[xabi::xabi(name = "counter", version = 1)]
    impl CounterView for Counter {
        fn render(&self, state: State) -> xabi::Result<Frame> {
            let count = match state.action {
                1 => state.count.saturating_add(1),
                2 => 0,
                _ => state.count,
            };
            Ok(Frame {
                json: counter(count).to_string(),
                count,
            })
        }
    }
}

fn counter(count: i32) -> Value {
    json!({
        "kind": "element",
        "element": "column",
        "style": { "gap": 12, "padding": 24 },
        "children": [
            text(format!("Count: {count}"), 24),
            {
                "kind": "element",
                "element": "row",
                "style": { "gap": 8 },
                "children": [
                    button("Increment", 1, 0x5149a6, 0xffffff),
                    button("Reset", 2, 0xe9e8f1, 0x242139)
                ]
            }
        ]
    })
}

fn text(label: impl Into<String>, size: u32) -> Value {
    json!({
        "kind": "element",
        "element": "text",
        "label": label.into(),
        "style": { "font_size": size }
    })
}

fn button(label: &str, action: u32, background: u32, foreground: u32) -> Value {
    let mut caption = text(label, 14);
    caption["style"]["foreground"] = json!(foreground);
    json!({
        "kind": "element",
        "element": "pressable",
        "label": label,
        "action": action,
        "style": { "height": 36, "center": true, "radius": 8, "padding": 10, "background": background },
        "children": [caption]
    })
}
