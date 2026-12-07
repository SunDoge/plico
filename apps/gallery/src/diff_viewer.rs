mod retained;

use plico::prelude::*;
use plico_editor::{
    DiffAnnotation, DiffDocument, DiffLayout, DiffSide, DiffState, diff_view_with_annotations,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffViewer {
    diff: DiffState,
    mode: usize,
    note_resolved: bool,
}

impl Default for DiffViewer {
    fn default() -> Self {
        let common: String = (1..=16).map(|i| format!("  check_route({i});\n")).collect();
        let old = format!(
            "fn refresh(config: &Config) {{\n{common}  let response = fetch(config.url);\n  cache.replace(response);\n  println!(\"Updated cache\");\n}}\n",
        );
        let new = format!(
            "fn refresh(config: &Config) {{\n{common}  let timeout = config.timeout;\n  let response = fetch(config.url, timeout)?;\n  cache.replace(response);\n  tracing::info!(\"Cache refreshed\");\n}}",
        );
        let mut diff = DiffState::new(DiffDocument::new(old, new));
        diff.hunk_actions = true;
        diff.line_selection = true;
        Self {
            diff,
            mode: 0,
            note_resolved: false,
        }
    }
}

#[component]
#[rustfmt::skip]
pub fn page(ui: &mut UiContext<'_>, state: &mut DiffViewer) {
    crate::heading(ui, "Diff viewer", "Compare two versions of a source file.");
    row(ui).align(Align::Center).gap(10) + |ui| {
        segmented(ui, &mut state.mode, &["Split", "Unified"]);
        checkbox(ui, "Wrap lines", &mut state.diff.wrap);
        text(ui, "refresh.rs").color(Color::Muted);
        if let Some(range) = state.diff.selected_lines() {
            let side = if range.side == DiffSide::Old { "Old" } else { "New" };
            text!(ui, "{side} lines {}–{}", range.start + 1, range.end + 1).color(Color::Accent);
        }
    };
    state.diff.layout = if state.mode == 0 { DiffLayout::Split } else { DiffLayout::Unified };
    column(ui).width_percent(100.).border(1., Color::Border).radius(8.).clip(true) + |ui| {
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
        let notes = if state.note_resolved { &notes[1..] } else { &notes[..] };
        let mut resolved = false;
        let response =
            diff_view_with_annotations(ui, &mut state.diff, 420., notes, |ui, note| {
                row(ui).width_percent(100.).padding(8).gap(8).wrap(true).align(Align::Center)
                    .background(Color::Panel).radius(6.).children(|ui| {
                    if note.side == DiffSide::New {
                        text(ui, "Review the route checks before changing the timeout.").min_width(0.);
                        resolved |= button(ui).ghost().text("Resolve note").clicked();
                    } else {
                        text(ui, "This route remains unchanged.").color(Color::Muted);
                    }
                });
            });
        state.note_resolved |= resolved;
        if let Some(request) = response.review {
            state.diff.finish_review(request.resolve());
            ui.request_rebuild();
        }
    };
}
