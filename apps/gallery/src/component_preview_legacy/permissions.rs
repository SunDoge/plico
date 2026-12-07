//! Inspect system permissions and open their native settings.
//! @family Platform

use plico::prelude::*;

pub(super) fn preview(cx: &mut UiContext) {
    #[cfg(not(target_arch = "wasm32"))]
    plico_permissionflow::ui::system_permissions(cx);
    #[cfg(target_arch = "wasm32")]
    text(
        cx,
        "System permissions are available in the desktop Gallery.",
    );
}
