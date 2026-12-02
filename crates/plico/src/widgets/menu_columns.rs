//! MyGO ui/popovermenu.go (2b2ff53d): marks and icons occupy independent columns per panel.
use crate::{Key, Kind, UiContext, WidgetRole, prelude::*};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct MenuColumns {
    pub marks: bool,
    pub icons: bool,
}

pub(super) const COMMAND_ICON: Key = Key::Static("plico.menu.command-icon");

impl MenuColumns {
    pub(crate) fn panel<R>(cx: &mut UiContext, build: impl FnOnce(&mut UiContext) -> R) -> R {
        let state = cx.state(Self::default);
        let previous = std::mem::replace(&mut cx.menu_columns, state.get());
        let start = cx.engine.declared_nodes().len();
        let result = build(cx);
        let mut needed = Self::default();
        // The journal includes retained memo children and nested portals. Only
        // consider the command's own menu level, including rows inside wrappers.
        for &(_, id) in &cx.engine.declared_nodes()[start..] {
            let node = cx.engine.nodes.get(id).unwrap();
            let mark = matches!(
                node.style.role,
                Some(WidgetRole::MenuItemCheckBox | WidgetRole::MenuItemRadio)
            );
            let icon = node.kind == Kind::Column && node.identity.key == COMMAND_ICON;
            if !(mark && !needed.marks || icon && !needed.icons) {
                continue;
            }
            let mut owner = id;
            loop {
                if owner == cx.parent {
                    needed.marks |= mark;
                    needed.icons |= icon;
                    break;
                }
                let ancestor = cx.engine.nodes.get(owner).unwrap();
                if matches!(ancestor.kind, Kind::Overlay | Kind::Dialog)
                    || ancestor.style.layout.display == Display::None
                    || owner == cx.engine.root
                {
                    break;
                }
                owner = ancestor.identity.parent;
            }
            if needed.marks && needed.icons {
                break;
            }
        }
        cx.menu_columns = previous;
        state.set(needed);
        result
    }

    pub(super) fn spacer(cx: &mut UiContext, size: f32) {
        column(cx)
            .width(size)
            .height(size)
            .shrink(0.)
            .semantic_hidden(true)
            .end();
    }
}
