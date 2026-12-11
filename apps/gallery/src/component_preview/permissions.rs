//! Inspect system permissions and open their native settings.
//! @family Platform

use plico_tree::prelude::*;

pub(super) fn preview(ui: &mut Ui<'_>) {
    #[cfg(target_arch = "wasm32")]
    text("System permissions are available in the desktop Gallery.").show(ui);

    #[cfg(not(target_arch = "wasm32"))]
    plico_permissionflow::ui::system_permissions(ui);
}
