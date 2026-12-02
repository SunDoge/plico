//! Choose how the host executes full comparisons of immutable source snapshots.

use super::{DiffDocument, source::SourceText};
use std::sync::{Arc, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::ComparisonService;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::ComparisonService;

#[derive(Clone)]
pub(super) struct PendingComparison {
    pub revision: u64,
    completed: Arc<OnceLock<DiffDocument>>,
}

impl PendingComparison {
    pub fn result(&self) -> Option<DiffDocument> {
        self.completed.get().cloned()
    }

    pub fn same_job(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.completed, &other.completed)
    }
}
