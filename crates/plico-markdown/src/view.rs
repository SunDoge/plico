//! Authored blocks and task changes on the retained tree.

use std::{sync::Arc, time::Duration};

use plico::InlineLinkActivation;
use plico_tree::prelude::*;

use super::{
    Block, BlockKind, Stream, Table, TaskChange, ViewOptions, anchor, blocks::FONT, footnotes, link,
};

impl Stream {
    /// Declare the displayed Markdown and advance its reveal clock.

    pub fn show(&mut self, ui: &mut Ui<'_>) -> bool {
        self.show_with_options(ui, ViewOptions::default())
    }

    /// Declare Markdown with application-controlled links, tasks, and anchors.
    /// Returns whether document navigation has taken over the scroll position.

    pub fn show_with_options(&mut self, ui: &mut Ui<'_>, options: ViewOptions<'_, '_>) -> bool {
        let ViewOptions {
            anchor_block,
            links: mut handlers,
            on_task,
            on_open_url,
        } = options;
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
            open_end: (self.is_receiving() || self.is_revealing())
                .then(|| self.document.source().len()),
            body_size: f32::from(FONT),
            body_color: Color::Foreground,
            on_task,
            links: link::Policy::from(&handlers),
            anchor,
            activation: None,
        };
        let source = Arc::downgrade(&self.document.source);
        let copy_label = ui
            .tr("markdown-copy-source", "Copy as Markdown")
            .into_owned();
        column()
            .width_full()
            .gap(14.)
            .copy_selection(copy_label, move |parts, mode| {
                super::copy::payload(source.upgrade()?.as_str(), parts, mode)
            })
            .show(ui, |ui| {
                ui.inline_link_menu(handlers.menu.take());
                if let Some(selection) = ui.take_inline_link_menu_selection()
                    && let Some(handle) = &mut handlers.on_menu_command
                {
                    handle(&selection.destination, &selection.command);
                    ui.request_rebuild();
                }
                let blocks = self.document.blocks();
                view.blocks(ui, blocks);
                if view.source.contains("[^") {
                    view.footnotes(ui, blocks);
                }
                if let Some(preview) = handlers.preview_content {
                    ui.inline_tooltip(preview);
                }
            });
        let scrolled = match view.activation {
            Some(InlineLinkActivation::Destination(destination))
                if let Some(handle) = &mut handlers.on_link =>
            {
                handle(&destination);
                ui.request_rebuild();
                false
            }
            Some(InlineLinkActivation::Destination(destination))
                if link::anchor_destination(&destination) =>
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
            Some(InlineLinkActivation::Destination(destination))
                if link::route_destination(&destination)
                    && let Some(route) = &mut handlers.on_route =>
            {
                route(&destination);
                ui.request_rebuild();
                false
            }
            Some(InlineLinkActivation::Destination(destination)) => {
                if let Some(open) = on_open_url {
                    open(destination);
                } else {
                    ui.open_url(destination);
                }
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

struct DocumentView<'a, 'task> {
    now: Duration,
    reduced: bool,
    source: &'a str,
    open_end: Option<usize>,
    body_size: f32,
    body_color: Color,
    on_task: Option<&'task mut dyn FnMut(TaskChange)>,
    links: link::Policy<'a>,
    anchor: Option<anchor::Target>,
    activation: Option<InlineLinkActivation>,
}

impl DocumentView<'_, '_> {
    fn blocks(&mut self, ui: &mut Ui<'_>, blocks: &[Block]) {
        for block in blocks
            .iter()
            .filter(|block| block.kind != BlockKind::Footnote)
        {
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
                let alert = block.alert.filter(|alert| !alert.marker_only || self.open_end == Some(block.source.end));
                let accent = alert.map_or(Color::Border, |alert| {
                    alert.kind.color(ui.theme().is_dark())
                });
                row().width_full().gap(f32::from(FONT) * 0.85).align(Align::Stretch).show(ui, |ui| {
                    box_().width(3.).shrink(0.).background(accent).show(ui);
                    column().width(0.).grow(1.).gap(f32::from(FONT) * 0.5).show(ui, |ui| {
                        if let Some(alert) = alert {
                            row().gap(f32::from(FONT) * 0.5).align(Align::Center).show(
                                ui,
                                |ui| {
                                    svg(alert.kind.icon()).size(16., 16.).color(accent).show(ui);
                                    text(alert.kind.title()).selectable(false).font_size(f32::from(FONT))
                                        .color(accent).weight(600).opacity(alpha).show(ui);
                                },
                            );
                            if !alert.marker_only {
                                self.blocks(ui, &block.children);
                            }
                        } else {
                            let previous =
                                std::mem::replace(&mut self.body_color, Color::Muted);
                            self.blocks(ui, &block.children);
                            self.body_color = previous;
                        }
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
            BlockKind::Footnote => {}
            BlockKind::Rule => {
                divider().show(ui);
            }
            BlockKind::Table => {
                if let Some(table) = &block.table {
                    let open = self.open_end == Some(block.source.end);
                    self.table(ui, table, open, alpha);
                }
            }
            BlockKind::Code => {
                column().width_full().padding(14.).radius(10.).background(Color::Panel).show(ui, |ui| {
                    self.text(ui, block, self.body_size, 400, alpha);
                });
            }
            BlockKind::Heading(level) => {
                let index = usize::from(level.saturating_sub(1)).min(5);
                let size = (self.body_size * [1.6, 1.35, 1.15, 1., 0.95, 0.9][index]).round();
                self.text(ui, block, size, [700, 650, 600, 600, 600, 600][index], alpha);
            }
            BlockKind::Paragraph => self.text(ui, block, self.body_size, 400, alpha),
        }
    }

    #[rustfmt::skip]
    fn item(&mut self, ui: &mut Ui<'_>, item: &Block, marker: Option<&str>, alpha: f32) {
        let (id, _) = row().width_full().gap(8.).align(Align::Start).aria_list_item().show_id(ui, |ui| {
            if let Some(task) = item.task {
                let mut checked = task.checked;
                let label = item.children.first().map_or("Markdown task", |block| block.text.as_str());
                if checkbox(label, &mut checked).read_only(self.on_task.is_none()).indicator_only().show(ui)
                    .changed()
                    && let Some(on_task) = &mut self.on_task
                {
                    on_task(TaskChange::new(self.source, task));
                    ui.request_rebuild();
                }
            } else {
                text(marker.unwrap_or("•")).selectable(false).color(Color::Muted).opacity(alpha).show(ui);
            }
            column().width(0.).grow(1.).gap(8.).show(ui, |ui| {
                self.blocks(ui, &item.children);
            });
        });
        if self.anchor == Some(item.into()) {
            ui.reveal_in_scroll(id);
        }
    }

    #[rustfmt::skip]
    fn footnotes(&mut self, ui: &mut Ui<'_>, blocks: &[Block]) {
        let notes = footnotes::definitions(blocks);
        if notes.is_empty() {
            return;
        }
        let size = (f32::from(FONT) * 0.875).round();
        self.body_size = size;
        self.body_color = Color::Muted;
        column().width_full().gap(4.).show(ui, |ui| {
            divider().show(ui);
            for (index, note) in notes.into_iter().enumerate() {
                let (id, _) = row().key(note.source.start).width_full().align(Align::Start).show_id(ui, |ui| {
                    column().width(f32::from(FONT) * 1.6).shrink(0.).show(ui, |ui| {
                        text(format!("{}.", index + 1)).selectable(false).color(Color::Muted).font_size(size)
                            .show(ui);
                    });
                    column().width(0.).grow(1.).gap(8.).show(ui, |ui| self.blocks(ui, &note.children));
                });
                if self.anchor == Some(note.into()) {
                    ui.reveal_in_scroll(id);
                }
            }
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
    fn table(&mut self, ui: &mut Ui<'_>, table: &Table, open: bool, alpha: f32) {
        use super::table::{FONT, MAX_CELL, PAD_X, PAD_Y};
        let count = table.alignments.len();
        if count == 0 {
            return;
        }
        let header = ui.theme().blend(Color::Surface, Color::Foreground, 0.04);
        scroll().axis(ScrollAxis::Horizontal).width_full().fit_cross_axis().show(ui, |ui| {
            plico_tree::widgets::intrinsic_table(count, MAX_CELL).retain_column_widths(open).gap(1.)
                .radius(f32::from(FONT) * 0.3).border(1., Color::Border).background(Color::Border).show(ui, |rows| {
                    for table_row in &table.rows {
                        rows.row(table_row.source.start, table_row.header, |row| {
                            for (index, cell) in table_row.cells.iter().enumerate() {
                                let align = table.alignments.get(index).copied().unwrap_or(Align::Start);
                                row.cell(
                                    &cell.text,
                                    Edges {
                                        left: PAD_X,
                                        right: PAD_X,
                                        top: PAD_Y,
                                        bottom: PAD_Y,
                                    },
                                    if table_row.header { header } else { Color::Surface },
                                    |ui| {
                                        self.styled_text(ui, cell, f32::from(FONT),
                                            if table_row.header { 700 } else { 400 }, alpha, align)
                                    },
                                );
                            }
                        });
                    }
                });
        });
    }

    fn text(&mut self, ui: &mut Ui<'_>, block: &Block, size: f32, weight: u16, opacity: f32) {
        self.styled_text(ui, block, size, weight, opacity, Align::Start);
    }

    fn styled_text(
        &mut self,
        ui: &mut Ui<'_>,
        block: &Block,
        size: f32,
        weight: u16,
        opacity: f32,
        align: Align,
    ) {
        let label = text(&block.text)
            .font_size(size)
            .text_align(align)
            .color(self.body_color)
            .weight(weight)
            .opacity(opacity)
            .spans(&block.spans);
        let label = match block.kind {
            BlockKind::Heading(level) => label.aria_heading(level),
            _ => label,
        };
        let links = self.links.active(&block.links);
        if let Some(action) = label.inline_links(&links).show_with_links(ui).1 {
            self.activation = Some(action);
        }
    }
}
