//! A reusable node-graph model and immediate Plico editor surface.
//!
//! The graph is ordinary serializable Rust data. Transient pointer anchors
//! stay in Plico component state, so snapshots never restore a half-finished
//! drag. Edges are emitted as one SVG layer; nodes remain ordinary controls.

use serde::{Deserialize, Serialize};
use snafu::Snafu;
use std::collections::BTreeSet;

/// Stable node identity, independent of declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u64);

/// Stable port identity within its graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PortId(pub u64);

/// Stable edge identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EdgeId(pub u64);

/// One typed connection point on a node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: PortId,
    pub label: String,
    /// Application-defined compatibility class. Empty accepts any peer.
    #[serde(default)]
    pub kind: String,
}

/// One graph node. Positions and sizes are in graph logical pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub title: String,
    pub position: [f32; 2],
    pub size: [f32; 2],
    #[serde(default)]
    pub inputs: Vec<Port>,
    #[serde(default)]
    pub outputs: Vec<Port>,
}

/// One end of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Endpoint {
    pub node: NodeId,
    pub port: PortId,
}

/// Directed output-to-input connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub from: Endpoint,
    pub to: Endpoint,
}

/// Serializable node graph with internal stable-ID allocation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    next_id: u64,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            next_id: 1,
        }
    }
}

#[derive(Clone, Debug, Snafu, PartialEq, Eq)]
pub enum GraphError {
    #[snafu(display("node {id:?} does not exist"))]
    MissingNode { id: NodeId },
    #[snafu(display("port {port:?} is not an output of node {node:?}"))]
    MissingOutput { node: NodeId, port: PortId },
    #[snafu(display("port {port:?} is not an input of node {node:?}"))]
    MissingInput { node: NodeId, port: PortId },
    #[snafu(display("cannot connect incompatible port kinds {from:?} and {to:?}"))]
    Incompatible { from: String, to: String },
    #[snafu(display("the connection already exists"))]
    DuplicateEdge,
}

impl Graph {
    fn id(&mut self) -> u64 {
        // Imported/older snapshots may omit or carry a stale allocator. Never
        // let that turn a valid graph into duplicate application identities.
        let used = self
            .nodes
            .iter()
            .flat_map(|node| {
                std::iter::once(node.id.0)
                    .chain(node.inputs.iter().map(|port| port.id.0))
                    .chain(node.outputs.iter().map(|port| port.id.0))
            })
            .chain(self.edges.iter().map(|edge| edge.id.0))
            .max()
            .unwrap_or(0);
        let id = self.next_id.max(used.saturating_add(1)).max(1);
        self.next_id = id.saturating_add(1);
        id
    }

    /// Add a node and return its stable identity.
    pub fn add_node(
        &mut self,
        title: impl Into<String>,
        position: [f32; 2],
        size: [f32; 2],
    ) -> NodeId {
        let id = NodeId(self.id());
        self.nodes.push(Node {
            id,
            title: title.into(),
            position,
            size: [size[0].max(120.), size[1].max(72.)],
            inputs: Vec::new(),
            outputs: Vec::new(),
        });
        id
    }

    /// Add an input to an existing node.
    pub fn add_input(
        &mut self,
        node: NodeId,
        label: impl Into<String>,
        kind: impl Into<String>,
    ) -> Result<PortId, GraphError> {
        let id = PortId(self.id());
        let target = self
            .nodes
            .iter_mut()
            .find(|candidate| candidate.id == node)
            .ok_or(GraphError::MissingNode { id: node })?;
        target.inputs.push(Port {
            id,
            label: label.into(),
            kind: kind.into(),
        });
        Ok(id)
    }

    /// Add an output to an existing node.
    pub fn add_output(
        &mut self,
        node: NodeId,
        label: impl Into<String>,
        kind: impl Into<String>,
    ) -> Result<PortId, GraphError> {
        let id = PortId(self.id());
        let target = self
            .nodes
            .iter_mut()
            .find(|candidate| candidate.id == node)
            .ok_or(GraphError::MissingNode { id: node })?;
        target.outputs.push(Port {
            id,
            label: label.into(),
            kind: kind.into(),
        });
        Ok(id)
    }

    /// Connect an output to an input after validating identity and kind.
    pub fn connect(&mut self, from: Endpoint, to: Endpoint) -> Result<EdgeId, GraphError> {
        let from_node = self
            .nodes
            .iter()
            .find(|node| node.id == from.node)
            .ok_or(GraphError::MissingNode { id: from.node })?;
        let output = from_node
            .outputs
            .iter()
            .find(|port| port.id == from.port)
            .ok_or(GraphError::MissingOutput {
                node: from.node,
                port: from.port,
            })?;
        let to_node = self
            .nodes
            .iter()
            .find(|node| node.id == to.node)
            .ok_or(GraphError::MissingNode { id: to.node })?;
        let input = to_node
            .inputs
            .iter()
            .find(|port| port.id == to.port)
            .ok_or(GraphError::MissingInput {
                node: to.node,
                port: to.port,
            })?;
        if !output.kind.is_empty() && !input.kind.is_empty() && output.kind != input.kind {
            return Err(GraphError::Incompatible {
                from: output.kind.clone(),
                to: input.kind.clone(),
            });
        }
        if self
            .edges
            .iter()
            .any(|edge| edge.from == from && edge.to == to)
        {
            return Err(GraphError::DuplicateEdge);
        }
        let id = EdgeId(self.id());
        self.edges.push(Edge { id, from, to });
        Ok(id)
    }

