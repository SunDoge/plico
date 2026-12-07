//! Owned graph editor declarations and a single retained vector edge layer.

use plico::drawing::{BezPath, Drawing};
use plico_tree::prelude::*;

use super::{
    EditorOptions, EditorResponse, EditorState, Endpoint, Graph, Node, NodeId, compatible_input,
    edge_reach, port_point, screen,
};

#[derive(Default)]
struct Edits {
    moved: Option<(NodeId, [f32; 2])>,
    selected: Option<NodeId>,
    port: Option<(Endpoint, bool)>,
    pan: [f32; 2],
    toolbar: Option<Toolbar>,
}

enum Toolbar {
    Zoom(f32),
    Reset,
    Delete,
}

/// Draw a reusable graph canvas with drag, selection, and port connection controls.
#[track_caller]
#[rustfmt::skip]
pub fn retained_node_editor(
    ui: &mut Ui<'_>,
    graph: &mut Graph,
    state: &mut EditorState,
    options: EditorOptions,
) -> EditorResponse {
    let mut edits = Edits::default();
    column().width_full().height(options.height).clip(true).radius(20.).background(Color::Surface)
        .border(1., Color::Border).show(ui, |ui| {
            let pan = drag_area("Pan node canvas").absolute(0., 0.).size_full().show(ui, |_| {});
            edits.pan = [pan.delta.0 as f32, pan.delta.1 as f32];
            canvas(edge_paths(graph, state), paint_edges).absolute(0., 0.)
                .size(options.surface_size[0], options.surface_size[1]).clip(true).show(ui);
            for node in &graph.nodes {
                ui.keyed(node.id.0, |ui| {
                    canvas_node(ui, graph, state, node, &mut edits)
                });
            }
            edits.toolbar = toolbar(ui, state);
            if state.connecting.is_some() {
                row().absolute(14., 14.).padding_x(10.).padding_y(6.).radius(10.).background(Color::Panel)
                    .show(ui, |ui| {
                        text("Choose a compatible input").color(Color::Muted).font_size(12.).show(ui);
                    });
            }
        });
    let before = (state.pan, state.zoom, state.connecting);
    let response = apply_edits(edits, graph, state);
    if before != (state.pan, state.zoom, state.connecting)
        || response.graph_changed
        || response.selection_changed
    {
        ui.request_rebuild();
    }
    response
}

#[rustfmt::skip]
fn canvas_node(
    ui: &mut Ui<'_>,
    graph: &Graph,
    state: &EditorState,
    node: &Node,
    edits: &mut Edits,
) {
    let [x, y] = screen(node.position, state);
    let zoom = state.zoom;
    let width = node.size[0] * zoom;
    let rows = node.inputs.len().max(node.outputs.len());
    let height = node.size[1].max(66. + rows as f32 * 28.) * zoom;
    let selected = state.selected.contains(&node.id);
    column().absolute(x, y).size(width, height).radius(14.).background(Color::Panel).border(
        if selected { 2. } else { 1. },
        if selected { Color::Accent } else { Color::Border },
    ).elevation(if selected { Elevation::CONTROL } else { Elevation::SUBTLE }).show(ui, |ui| {
        let header = drag_area(format!("Move {}", node.title)).activate_on_click().width_full().height(42. * zoom)
            .padding_x(14.).radius(13.).clip(true).justify(Justify::Center)
            .background(if selected { Color::Selection } else { Color::Control }).show(ui, |ui| {
                text(&node.title).weight(650).font_size((14. * zoom).clamp(11., 18.)).ellipsis(true)
                    .semantic_hidden().show(ui);
            });
        if header.delta != (0., 0.) {
            let [dx, dy] = [header.delta.0 as f32 / zoom, header.delta.1 as f32 / zoom];
            edits.moved = Some((node.id, [dx, dy]));
        }
        if header.clicked {
            edits.selected = Some(node.id);
        }
        for (output, ports) in [(false, &node.inputs), (true, &node.outputs)] {
            for (index, port) in ports.iter().enumerate() {
                ui.keyed(port.id.0, |ui| {
                    let endpoint = Endpoint {
                        node: node.id,
                        port: port.id,
                    };
                    let highlit = if output {
                        state.connecting == Some(endpoint)
                    } else {
                        state.connecting.is_some_and(|from| compatible_input(graph, from, endpoint))
                    };
                    let y = (48. + index as f32 * 28.) * zoom;
                    let x = if output { width - 12. * zoom } else { -6. * zoom };
                    let dir = if output { "Output" } else { "Input" };
                    if button_base(format!("{dir} {}: {}", node.title, port.label)).absolute(x, y)
                        .size(18. * zoom, 18. * zoom).padding(0.).radius(9. * zoom)
                        .background(if highlit { Color::Success } else { Color::Accent }).show_children(ui, |_| {})
                        .clicked()
                    {
                        edits.port = Some((endpoint, output));
                    }
                    let label_x = if output {
                        width - (18. + port.label.len() as f32 * 7.) * zoom
                    } else {
                        18. * zoom
                    };
                    row().absolute(label_x, y - 1.).show(ui, |ui| {
                        text(&port.label).font_size((12. * zoom).clamp(10., 16.)).color(Color::Muted).show(ui);
                    });
                });
            }
        }
    });
}

