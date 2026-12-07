mod retained;

use plico_editor::{DiffDocument, DiffState};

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
