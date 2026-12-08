//! Aspect-based masonry for the Stillroom catalog.
use super::*;
use plico::MasonryLayout;
use plico_tree::NodeId;

const GUTTER: f32 = 20.;
const GAP: f32 = 13.;

impl Library {
    #[rustfmt::skip]
    pub(super) fn stillroom_wall(&mut self, ui: &mut Ui<'_>, width: f32) {
        let columns = if width >= 1120. {
            4
        } else if width >= 720. { 3 } else { 2 };
        let card_width =
            ((width - 2. * GUTTER - (columns - 1) as f32 * GAP) / columns as f32).max(1.);
        let mut masonry =
            MasonryLayout::new(columns.try_into().expect("positive column count"), GAP);
        let mut stacks = vec![Vec::new(); columns];
        let viewport = scroll().width_full().height(0.).grow(1.).padding(GUTTER).gap(GAP);
        let viewport = if std::mem::take(&mut self.stillroom.restore_wall_offset) {
            viewport.scroll_to(self.stillroom.wall_offset)
        } else {
            viewport
        };
        for asset in self.filtered() {
            let (w, h) = asset.dimensions;
            let height = (card_width * h as f32 / w.max(1) as f32).clamp(card_width * 0.45, card_width * 1.45);
            let slot = masonry.push(height);
            stacks[slot.column].push((asset, height));
        }
        let mut open = None;
        let (offset, ()) = viewport.show_with_offset(ui, |ui| {
            if stacks.iter().all(Vec::is_empty) {
                text("No matching assets").font_size(18.).weight(650).color(MUTED).show(ui);
            }
            row().width_full().align(Align::Start).gap(GAP).show(ui, |ui| {
                for (column_index, stack) in stacks.into_iter().enumerate() {
                    column().key(column_index).width(card_width).shrink(0.).gap(GAP).show(ui, |ui| {
                        for (asset, height) in stack {
                            let shared = (self.stillroom.returning == Some(asset.id))
                                .then_some(&self.stillroom.picture);
                            let (node, clicked) = wall_tile(ui, asset, height, shared);
                            if clicked {
                                let (w, h) = asset.poster_dimensions;
                                open = Some((
                                    asset.id,
                                    asset.kind,
                                    node,
                                    [w as f32, h as f32],
                                ));
                            }
                        }
                    });
                }
            });
        });
        if let Some((id, kind, node, dimensions)) = open {
            self.stillroom.wall_offset = offset;
            self.select(id);
            if kind == Kind::Photo {
                self.stillroom.picture.start_from(ui, node, dimensions, TILE_FLIGHT);
            }
            ui.request_rebuild();
        }
    }
}

#[rustfmt::skip]
fn wall_tile(
    ui: &mut Ui<'_>,
    asset: &Asset,
    height: f32,
    shared: Option<&SharedImage>,
) -> (NodeId, bool) {
    let result = button_base(asset.title.as_str()).key(asset.id).width_full().height(height).shrink(0.).radius(RADIUS)
        .clip(shared.is_none()).background(SURFACE).border(1., LINE).show_children(ui, |ui| {
            column().size_full().show(ui, |ui| {
                let art = image(if shared.is_some() { &asset.poster } else { &asset.wall_preview }).width_full()
                    .height(0.).grow(1.).cover(true);
                let art = if let Some(shared) = shared { art.shared_element(shared).radius(RADIUS) } else { art };
                let node = art.show_id(ui);
                row().width_full().height(34.).shrink(0.).padding_x(10.).align(Align::Center).gap(6.)
                    .show(ui, |ui| {
                        text(asset.title.as_str()).font_size(13.).weight(600).color(TEXT).grow(1.).ellipsis(true)
                            .show(ui);
                        if asset.kind == Kind::Video {
                            icon(&PLAY).size(12., 12.).color(MUTED).show(ui);
                            text(time_label(asset.duration)).font_size(11.).color(MUTED).show(ui);
                        } else {
                            text(asset.format.as_str()).font_size(11.).color(MUTED).show(ui);
                        }
                    });
                node
            }).inner
        });
    (result.inner, result.response.clicked())
}
