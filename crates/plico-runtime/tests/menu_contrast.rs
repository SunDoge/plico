//! MyGO ui/popovermenu.go at 2b2ff53d uses the smaller of 4.5 and the theme's text contrast.
use plico::prelude::*;
use plico_runtime::{HostView, testing::Tester};

struct Menu {
    theme: Theme,
    open: PopoverState,
    ink: Option<Color>,
}

impl HostView for Menu {
    fn theme(&self) -> Theme {
        self.theme
    }

    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        menu(cx, &mut self.open, "Actions").children(|cx| {
            menu_item(cx, "Delete")
                .destructive(true)
                .content(|cx, face| {
                    self.ink = face.highlighted.then_some(face.color);
                    text(cx, "Delete").color(face.color);
                });
        });
    }
}

#[test]
fn destructive_highlight_preserves_legible_ink_with_custom_accents() {
    for (accent, on_accent, danger, expected) in [
        (0xffffff, 0x000000, 0x8b0000, Color::Danger),
        (0x000000, 0xffffff, 0x330000, Color::OnAccent),
        // Both inks are below 4.5, but danger is clearer than the fallback.
        (0xffffff, 0xaaaaaa, 0xcc6666, Color::Danger),
    ] {
        let theme = Theme {
            accent,
            on_accent,
            danger,
            ..Theme::default()
        };
        let mut ui = Tester::new(
            Menu {
                theme,
                open: PopoverState::default(),
                ink: None,
            },
            400,
            300,
        )
        .unwrap();
        ui.click("Actions").unwrap();
        ui.key("Home").unwrap();
        ui.settle().unwrap();
        assert_eq!(ui.view().ink, Some(expected));
    }
}
