//! Replaceable UI guest. The host interprets declarations using plico-tree.
pub mod icons;
pub mod protocol;

use protocol::{ABI, Input, Node, Reply, Update, Widget};
use serde::{Deserialize, Serialize};

const INCREMENT: u32 = 8;
const RESET: u32 = 9;

#[derive(Default, Serialize, Deserialize)]
struct Counter {
    count: u64,
    // Required in the deliberately incompatible checkpoint fixture.
    #[cfg(feature = "schema-reset")]
    required: bool,
}

pub fn render(input: Input) -> plico_dev::Result<Reply> {
    let (mut counter, reset) = if input.state.is_empty() {
        (Counter::default(), None)
    } else {
        match input.state.decode::<Counter>() {
            Ok(state) => (state, None),
            Err(error) => (Counter::default(), Some(error.to_string())),
        }
    };
    let mut key_handled = false;
    for key in &input.key_events {
        if plico::Shortcut::physical("ArrowUp", plico::Modifiers::ALT).matches(key) {
            counter.count = counter.count.saturating_add(1);
            key_handled = true;
        }
    }
    for id in input.clicks {
        match id {
            INCREMENT => counter.count = counter.count.saturating_add(1),
            RESET => counter.count = 0,
            _ => {}
        }
    }
    let node = |id, depth, widget| Node { id, depth, widget };
    let text = |value: String, size| Widget::Text { value, size };
    let button = |label: &str| Widget::Button {
        label: label.into(),
    };
    let title = if cfg!(feature = "revised") {
        "Replaceable UI · revision 2"
    } else {
        "Replaceable UI · revision 1"
    };
    let nodes = vec![
        node(1, 0, Widget::Scroll),
        node(
            2,
            1,
            Widget::Column {
                padding: 32,
                gap: 16,
            },
        ),
        node(3, 2, text(title.into(), 28)),
        node(4, 2, text("Click Increment or press Alt + ↑.".into(), 14)),
        node(
            5,
            2,
            Widget::Svg {
                source: icons::ZAP.source().into(),
                size: 24,
            },
        ),
        node(6, 2, text(format!("Counter: {}", counter.count), 24)),
        node(7, 2, Widget::Row { gap: 8 }),
        node(INCREMENT, 3, button("Increment")),
        node(RESET, 3, button("Reset counter")),
        node(
            10,
            2,
            text(
                format!(
                    "Mock host service #{} · progress {}",
                    input.services.instance, input.services.progress
                ),
                14,
            ),
        ),
    ];
    Ok(Reply {
        abi: ABI,
        revision: 0,
        state: plico_dev::StateSnapshot::encode(&counter)
            .map_err(|source| plico_dev::Error::Checkpoint { source })?,
        update: Update::Full(nodes),
        reset,
        key_handled,
    })
}

#[cfg(all(feature = "guest", target_arch = "wasm32"))]
plico_wasm::export_ui!(
    protocol::ABI,
    protocol::CAPACITY,
    protocol::Input,
    |input: &protocol::ArchivedInput, output| {
        let Ok(input) = rkyv::deserialize::<_, rkyv::rancor::Error>(input) else {
            return 0;
        };
        let base = input.base;
        let key_probe = !input.key_events.is_empty();
        let Ok(mut reply) = render(input) else {
            return 0;
        };
        thread_local! {
            static LAST: std::cell::RefCell<(u64, Vec<Node>)> = const { std::cell::RefCell::new((0, Vec::new())) };
        }
        LAST.with_borrow_mut(|(revision, previous)| {
            let Update::Full(nodes) = reply.update else {
                return 0;
            };
            reply.revision = *revision + 1;
            let patch = base
                .filter(|r| *r == *revision && *r != 0)
                .and_then(|_| Update::between(previous, &nodes));
            let len = if let Some(patch) = patch {
                reply.update = patch;
                let Ok(len) = plico_wasm::write_archive(&reply, output) else {
                    return 0;
                };
                if !key_probe || reply.key_handled {
                    *previous = nodes;
                }
                len
            } else {
                reply.update = Update::Full(nodes);
                let Ok(len) = plico_wasm::write_archive(&reply, output) else {
                    return 0;
                };
                if (!key_probe || reply.key_handled)
                    && let Update::Full(nodes) = reply.update
                {
                    *previous = nodes;
                }
                len
            };
            if !key_probe || reply.key_handled {
                *revision = reply.revision;
            }
            len as u32
        })
    }
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_checkpoint_resets_counter_and_reports_the_failure() {
        // Reserved MessagePack marker in an otherwise valid checkpoint envelope.
        let state = serde_json::from_str("[193]").unwrap();
        let reply = render(Input {
            state,
            ..Default::default()
        })
        .unwrap();
        assert!(reply.reset.is_some());
        assert_eq!(reply.state.decode::<Counter>().unwrap().count, 0);
    }

    #[test]
    fn typed_services_stay_out_of_the_application_checkpoint() {
        let reply = render(Input {
            services: protocol::ServiceSnapshot {
                instance: 7,
                progress: 42,
            },
            ..Default::default()
        })
        .unwrap();
        let frame = reply.resolve(None, &[]).unwrap();
        assert!(frame.nodes.iter().any(|node| matches!(&node.widget, Widget::Text { value, .. } if value == "Mock host service #7 · progress 42")));
        assert_eq!(frame.state.decode::<Counter>().unwrap().count, 0);
        assert!(
            frame
                .state
                .decode::<serde_json::Value>()
                .unwrap()
                .get("instance")
                .is_none()
        );
    }
}
