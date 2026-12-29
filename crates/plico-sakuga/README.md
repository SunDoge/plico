# plico-sakuga

Sakuga motion controls for Plico Tree. Add `plico-sakuga.workspace = true`
to an application in this workspace. External applications should use the
same Plico Git revision for `plico-tree` and `plico-sakuga`.

```rust
use plico_sakuga::{impact_button, slash_checkbox, storm_progress};
use plico_tree::prelude::*;

#[component]
fn export_panel(ui: &mut Ui<'_>, include_text: &mut bool, progress: f64) -> bool {
    let mut start = false;
    column().gap(16.).show(ui, |ui| {
        slash_checkbox("Text", include_text).show(ui);
        start = impact_button("Export", progress > 0. && progress < 1.).show(ui);
        storm_progress("Export progress", progress).show(ui);
    });
    start
}
```

Keep application values in your model and give repeated rows stable keys.
The controls retain animation state at their mount sites, observe reduced
motion and use the host clock. Artwork can extend beyond the control bounds.
Add spacing or clip the parent to contain it.

| Control | Input and response |
| --- | --- |
| `impact_button` | Label and disabled flag. Returns activation. |
| `slash_checkbox`, `splash_switch` | Label and mutable boolean. Return a change. |
| `pop_radio`, `streak_tabs` | Labels and mutable zero-based index. Tabs also take a group label. |
| `speed_slider`, `stars_rating` | Mutable percentage (0–100) or star count (0–5). |
| `dust_input` | Label, mutable string and placeholder. Returns a text change. |
| `storm_progress` | Label and fraction (0–1). The caller drives progress. |
| `speech_tooltip`, `speech_tooltip_for` | Help button or custom trigger with a short hint. Return activation. |
| `StreakToast` | Keep an instance, call `notify(message)`, then mount `show(ui, dismiss_label)` each frame. |

## Optional artwork

The default build uses vector drawing for motion. Only `splash_switch`
needs a WebP sprite sheet. Gallery opts into decorative sound-effect lettering
with `plico-sakuga = { workspace = true, features = ["lettering"] }`.
Cargo unifies this feature among consumers in the same build. The linker
can still discard each unused control’s artwork. Run
`python3 scripts/check-widget-linkage.py` from the workspace root on Linux
to check independent release binaries with and without lettering.

Artwork and motion are adapted from Sakuga VFX revision
`58e1fae697fde98957d4bdad21e9ae8184bed7bf` under the MIT license.
See [Sakuga-VFX-MIT.txt](Sakuga-VFX-MIT.txt).
