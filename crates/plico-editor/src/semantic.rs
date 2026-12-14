//! Revision-checked UTF-8 ranges, following MyGO ui/editor/semantic.go @492277acc.
use crate::CodeEditorState;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticToken {
    pub range: Range<usize>,
    pub color: [u8; 4],
}

impl CodeEditorState {
    /// Publish a complete, non-overlapping set of byte ranges. Stale and invalid
    /// batches leave the previous highlighting intact.
    pub fn set_semantic_tokens(&self, revision: u64, mut tokens: Vec<SemanticToken>) -> bool {
        tokens.sort_unstable_by_key(|t| t.range.start);
        let mut d = self.0.lock().unwrap();
        if d.revision != revision
            || tokens.iter().any(|t| {
                t.range.is_empty() || !d.boundary(t.range.start) || !d.boundary(t.range.end)
            })
            || tokens.windows(2).any(|p| p[0].range.end > p[1].range.start)
        {
            return false;
        }
        if d.semantic != tokens {
            d.semantic = tokens;
            d.generation += 1;
        }
        true
    }
}
