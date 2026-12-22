use super::*;

#[tyle::export]
pub fn press_at(x: f64, y: f64) {
    dispatch(Command::PointerDown { x, y }).unwrap();
}

#[tyle::export]
pub fn release_at(x: f64, y: f64) {
    dispatch(Command::PointerUp { x, y }).unwrap();
}

#[tyle::export]
pub fn key_down(name: String, shift: bool, repeat: bool) {
    let mut event = plico::KeyEvent::logical(
        plico::KeyPhase::Down,
        &name,
        if shift {
            plico::Modifiers::SHIFT
        } else {
            plico::Modifiers::empty()
        },
    );
    event.repeat = repeat;
    dispatch(Command::KeyEvent { event }).unwrap();
}

#[tyle::export]
pub fn key_up(name: String) {
    dispatch(Command::KeyEvent {
        event: plico::KeyEvent::logical(plico::KeyPhase::Up, &name, plico::Modifiers::empty()),
    })
    .unwrap();
}

pub(super) fn dispatch(command: Command) -> Result<(), plico_renderer::testing::Error> {
    dispatch_modified(command, plico::Modifiers::empty())
}
fn dispatch_modified(
    command: Command,
    flags: plico::Modifiers,
) -> Result<(), plico_renderer::testing::Error> {
    UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().expect("mount before input");
        CLIPBOARD.with_borrow_mut(|clipboard| {
            clipboard.dispatch(&mut t.source, &mut t.text, &command, flags)
        })?;
        t.frame();
        if matches!(t.view(), Fixture::Gallery(_)) {
            menu::drain_effects(t);
        }
        Ok(())
    })
}

#[tyle::export]
pub fn click_at(x: f64, y: f64) {
    dispatch(Command::PointerMove { x, y }).unwrap();
    press_at(x, y);
    release_at(x, y);
}

#[tyle::export]
pub fn drag(x: f64, y: f64, to_x: f64, to_y: f64) {
    move_pointer(x, y);
    press_at(x, y);
    move_pointer(to_x, to_y);
    release_at(to_x, to_y);
}

#[tyle::export]
pub fn key(name: String) {
    send_key(name, plico::Modifiers::empty());
}

#[tyle::export]
pub fn primary_key(name: String) {
    send_key(name, plico::Modifiers::PRIMARY);
}

#[tyle::export]
pub fn shift_key(name: String) {
    send_key(name, plico::Modifiers::SHIFT);
}

fn send_key(name: String, modifiers: plico::Modifiers) {
    for phase in [plico::KeyPhase::Down, plico::KeyPhase::Up] {
        dispatch(Command::KeyEvent {
            event: plico::KeyEvent::logical(phase, &name, modifiers),
        })
        .unwrap();
    }
}

#[tyle::export]
pub fn set_value(label: String, value: f64) -> bool {
    dispatch(Command::SetValue { label, value }).is_ok()
}

#[tyle::export]
pub fn focus(role: String, label: String) {
    dispatch(Command::Focus {
        role,
        label,
        occurrence: None,
    })
    .unwrap();
}

#[tyle::export]
pub fn click(role: String, label: String) {
    dispatch(Command::PointerClick {
        role,
        label,
        occurrence: None,
    })
    .unwrap();
}

#[tyle::export]
pub fn type_text(text: String) {
    dispatch(Command::Text { text }).unwrap();
}

#[tyle::export]
pub fn move_pointer(x: f64, y: f64) {
    dispatch(Command::PointerMove { x, y }).unwrap();
}

#[tyle::export]
pub fn pointer_cursor() -> String {
    UI.with_borrow(|ui| format!("{:?}", ui.as_ref().unwrap().source.pointer_cursor()))
}

#[tyle::export]
pub fn control_key(name: String) {
    send_key(name, plico::Modifiers::CONTROL);
}

#[tyle::export]
pub fn set_expanded(label: String, expanded: bool) {
    dispatch(Command::SetExpanded { label, expanded }).unwrap();
}

#[tyle::export]
pub fn click_nth(role: String, label: String, index: u32) {
    dispatch(Command::PointerClick {
        role,
        label,
        occurrence: Some(index as usize),
    })
    .unwrap();
}

#[tyle::export]
pub fn semantic_click_nth(role: String, label: String, index: u32) {
    dispatch(Command::Click {
        role,
        label,
        occurrence: Some(index as usize),
    })
    .unwrap();
}

#[tyle::export]
pub fn semantic_click_rejected(role: String, label: String) -> bool {
    matches!(
        dispatch(Command::Click {
            role,
            label,
            occurrence: None
        }),
        Err(plico_renderer::testing::Error::Rejected { .. })
    )
}

#[tyle::export]
pub fn set_safe_area(top: f64, right: f64, bottom: f64, left: f64) {
    UI.with_borrow_mut(|ui| {
        ui.as_mut().unwrap().set_safe_area(plico::Edges {
            top: top as f32,
            right: right as f32,
            bottom: bottom as f32,
            left: left as f32,
        })
    });
}

#[tyle::export]
pub fn try_click(role: String, label: String) -> bool {
    dispatch(Command::PointerClick {
        role,
        label,
        occurrence: None,
    })
    .is_ok()
}

#[tyle::export]
pub fn motion_pending(id: String) -> bool {
    UI.with_borrow(|ui| {
        let tree = &ui.as_ref().unwrap().source.tree;
        tree.target_motion_pending(id.parse().expect("numeric semantic node ID"))
    })
}

#[tyle::export]
pub fn modified_key(name: String, keys: Vec<String>) {
    send_key(name, modifiers(keys));
}
#[tyle::export]
pub fn modified_click(role: String, label: String, keys: Vec<String>) {
    dispatch_modified(
        Command::PointerClick {
            role,
            label,
            occurrence: None,
        },
        modifiers(keys),
    )
    .unwrap();
}
#[tyle::export]
pub fn modified_click_at(x: f64, y: f64, keys: Vec<String>) {
    let flags = modifiers(keys);
    for cmd in [
        Command::PointerMove { x, y },
        Command::PointerDown { x, y },
        Command::PointerUp { x, y },
    ] {
        dispatch_modified(cmd, flags).unwrap();
    }
}
fn modifiers(keys: Vec<String>) -> plico::Modifiers {
    use plico::Modifiers;
    let mut flags = Modifiers::empty();
    for modifier in keys {
        flags |= match modifier.as_str() {
            "shift" => Modifiers::SHIFT,
            "alt" => Modifiers::ALT,
            "control" => Modifiers::CONTROL,
            "meta" => Modifiers::META,
            "primary" => Modifiers::PRIMARY,
            _ => panic!("unknown key modifier: {modifier}"),
        };
    }
    flags
}
