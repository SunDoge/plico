use plico::{InputEdit, Modifiers};

// MyGO ui/editor_navigation.go. Shift extends the selection, additional
// modifiers (including Ctrl+Alt from AltGr) do not form a word shortcut.
pub(super) fn shortcut(key: &str, modifiers: Modifiers, mac: bool) -> Option<InputEdit> {
    let expected = if mac {
        Modifiers::ALT
    } else {
        Modifiers::CONTROL
    };
    if modifiers - Modifiers::SHIFT != expected {
        return None;
    }
    match key {
        "ArrowLeft" | "ArrowRight" => Some(InputEdit::MoveWord {
            right: key == "ArrowRight",
            extend: modifiers.shift(),
        }),
        "Backspace" | "Delete" => Some(InputEdit::DeleteWord {
            forward: key == "Delete",
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_on_mac_and_control_elsewhere_route_the_four_word_commands() {
        for (mac, required, other) in [
            (true, Modifiers::ALT, Modifiers::CONTROL),
            (false, Modifiers::CONTROL, Modifiers::ALT),
        ] {
            assert!(matches!(
                shortcut("ArrowLeft", required, mac),
                Some(InputEdit::MoveWord {
                    right: false,
                    extend: false
                })
            ));
            assert!(matches!(
                shortcut("ArrowRight", required | Modifiers::SHIFT, mac),
                Some(InputEdit::MoveWord {
                    right: true,
                    extend: true
                })
            ));
            assert!(matches!(
                shortcut("Backspace", required, mac),
                Some(InputEdit::DeleteWord { forward: false })
            ));
            assert!(matches!(
                shortcut("Delete", required, mac),
                Some(InputEdit::DeleteWord { forward: true })
            ));
            for incorrect in [other, required | other, required | Modifiers::META] {
                assert!(shortcut("ArrowRight", incorrect, mac).is_none());
                assert!(shortcut("Delete", incorrect, mac).is_none());
            }
        }
    }
}
