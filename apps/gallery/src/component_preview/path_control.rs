//! Select a folder in a document path.
//! @family Navigation

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    super::support::paths::location(ui, false);
}