#[rustfmt::skip]
fn toolbar(ui: &mut Ui<'_>, state: &EditorState) -> Option<Toolbar> {
    row().absolute_right(12., 12.).padding(4.).gap(4.).radius(12.).background(Color::Panel)
        .elevation(Elevation::CONTROL).show(ui, |ui| {
            let mut action = None;
            if button("−").aria_label("Zoom out").ghost().width(32.).padding(0.).font_size(18.).show(ui).clicked() {
                action = Some(Toolbar::Zoom(-0.1));
            }
            row().width(44.).align(Align::Center).show(ui, |ui| {
                text_fmt(format_args!("{:.0}%", state.zoom * 100.)).font_size(12.).show(ui);
            });
            if button("+").aria_label("Zoom in").ghost().width(32.).padding(0.).font_size(18.).show(ui).clicked() {
                action = Some(Toolbar::Zoom(0.1));
            }
            if button("Reset").ghost().show(ui).clicked() {
                action = Some(Toolbar::Reset);
            }
            if button("Delete").ghost().disabled(state.selected.is_empty()).show(ui).clicked() {
                action = Some(Toolbar::Delete);
            }
            action
        }).inner
}

fn apply_edits(edits: Edits, graph: &mut Graph, state: &mut EditorState) -> EditorResponse {
    let mut response = EditorResponse::default();
    if let Some((id, [dx, dy])) = edits.moved
        && let Some(node) = graph.node_mut(id)
    {
        node.position[0] += dx;
        node.position[1] += dy;
        response.graph_changed = true;
    }
    state.pan[0] += edits.pan[0];
    state.pan[1] += edits.pan[1];
    if let Some(selected) = edits.selected {
        response.selection_changed =
            state.selected.len() != 1 || !state.selected.contains(&selected);
        state.selected.clear();
        state.selected.insert(selected);
    }
    if let Some((endpoint, output)) = edits.port {
        if output {
            state.connecting = Some(endpoint);
        } else if let Some(from) = state.connecting.take() {
            match graph.connect(from, endpoint) {
                Ok(edge) => {
                    response.connection_created = Some(edge);
                    response.graph_changed = true;
                }
                Err(error) => response.connection_error = Some(error),
            }
        }
    }
    match edits.toolbar {
        Some(Toolbar::Zoom(delta)) => state.set_zoom(state.zoom + delta),
        Some(Toolbar::Reset) => state.reset_view(),
        Some(Toolbar::Delete) => {
            for id in std::mem::take(&mut state.selected) {
                response.graph_changed |= graph.remove_node(id);
            }
            response.selection_changed = true;
            if state
                .connecting
                .is_some_and(|port| graph.node(port.node).is_none())
            {
                state.connecting = None;
            }
        }
        None => {}
    }
    response
}

#[derive(PartialEq)]
struct Edges(Vec<[[f32; 2]; 4]>);

fn edge_paths(graph: &Graph, state: &EditorState) -> Edges {
    Edges(
        graph
            .edges
            .iter()
            .filter_map(|edge| {
                let from = screen(port_point(graph, edge.from, true)?, state);
                let to = screen(port_point(graph, edge.to, false)?, state);
                let reach = edge_reach(to[0] - from[0], state.zoom);
                Some([from, [from[0] + reach, from[1]], [to[0] - reach, to[1]], to])
            })
            .collect(),
    )
}

fn paint_edges(edges: &Edges, _: CanvasFrame, art: &mut Drawing) -> bool {
    let point = |[x, y]: [f32; 2]| (f64::from(x), f64::from(y));
    let mut paths = BezPath::new();
    for &[from, a, b, to] in &edges.0 {
        paths.move_to(point(from));
        paths.curve_to(point(a), point(b), point(to));
    }
    art.stroke(paths, Color::rgba(100, 116, 139, 199), 2.25);
    false
}
