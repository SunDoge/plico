//! AppKit menu tracking at a point in the owning view, as in MyGO's Darwin host.
use crate::ContextMenuItem;
use crate::effect::MenuShortcut;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, sel,
};
use objc2_app_kit::{
    NSEventModifierFlags, NSMenu, NSMenuItem, NSUserInterfaceLayoutDirection, NSView,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSString};
use raw_window_handle::RawWindowHandle;
use std::cell::Cell;

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<Option<usize>>]
    #[name = "PlicoMenuActionTarget"]
    struct ActionTarget;
    unsafe impl NSObjectProtocol for ActionTarget {}
    impl ActionTarget {
        #[unsafe(method(plicoPick:))]
        fn pick(&self, sender: &NSMenuItem) { self.ivars().set(Some(sender.tag() as usize)); }
    }
);

fn key_equivalent(shortcut: &MenuShortcut) -> Option<(String, NSEventModifierFlags)> {
    let key = shortcut.key.as_deref()?;
    let key = match key {
        "Enter" => '\r',
        "Tab" => '\t',
        "Space" | " " => ' ',
        "Backspace" => '\u{0008}',
        "Escape" => '\u{001b}',
        "Delete" => '\u{f728}',
        "ArrowUp" => '\u{f700}',
        "ArrowDown" => '\u{f701}',
        "ArrowLeft" => '\u{f702}',
        "ArrowRight" => '\u{f703}',
        "Home" => '\u{f729}',
        "End" => '\u{f72b}',
        "PageUp" => '\u{f72c}',
        "PageDown" => '\u{f72d}',
        "Insert" => '\u{f727}',
        "PrintScreen" => '\u{f72e}',
        key if key.chars().count() == 1 => {
            let key = key.chars().next()?;
            if shortcut.shift {
                key.to_ascii_uppercase()
            } else {
                key.to_ascii_lowercase()
            }
        }
        key => {
            let function = key.strip_prefix('F')?.parse::<u32>().ok()?;
            (1..=35)
                .contains(&function)
                .then(|| char::from_u32(0xf704 + function - 1))
                .flatten()?
        }
    };
    let mut modifiers = NSEventModifierFlags::empty();
    modifiers.set(NSEventModifierFlags::Control, shortcut.control);
    modifiers.set(NSEventModifierFlags::Option, shortcut.alt);
    modifiers.set(NSEventModifierFlags::Shift, shortcut.shift);
    modifiers.set(NSEventModifierFlags::Command, shortcut.meta);
    Some((key.to_string(), modifiers))
}

fn build(
    mtm: MainThreadMarker,
    entries: &[ContextMenuItem],
    target: &ActionTarget,
    ids: &mut Vec<String>,
) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    for entry in entries {
        match entry {
            ContextMenuItem::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            ContextMenuItem::Submenu { label, items } => {
                let item = unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(label),
                        None,
                        &NSString::new(),
                    )
                };
                item.setSubmenu(Some(&build(mtm, items, target, ids)));
            }
            entry => {
                let command = entry.as_command().expect("menu command");
                let details = command.details;
                let subtitle = details.and_then(|item| item.subtitle.as_deref());
                let tooltip = details.and_then(|item| item.tooltip.as_deref());
                let shortcut = details
                    .and_then(|item| item.shortcut.as_ref())
                    .and_then(key_equivalent);
                // The target lives throughout synchronous tracking and implements this selector.
                let item = unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(command.label),
                        Some(sel!(plicoPick:)),
                        &NSString::from_str(shortcut.as_ref().map_or("", |(key, _)| key)),
                    )
                };
                unsafe { item.setTarget(Some(target)) };
                if let Some((_, modifiers)) = shortcut {
                    item.setKeyEquivalentModifierMask(modifiers);
                }
                if let Some(subtitle) = subtitle {
                    if item.respondsToSelector(sel!(setSubtitle:)) {
                        item.setSubtitle(Some(&NSString::from_str(subtitle)));
                    } else {
                        item.setTitle(&NSString::from_str(&format!(
                            "{} — {}",
                            command.label, subtitle
                        )));
                    }
                }
                if let Some(tooltip) = tooltip {
                    item.setToolTip(Some(&NSString::from_str(tooltip)));
                }
                item.setTag(ids.len() as isize);
                ids.push(command.id.to_owned());
                item.setEnabled(command.enabled);
                item.setState(isize::from(command.mark.checked()));
            }
        }
    }
    menu
}

pub(super) fn show(
    window: RawWindowHandle,
    items: &[ContextMenuItem],
    x: f64,
    y: f64,
    right_to_left: bool,
) -> Result<Option<String>, String> {
    let mtm = MainThreadMarker::new().ok_or("menu requires AppKit main thread")?;
    let RawWindowHandle::AppKit(handle) = window else {
        return Err("expected an AppKit view".into());
    };
    // The live window owns its view throughout synchronous menu tracking.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let target = ActionTarget::alloc(mtm).set_ivars(Cell::new(None));
    let target: Retained<ActionTarget> = unsafe { msg_send![super(target), init] };
    let mut ids = Vec::new();
    let menu = build(mtm, items, &target, &mut ids);
    let previous_direction = right_to_left.then(|| {
        let previous = view.userInterfaceLayoutDirection();
        let rtl = NSUserInterfaceLayoutDirection::RightToLeft;
        menu.setUserInterfaceLayoutDirection(rtl);
        view.setUserInterfaceLayoutDirection(rtl);
        previous
    });
    let point = NSPoint::new(
        x,
        if view.isFlipped() {
            y
        } else {
            view.bounds().size.height - y
        },
    );
    menu.popUpMenuPositioningItem_atLocation_inView(None, point, Some(view));
    if let Some(direction) = previous_direction {
        view.setUserInterfaceLayoutDirection(direction);
    }
    Ok(target.ivars().get().map(|i| ids.swap_remove(i)))
}

impl super::native::Desktop {
    #[cfg(target_os = "macos")]
    pub(super) fn open_popup(
        &mut self,
        requester: crate::WindowResourceKey,
        id: crate::EffectId,
        menu: &crate::ContextMenuRequest,
    ) {
        let selection = (|| {
            let app = self.apps.get(&menu.window_id).ok_or("missing menu owner")?;
            let handle = self
                .driver
                .raw_handle(menu.window_id)
                .ok_or("missing AppKit surface")?;
            if menu.items.is_empty() {
                return Ok(None);
            }
            let (x, y) = menu
                .position
                .as_ref()
                .map_or((app.pointer_position.x, app.pointer_position.y), |p| {
                    (f64::from(p.x), f64::from(p.y))
                });
            show(handle, &menu.items, x, y, menu.right_to_left)
        })();
        if let Some(app) = self.apps.get_mut(&requester) {
            app.complete_menu(
                id,
                selection
                    .map(crate::EffectResult::ContextMenuSelection)
                    .unwrap_or_else(|message| crate::EffectResult::Error {
                        code: crate::EffectErrorCode::PlatformFailure,
                        message,
                    }),
            );
            self.driver.request_redraw(requester);
        }
    }
}
