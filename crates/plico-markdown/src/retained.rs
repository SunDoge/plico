//! Authored blocks and task changes on the retained tree.

use std::{borrow::Cow, time::Duration};

use plico::InlineLinkActivation;
use plico_tree::prelude::*;

use super::{
    AnchorResolver, Block, BlockKind, Stream, Table, TaskChange, anchor, blocks::FONT, footnotes,
    link::LinkPreview,
};

impl Stream {
    /// Advance the playhead and declare the displayed Markdown blocks. Returns
    /// whether a document link has taken over the scroll position. The preview
    /// callback can override the visible tooltip of a complete link.
    #[track_caller]
    pub fn show_retained(
        &mut self,
        ui: &mut Ui<'_>,
        anchor_block: Option<AnchorResolver<'_>>,
        link_preview: Option<LinkPreview<'_>>,
        mut on_task: impl FnMut(TaskChange),
        mut open_url: impl FnMut(String),
    ) -> bool {
        let now = ui.now();
        self.tick_with_motion_preference(now, ui.display_preferences().reduce_motion);
        let anchor = if let Some(offset) = self.pending_reference.take() {
            footnotes::definitions(self.document.blocks())
                .into_iter()
                .find(|block| block.source.start == offset)
                .map(anchor::Target::from)
        } else {
            self.anchor_target(anchor_block)
        };
        let mut view = DocumentView {
            now,
            reduced: self.reduced_motion || ui.display_preferences().reduce_motion,
            source: self.document.source(),
            on_task: &mut on_task,
            link_preview,
            anchor,
            activation: None,
        };
        column()
            .width_full()
            .gap(14.)
            .selectable(true)
            .show(ui, |ui| {
                view.blocks(ui, self.document.blocks());
            });
        let scrolled = match view.activation {
            Some(InlineLinkActivation::Destination(destination))
                if destination.starts_with('#') =>
            {
                self.reveal_anchor(&destination);
                ui.request_rebuild();
                true
            }
            Some(InlineLinkActivation::DocumentReference(offset)) => {
                self.pending_reference = Some(offset);
                ui.request_rebuild();
                true
            }
            Some(InlineLinkActivation::Destination(destination)) => {
                open_url(destination);
                false
            }
            None => false,
        };
        if self.is_revealing() {
            ui.request_animation_frame();
        }
        scrolled || anchor.is_some()
    }
}

struct DocumentView<'a> {
    now: Duration,
    reduced: bool,
    source: &'a str,
    on_task: &'a mut dyn FnMut(TaskChange),
    link_preview: Option<LinkPreview<'a>>,
    anchor: Option<anchor::Target>,
    activation: Option<InlineLinkActivation>,
}

