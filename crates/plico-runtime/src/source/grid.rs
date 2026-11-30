//! Sparse feedback for resolved CSS grid tracks.
use super::{HostView, Source};
impl<V: HostView> Source<V> {
    pub(super) fn refresh_grid_tracks(&mut self) -> bool {
        let mut changed = false;
        for entity in self.engine.grid_track_observers() {
            let tracks = self.adapter.backend_id(entity).and_then(|id| {
                let index = *self.adapter.placed_indices.get(&id)?;
                let placed = &self.adapter.placed[index];
                let taffy::DetailedLayoutInfo::Grid(grid) =
                    self.adapter.tree.detailed_layout_info(id)
                else {
                    return None;
                };
                let x = placed.content_origin[0] - placed.rect[0];
                let y = placed.content_origin[1] - placed.rect[1];
                Some(plico::ResolvedGridTracks {
                    columns: grid
                        .columns
                        .positions
                        .iter()
                        .map(|p| [p.start, p.end])
                        .collect(),
                    rows: grid
                        .rows
                        .positions
                        .iter()
                        .map(|p| [p.start, p.end])
                        .collect(),
                    scroll_offset: placed.scroll.offset,
                    content_box: [x, y, x + placed.content_size[0], y + placed.content_size[1]],
                    border_box_size: [
                        placed.rect[2] - placed.rect[0],
                        placed.rect[3] - placed.rect[1],
                    ],
                })
            });
            changed |= self.engine.set_resolved_grid_tracks(entity, tracks);
        }
        changed
    }
}
