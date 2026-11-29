//! Report post-layout geometry only for nodes that requested their box model.
use super::{HostView, Source};
impl<V: HostView> Source<V> {
    pub(super) fn refresh_box_models(&mut self) -> bool {
        let mut changed = false;
        for entity in self.engine.box_model_observers() {
            let model = self.adapter.backend_id(entity).and_then(|id| {
                let placed = &self.adapter.placed[*self.adapter.placed_indices.get(&id)?];
                let layout = self.adapter.tree.layout(id).ok()?;
                let sides = |r: taffy::Rect<f32>| [r.top, r.right, r.bottom, r.left];
                Some(plico::ResolvedBoxModel {
                    position: [layout.location.x, layout.location.y],
                    border_size: [layout.size.width, layout.size.height],
                    content_size: placed.content_size,
                    scroll: placed.scroll.scrollable.iter().any(|&axis| axis).then(|| {
                        let port = placed.scroll.port;
                        (
                            placed.scroll.offset,
                            [
                                port[2] - port[0] + placed.scroll.range[0],
                                port[3] - port[1] + placed.scroll.range[1],
                            ],
                        )
                    }),
                    padding: sides(layout.padding),
                    margin: sides(layout.margin),
                    border: sides(layout.border),
                })
            });
            changed |= self.engine.set_resolved_box_model(entity, model);
        }
        changed
    }
}
