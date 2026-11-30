//! Overflow follows MyGO ui/toolbar.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Capabilities, Engine, Entity, Key, WidgetRole, prelude::*};

struct Item {
    target: Entity,
    label: String,
    checked: Option<bool>,
    disabled: bool,
}

fn collect(engine: &Engine, target: Entity, items: &mut Vec<Item>) {
    let Some(node) = engine.node(target) else {
        return;
    };
    if node.style.layout.display == Display::None {
        return;
    }
    if node.kind.capabilities().contains(Capabilities::ACTIVATE) {
        items.push(Item {
            target,
            label: engine
                .accessible_name(target)
                .map_or_else(String::new, |s| s.into_owned()),
            checked: (matches!(node.kind, crate::Kind::Checkbox | crate::Kind::Switch)
                || matches!(
                    node.style.role,
                    Some(
                        WidgetRole::ToggleButton
                            | WidgetRole::RadioButton
                            | WidgetRole::CheckBox
                            | WidgetRole::Switch
                    )
                ))
            .then_some(node.style.selected.unwrap_or(node.style.checked)),
            disabled: node.style.disabled,
        });
    } else {
        for &child in node.children {
            collect(engine, child, items);
        }
    }
}

pub(crate) fn toolbar_overflow(cx: &mut UiContext<'_>, direction: Direction) {
    let state = cx.state(PopoverState::default);
    let mut open = state.get();
    let overflow = cx.engine.toolbar_overflow(cx.parent);
    if overflow.is_empty() {
        open.close();
    }
    let mut groups = Vec::new();
    if open.is_open() {
        for &child in overflow {
            let mut items = Vec::new();
            collect(cx.engine, child, &mut items);
            if !items.is_empty() {
                groups.push(items);
            }
        }
    }
    let chevrons = if direction == Direction::Rtl {
        &crate::icons::CHEVRONS_LEFT
    } else {
        &crate::icons::CHEVRONS_RIGHT
    };
    let label = cx.tr("plico.toolbar.more", "More");
    let mut target = None;
    menu(cx, &mut open, label)
        .set_key(Engine::TOOLBAR_MORE_KEY)
        .ghost_trigger()
        .trigger_icon(chevrons, true)
        .children(|cx| {
            let mut previous_group = false;
            for (index, items) in groups.into_iter().enumerate() {
                let group = items.len() > 1;
                if index != 0 && (group || previous_group) {
                    cx.keyed(index as u64, separator);
                }
                previous_group = group;
                for item in items {
                    let command = menu_item(cx, item.label)
                        .set_key(Key::Number(item.target.raw()))
                        .disabled(item.disabled);
                    let command = if let Some(on) = item.checked {
                        command.checked(on)
                    } else {
                        command
                    };
                    if command.clicked() {
                        target = Some(item.target);
                    }
                }
            }
        });
    state.set(open);
    if let Some(entity) = target {
        cx.engine.defer_click(entity);
    }
}