impl DocumentView<'_> {
    fn blocks(&mut self, ui: &mut Ui<'_>, blocks: &[Block]) {
        for block in blocks {
            let (id, _) = column()
                .key(block.source.start)
                .width_full()
                .show_id(ui, |ui| self.block(ui, block));
            if self.anchor == Some(block.into()) {
                ui.reveal_in_scroll(id);
            }
        }
    }

    #[rustfmt::skip]
    fn block(&mut self, ui: &mut Ui<'_>, block: &Block) {
        let alpha = self.opacity(ui, block);
        match block.kind {
            BlockKind::Quote => {
                let accent = block.alert.map_or(Color::Border, |alert| {
                    alert.kind.color(ui.theme().is_dark())
                });
                row().width_full().gap(12.).align(Align::Stretch).show(ui, |ui| {
                    box_().width(4.).shrink(0.).radius(2.).background(accent).show(ui);
                    column().width(0.).grow(1.).gap(8.).show(ui, |ui| {
                        if let Some(alert) = block.alert {
                            row().gap(8.).align(Align::Center).show(ui, |ui| {
                                svg(alert.kind.icon()).size(16., 16.).color(accent).show(ui);
                                text(alert.kind.title()).color(accent).weight(650).opacity(alpha).show(ui);
                            });
                        }
                        self.blocks(ui, &block.children);
                    });
                });
            }
            BlockKind::List => {
                let list = block.list;
                column().width_full().gap(if list.is_some_and(|list| list.tight) { 4. } else { 10. }).show(ui, |ui| {
                    for (index, item) in block.children.iter().enumerate() {
                        let marker = list.and_then(|list| {
                            list.start.map(|start| {
                                format!(
                                    "{}{}",
                                    start.saturating_add(index as u64),
                                    list.delimiter
                                )
                            })
                        });
                        ui.keyed(item.source.start, |ui| {
                            self.item(ui, item, marker.as_deref(), alpha)
                        });
                    }
                });
            }
            BlockKind::Item => self.item(ui, block, None, alpha),
            BlockKind::Footnote => {
                column().width_full().gap(6.).padding(10.).radius(8.).background(Color::Panel).show(ui, |ui| {
                    if let Some(label) = &block.footnote_label {
                        text_fmt(format_args!("[{label}]")).weight(650).opacity(alpha).show(ui);
                    }
                    self.blocks(ui, &block.children);
                });
            }
            BlockKind::Rule => {
                divider().show(ui);
            }
            BlockKind::Table => {
                if let Some(table) = &block.table {
                    self.table(ui, table, alpha);
                }
            }
            BlockKind::Code => {
                column().width_full().padding(14.).radius(10.).background(Color::Panel).show(ui, |ui| {
                    self.text(ui, block, f32::from(FONT), 400, alpha);
                });
            }
            BlockKind::Heading(level) => {
                let index = usize::from(level.saturating_sub(1)).min(5);
                let size = (f32::from(FONT) * [1.6, 1.35, 1.15, 1., 0.95, 0.9][index]).round();
                self.text(ui, block, size, [700, 650, 600, 600, 600, 600][index], alpha);
            }
            BlockKind::Paragraph => self.text(ui, block, f32::from(FONT), 400, alpha),
        }
    }

    #[rustfmt::skip]
    fn item(&mut self, ui: &mut Ui<'_>, item: &Block, marker: Option<&str>, alpha: f32) {
        row().width_full().gap(8.).align(Align::Start).show(ui, |ui| {
            if let Some(task) = item.task {
                let mut checked = task.checked;
                let label = item.children.first().map_or("Markdown task", |block| block.text.as_str());
                if checkbox(label, &mut checked).indicator_only().show(ui).changed() {
                    (self.on_task)(TaskChange::new(self.source, task));
                    ui.request_rebuild();
                }
            } else {
                text(marker.unwrap_or("•")).color(Color::Muted).opacity(alpha).show(ui);
            }
            column().width(0.).grow(1.).gap(8.).show(ui, |ui| {
                self.blocks(ui, &item.children);
            });
        });
    }

    fn opacity(&self, ui: &mut Ui<'_>, block: &Block) -> f32 {
        if self.reduced {
            return 1.;
        }
        let elapsed = self.now.saturating_sub(block.appeared);
        let fade = Duration::from_millis(160);
        if elapsed >= fade {
            return 1.;
        }
        ui.request_animation_frame();
        elapsed.as_secs_f32() / fade.as_secs_f32()
    }

#[rustfmt::skip]
    fn table(&mut self, ui: &mut Ui<'_>, table: &Table, alpha: f32) {
        let count = table.alignments.len();
        if count == 0 {
            return;
        }
        grid().width_full().grid_columns(std::iter::repeat_n(fr(1.), count)).row_gap(1.).column_gap(1.).padding(1.)
            .radius(8.).background(Color::Border).show(ui, |ui| {
                for (row_index, table_row) in table.rows.iter().enumerate() {
                    for (index, cell) in table_row.cells.iter().enumerate() {
                        let align = table.alignments.get(index).copied().unwrap_or(Align::Start);
                        ui.keyed((row_index, index), |ui| {
                            column().min_width(0.).padding_x(10.).padding_y(6.).align(align)
                                .background(if table_row.header { Color::Panel } else { Color::Surface })
                                .show(ui, |ui| {
                                    self.text(ui, cell, f32::from(FONT), if table_row.header { 700 } else { 400 },
                                        alpha);
                                });
                        });
                    }
                }
            });
    }

    fn text(&mut self, ui: &mut Ui<'_>, block: &Block, size: f32, weight: u16, opacity: f32) {
        let label = text(&block.text)
            .font_size(size)
            .weight(weight)
            .opacity(opacity)
            .spans(&block.spans);
        let label = match block.kind {
            BlockKind::Heading(level) => label.aria_heading(level),
            _ => label,
        };
        let active = |link: &plico::InlineLink| {
            link.can_activate()
                && (link.reference_target().is_some()
                    || !link.is_scoped()
                    || link.url().starts_with('#'))
        };
        let links = if self.link_preview.is_none() && block.links.iter().all(active) {
            Cow::Borrowed(block.links.as_ref())
        } else {
            Cow::Owned(
                block
                    .links
                    .iter()
                    .filter(|link| active(link))
                    .map(|link| {
                        let preview = self
                            .link_preview
                            .filter(|_| !link.url().is_empty())
                            .and_then(|preview| preview(link.url()));
                        match preview {
                            Some(preview) => link.clone().with_tooltip_preview(preview),
                            None => link.clone(),
                        }
                    })
                    .collect(),
            )
        };
        if let Some(action) = label.inline_links(&links).show_with_links(ui).1 {
            self.activation = Some(action);
        }
    }
}
