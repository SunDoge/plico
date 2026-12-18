//! Keep compose state under the seat adapter's control so it can reset on leave.
use super::{KeyEvent, KeyPhase, RawModifiers};
use std::os::unix::ffi::OsStrExt;
use xkbcommon::xkb::{self, compose};

#[derive(Default)]
pub(super) struct KeyboardText {
    keymap: Option<(xkb::Keymap, xkb::State)>,
    compose: Option<compose::State>,
    group: u32,
}

impl KeyboardText {
    pub fn enable_compose(&mut self) {
        let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
            .into_iter()
            .find_map(|name| {
                std::env::var_os(name)
                    .filter(|value| !value.is_empty() && !value.as_bytes().contains(&0))
            })
            .unwrap_or_else(|| "C".into());
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        self.compose =
            compose::Table::new_from_locale(&context, &locale, compose::COMPILE_NO_FLAGS)
                .ok()
                .map(|table| compose::State::new(&table, compose::STATE_NO_FLAGS));
    }

    pub fn update_keymap(&mut self, text: String) {
        self.reset_compose();
        self.keymap = xkb::Keymap::new_from_string(
            &xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            text,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )
        .map(|map| {
            let state = xkb::State::new(&map);
            (map, state)
        });
    }

    pub fn update_modifiers(&mut self, mods: RawModifiers, group: u32) {
        if self.group != group {
            self.reset_compose();
            self.group = group;
        }
        if let Some((_, state)) = &mut self.keymap {
            state.update_mask(mods.depressed, mods.latched, mods.locked, 0, 0, group);
        }
    }

    pub fn keysym_without_modifiers(&self, raw_code: u32) -> Option<xkb::Keysym> {
        self.keymap
            .as_ref()?
            .0
            .key_get_syms_by_level(xkb::Keycode::new(raw_code.saturating_add(8)), self.group, 0)
            .first()
            .copied()
    }

    pub fn repeats(&self, raw_code: u32) -> bool {
        self.keymap
            .as_ref()
            .is_some_and(|(map, _)| map.key_repeats(xkb::Keycode::new(raw_code.saturating_add(8))))
    }

    pub fn repeat_event(&self, raw_code: u32, time: u32) -> Option<KeyEvent> {
        let (_, state) = self.keymap.as_ref()?;
        let code = xkb::Keycode::new(raw_code.saturating_add(8));
        Some(KeyEvent {
            time,
            raw_code,
            keysym: state.key_get_one_sym(code),
            utf8: None,
        })
    }

    pub fn reset_compose(&mut self) {
        if let Some(compose) = &mut self.compose {
            compose.reset();
        }
    }

    pub fn text(
        &mut self,
        event: KeyEvent,
        phase: KeyPhase,
        repeat: bool,
        allow_compose: bool,
    ) -> Option<String> {
        if phase != KeyPhase::Down {
            return None;
        }
        let Some((_, state)) = &self.keymap else {
            return event.utf8;
        };
        let code = xkb::Keycode::new(event.raw_code.saturating_add(8));
        let Some(compose) = &mut self.compose else {
            return Some(state.key_get_utf8(code));
        };
        if !allow_compose {
            compose.reset();
            return Some(state.key_get_utf8(code));
        }
        if !repeat && compose.feed(event.keysym) == compose::FeedResult::Ignored {
            return None;
        }
        match compose.status() {
            compose::Status::Nothing => Some(state.key_get_utf8(code)),
            compose::Status::Composing => None,
            compose::Status::Composed => {
                let text = compose.utf8();
                compose.reset();
                text
            }
            compose::Status::Cancelled => {
                compose.reset();
                None
            }
        }
    }
}
