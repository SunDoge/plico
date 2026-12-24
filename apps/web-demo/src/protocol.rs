//! Split-WASM UI contract. The host owns layout, input routing and painting.
mod snapshot;

use plico::KeyEvent;
use rkyv::{Archive, Deserialize, Serialize};
pub use snapshot::StateSnapshot;
use std::collections::HashSet;

#[derive(Debug, snafu::Snafu)]
pub enum Error {
    #[snafu(display("invalid application tree: {message}"))]
    Tree { message: String },
    #[snafu(display("application checkpoint encoding failed: {source}"))]
    Checkpoint { source: rmp_serde::encode::Error },
    #[snafu(display("unsupported application protocol {actual}"))]
    Protocol { actual: u32 },
}

pub type Result<T> = std::result::Result<T, Error>;

pub const ABI: u32 = 18;
pub const CAPACITY: usize = 1 << 20;

#[derive(Clone, Default, Archive, Serialize, Deserialize, serde::Serialize)]
pub struct ServiceSnapshot {
    pub instance: u64,
    pub progress: u64,
}

#[derive(Default, Archive, Serialize, Deserialize)]
pub struct Input {
    pub base: Option<u64>,
    pub services: ServiceSnapshot,
    pub state: StateSnapshot,
    pub clicks: Vec<u32>,
    pub key_events: Vec<KeyEvent>,
}

/// Preorder declarations with stable, frame-wide widget IDs. Each button's ID
/// is also its action token. Depth is bounded before the host builds widgets.
#[derive(Clone, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    pub depth: u8,
    pub widget: Widget,
}

#[derive(Clone, Debug, PartialEq, Eq, Archive, Serialize, Deserialize)]
pub enum Widget {
    Scroll,
    Column { padding: u16, gap: u16 },
    Row { gap: u16 },
    Text { value: String, size: u16 },
    Svg { source: String, size: u16 },
    Button { label: String },
}

impl Widget {
    fn container(&self) -> bool {
        matches!(self, Self::Scroll | Self::Column { .. } | Self::Row { .. })
    }
}

#[derive(Archive, Serialize, Deserialize)]
pub enum Update {
    Full(Vec<Node>),
    Text(Vec<(u32, String)>),
}

impl Update {
    pub fn between(previous: &[Node], next: &[Node]) -> Option<Self> {
        if previous.len() != next.len() {
            return None;
        }
        let mut changes = Vec::new();
        for (a, b) in previous.iter().zip(next) {
            if a == b {
                continue;
            }
            if a.id == b.id
                && a.depth == b.depth
                && let (Widget::Text { size: old, .. }, Widget::Text { size, value }) =
                    (&a.widget, &b.widget)
                && old == size
            {
                changes.push((a.id, value.clone()));
            } else {
                return None;
            }
        }
        Some(Self::Text(changes))
    }
}

#[derive(Archive, Serialize, Deserialize)]
pub struct Reply {
    pub abi: u32,
    pub revision: u64,
    pub state: StateSnapshot,
    pub update: Update,
    pub reset: Option<String>,
    pub key_handled: bool,
}

impl Reply {
    /// Validate before committing any state, including when replacing a module.
    pub fn resolve(self, base: Option<u64>, previous: &[Node]) -> Result<Frame> {
        if self.abi != ABI {
            return Err(Error::Protocol { actual: self.abi });
        }
        let nodes = match self.update {
            Update::Full(nodes) => {
                validate(&nodes)?;
                nodes
            }
            Update::Text(changes) => {
                if base.and_then(|v| v.checked_add(1)) != Some(self.revision) {
                    return Err(invalid("text update has no matching baseline"));
                }
                let mut nodes = previous.to_vec();
                let mut seen = HashSet::new();
                for (id, next) in changes {
                    let target = nodes.iter_mut().find(|node| node.id == id);
                    if !seen.insert(id)
                        || !matches!(
                            target,
                            Some(Node {
                                widget: Widget::Text { .. },
                                ..
                            })
                        )
                    {
                        return Err(invalid("invalid text update target"));
                    }
                    if let Some(Node {
                        widget: Widget::Text { value, .. },
                        ..
                    }) = target
                    {
                        *value = next;
                    }
                }
                nodes
            }
        };
        Ok(Frame {
            revision: self.revision,
            state: self.state,
            nodes,
            reset: self.reset,
        })
    }
}

pub struct Frame {
    pub revision: u64,
    pub state: StateSnapshot,
    pub nodes: Vec<Node>,
    pub reset: Option<String>,
}

fn validate(nodes: &[Node]) -> Result<()> {
    let mut seen = HashSet::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        if node.id == 0 || !seen.insert(node.id) || node.depth > 48 {
            return Err(invalid("invalid or duplicate widget ID or depth"));
        }
        if let Some(previous) = index.checked_sub(1).map(|index| &nodes[index]) {
            if node.depth > previous.depth
                && (node.depth != previous.depth + 1 || !previous.widget.container())
            {
                return Err(invalid("widget has no container parent"));
            }
        } else if node.depth != 0 {
            return Err(invalid("first widget must be at root depth"));
        }
    }
    Ok(())
}

fn invalid(message: &str) -> Error {
    Error::Tree {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_deltas_leave_the_baseline_intact() {
        let original = crate::render(Input::default()).unwrap();
        let nodes = original.resolve(None, &[]).unwrap().nodes;
        let bad = |changes| Reply {
            abi: ABI,
            revision: 2,
            state: StateSnapshot::default(),
            update: Update::Text(changes),
            reset: None,
            key_handled: false,
        };
        assert!(
            bad(vec![(4, "test".into()), (4, "again".into())])
                .resolve(Some(1), &nodes)
                .is_err()
        );
        assert!(
            bad(vec![(1, "container".into())])
                .resolve(Some(1), &nodes)
                .is_err()
        );
        assert!(bad(vec![]).resolve(Some(2), &nodes).is_err());
        assert_eq!(
            nodes,
            crate::render(Input::default())
                .unwrap()
                .resolve(None, &[])
                .unwrap()
                .nodes
        );
    }
}
