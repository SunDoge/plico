//! Command icons and optional check marks share columns independently at each menu level.
//! @name Command icons
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let prefs = cx.state(|| (true, true, false));
    let (mut icons, mut marks, mut pinned) = prefs.get();
    let popup = cx.state(PopoverState::default);
    let mut open = popup.get();
    let last = cx.state(|| "");
    column(cx).gap(10.).align(Align::Center) + |cx| {
        row(cx).gap(12.) + |cx| {
            checkbox(cx, "Icons", &mut icons).changed();
            checkbox(cx, "Marks", &mut marks).changed();
        };
        menu(cx, &mut open, "Actions") + |cx| {
            let save = menu_item(cx, "Save");
            let save = if icons { save.icon(&crate::icons::SAVE).icon_color(Color::Info) } else { save };
            if save.clicked() {
                last.set("Saved");
            }
            if marks && menu_item(cx, "Pinned").checked(pinned).clicked() {
                pinned = !pinned;
            }
            if menu_item(cx, "Duplicate").clicked() {
                last.set("Duplicated");
            }
            let delete = menu_item(cx, "Delete").destructive(true).disabled(pinned);
            let delete = if icons { delete.icon(&crate::icons::TRASH) } else { delete };
            if delete.clicked() {
                last.set("Deleted");
            }
            submenu(cx, "Export", |cx| {
                for format in ["PNG", "SVG"] {
                    if menu_item(cx, format).key(format).clicked() {
                        last.set(format);
                    }
                }
            });
        };
        if !last.get().is_empty() {
            text(cx, last.get());
        }
    };
    prefs.set((icons, marks, pinned));
    popup.set(open);
}
