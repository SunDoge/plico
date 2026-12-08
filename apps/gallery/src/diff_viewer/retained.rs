use plico_editor::{DiffAnnotation, DiffLayout, DiffSide, retained_diff};
use plico_tree::prelude::*;

use super::DiffViewer;

impl DiffViewer {
    #[rustfmt::skip]
    pub fn show_retained(&mut self, ui: &mut Ui<'_>) {
        text("Diff viewer").font_size(28.).weight(750).show(ui);
        text("Compare two versions of a source file.").color(Color::Muted).show(ui);
        row().align(Align::Center).gap(10.).wrap(true).show(ui, |ui| {
            segmented(&mut self.mode, &["Split", "Unified"]).show(ui);
            checkbox("Wrap lines", &mut self.diff.wrap).show(ui);
            text("refresh.rs").color(Color::Muted).show(ui);
            if let Some(range) = self.diff.selected_lines() {
                let side = if range.side == DiffSide::Old { "Old" } else { "New" };
                text(format!(
                    "{side} lines {}–{}",
                    range.start + 1,
                    range.end + 1
                )).color(Color::Accent).show(ui);
            }
        });
        self.diff.layout = if self.mode == 0 { DiffLayout::Split } else { DiffLayout::Unified };
        column().width_full().border(1., Color::Border).radius(8.).clip(true).show(ui, |ui| {
            let notes = [
                DiffAnnotation {
                    side: DiffSide::New,
                    line: 16,
                    key: "review".into(),
                },
                DiffAnnotation {
                    side: DiffSide::Old,
                    line: 4,
                    key: "folded-context".into(),
                },
            ];
            let notes = if self.note_resolved { &notes[1..] } else { &notes[..] };
            let response = retained_diff::diff_view_with_annotations(
                ui,
                &mut self.diff,
                420.,
                notes,
                |ui, note| {
                    row().width_full().padding(8.).gap(8.).wrap(true).align(Align::Center).background(Color::Panel)
                        .radius(6.).show(ui, |ui| {
                            if note.side == DiffSide::New {
                                text("Review the route checks before changing the timeout.").show(ui);
                                if button("Resolve note").ghost().show(ui).clicked() {
                                    self.note_resolved = true;
                                    ui.request_rebuild();
                                }
                            } else {
                                text("This route remains unchanged.").color(Color::Muted).show(ui);
                            }
                        });
                },
            );
            if let Some(request) = response.review {
                self.diff.finish_review(request.resolve());
                ui.request_rebuild();
            }
        });
    }
}