    /// Remove a node and every edge attached to it.
    pub fn remove_node(&mut self, id: NodeId) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|node| node.id != id);
        self.edges
            .retain(|edge| edge.from.node != id && edge.to.node != id);
        self.nodes.len() != before
    }

    /// Remove one connection without changing either endpoint.
    pub fn remove_edge(&mut self, id: EdgeId) -> bool {
        let before = self.edges.len();
        self.edges.retain(|edge| edge.id != id);
        self.edges.len() != before
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }
}

/// Serializable view and selection state. Pointer anchors are intentionally
/// absent and remain transient component state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EditorState {
    pub pan: [f32; 2],
    pub zoom: f32,
    pub selected: BTreeSet<NodeId>,
    pub connecting: Option<Endpoint>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            pan: [28., 28.],
            zoom: 1.,
            selected: BTreeSet::new(),
            connecting: None,
        }
    }
}

impl EditorState {
    pub fn set_zoom(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(0.4, 2.5);
        }
    }

    pub fn reset_view(&mut self) {
        self.pan = [28., 28.];
        self.zoom = 1.;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorResponse {
    pub graph_changed: bool,
    pub selection_changed: bool,
    pub connection_created: Option<EdgeId>,
    pub connection_error: Option<GraphError>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorOptions {
    pub height: f32,
    pub surface_size: [f32; 2],
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            height: 560.,
            surface_size: [2400., 1600.],
        }
    }
}

fn screen(point: [f32; 2], state: &EditorState) -> [f32; 2] {
    [
        point[0] * state.zoom + state.pan[0],
        point[1] * state.zoom + state.pan[1],
    ]
}

fn port_offset_y(index: usize) -> f32 {
    58. + index as f32 * 28.
}

fn port_point(graph: &Graph, endpoint: Endpoint, output: bool) -> Option<[f32; 2]> {
    let node = graph.node(endpoint.node)?;
    let ports = if output { &node.outputs } else { &node.inputs };
    let index = ports.iter().position(|port| port.id == endpoint.port)?;
    let x = if output {
        node.position[0] + node.size[0]
    } else {
        node.position[0]
    };
    Some([x, node.position[1] + port_offset_y(index)])
}

fn compatible_input(graph: &Graph, from: Endpoint, to: Endpoint) -> bool {
    let Some(source) = graph
        .node(from.node)
        .and_then(|node| node.outputs.iter().find(|port| port.id == from.port))
    else {
        return false;
    };
    let Some(input) = graph
        .node(to.node)
        .and_then(|node| node.inputs.iter().find(|port| port.id == to.port))
    else {
        return false;
    };
    source.kind.is_empty() || input.kind.is_empty() || source.kind == input.kind
}

mod retained;
pub use retained::node_editor;

fn edge_reach(dx: f32, zoom: f32) -> f32 {
    // Nearby forward ports should not overshoot, while backward edges need
    // a larger shoulder to stay legible around adjacent nodes.
    (dx.abs() * 0.5).max(if dx >= 0. { 8. * zoom } else { 48. * zoom })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_validates_ports_kinds_duplicates_and_cascade_removal() {
        let mut graph = Graph::default();
        let source = graph.add_node("Source", [0., 0.], [180., 100.]);
        let sink = graph.add_node("Sink", [300., 0.], [180., 100.]);
        let out = graph.add_output(source, "Image", "rgba").unwrap();
        let input = graph.add_input(sink, "Image", "rgba").unwrap();
        let edge = graph
            .connect(
                Endpoint {
                    node: source,
                    port: out,
                },
                Endpoint {
                    node: sink,
                    port: input,
                },
            )
            .unwrap();
        assert_eq!(graph.edges[0].id, edge);
        assert_eq!(
            graph.connect(
                Endpoint {
                    node: source,
                    port: out
                },
                Endpoint {
                    node: sink,
                    port: input
                },
            ),
            Err(GraphError::DuplicateEdge)
        );
        assert!(graph.remove_node(source));
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn graph_round_trip_keeps_ids_and_allocator_monotonic() {
        let mut graph = Graph::default();
        let first = graph.add_node("One", [10., 20.], [180., 100.]);
        let mut encoded = serde_json::to_value(&graph).unwrap();
        encoded["next_id"] = serde_json::json!(0);
        let mut decoded: Graph = serde_json::from_value(encoded).unwrap();
        let second = decoded.add_node("Two", [20., 30.], [180., 100.]);
        assert!(second.0 > first.0);
    }
}
