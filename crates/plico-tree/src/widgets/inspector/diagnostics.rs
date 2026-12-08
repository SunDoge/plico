use crate::tree::TreeInner;
use crate::widgets::{column, text};
use crate::{Color, NodeId, Ui};

#[derive(Default)]
struct Counts {
    mounted: usize,
    cached_paint: usize,
    invalid_bounds: usize,
}

fn counts(tree: &TreeInner, id: NodeId, result: &mut Counts) {
    let Some(pod) = tree.get_pod(id) else {
        return;
    };
    result.mounted += 1;
    result.cached_paint += usize::from(pod.cached_scene.is_some());
    if pod.last_constraints.is_some() && !pod.layout_hidden {
        let rect = pod.world_rect;
        result.invalid_bounds +=
            usize::from(!rect.is_finite() || rect.x1 < rect.x0 || rect.y1 < rect.y0);
    }
    for &(_, child) in &pod.children {
        counts(tree, child, result);
    }
}

pub(super) fn performance(ui: &mut Ui<'_>, root: NodeId) {
    let mut result = Counts::default();
    counts(ui.tree, root, &mut result);
    column().gap(6.).padding(4.).show(ui, |ui| {
        text("Content subtree").weight(600).show(ui);
        text("Mounted nodes").color(Color::Muted).show(ui);
        text(result.mounted.to_string()).show(ui);
        text("Cached paint fragments").color(Color::Muted).show(ui);
        text(result.cached_paint.to_string()).show(ui);
    });
}

pub(super) fn issues(ui: &mut Ui<'_>, root: NodeId) {
    let mut result = Counts::default();
    counts(ui.tree, root, &mut result);
    if result.invalid_bounds == 0 {
        text("No invalid layout bounds.")
            .color(Color::Muted)
            .show(ui);
    } else {
        text(format!("Invalid layout bounds · {}", result.invalid_bounds))
            .color(Color::Danger)
            .show(ui);
    }
}

pub(super) fn selection(ui: &mut Ui<'_>, target: NodeId, name: &str) {
    let rect = ui.rect_of(target);
    column()
        .width_full()
        .gap(4.)
        .padding(8.)
        .background(Color::ControlHover)
        .show(ui, |ui| {
            text(name).weight(600).ellipsis(true).show(ui);
            if let Some(rect) = rect {
                text(format!(
                    "x {:.1}  y {:.1}   {:.1} × {:.1} DIP",
                    rect.x0,
                    rect.y0,
                    rect.width(),
                    rect.height()
                ))
                .font_size(12.)
                .color(Color::Muted)
                .show(ui);
            }
        });
}
