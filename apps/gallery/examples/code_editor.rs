//! Native editor gallery: cargo run -p gallery --example code_editor
#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::{cell::RefCell, rc::Rc};

    use plico_desktop::WindowOptions;
    use plico_editor::{CodeEditor, CodeEditorState};
    use plico_tree::prelude::*;

    struct Demo {
        state: CodeEditorState,
        editor: Rc<RefCell<CodeEditor>>,
    }

    impl Demo {
        fn new(text: &str) -> Self {
            let state = CodeEditorState::new(text);
            let editor = Rc::new(RefCell::new(CodeEditor::new(state.clone())));
            Self { state, editor }
        }
    }

    impl TreeView for Demo {
        fn theme(&self) -> Theme {
            Theme::dark()
        }

        fn show(&mut self, ui: &mut Ui<'_>) {
            column()
                .size_full()
                .padding(20.)
                .gap(12.)
                .background(Color::Literal(0x10151e))
                .show(ui, |ui| {
                    row().gap(12.).align(Align::Center).show(ui, |ui| {
                        svg(&gallery::icons::CODE)
                            .size(22., 22.)
                            .color(Color::Literal(0x89b4fa))
                            .show(ui);
                        text("Code editor")
                            .font_size(24.)
                            .weight(700)
                            .color(Color::Literal(0xe2e8f0))
                            .grow(1.)
                            .show(ui);
                        if button("Undo").show(ui).clicked() {
                            self.state.undo();
                        }
                        if button("Redo").show(ui).clicked() {
                            self.state.redo();
                        }
                    });
                    text("Floem editing core · Parley text · Rust highlighting")
                        .color(Color::Literal(0x94a3b8))
                        .show(ui);
                    hosted(&self.editor)
                        .revision(self.state.revision())
                        .grow(1.)
                        .width_full()
                        .clip(true)
                        .radius(10.)
                        .background(Color::Literal(0x181d27))
                        .show(ui);
                    text("Click to edit · Ctrl/Cmd+Z undo · Shift+arrows select · Ctrl/Cmd+C/V clipboard")
                        .font_size(12.)
                        .color(Color::Literal(0x94a3b8))
                        .show(ui);
                });
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Demo;
        use plico::KeyLocation;
        use plico_renderer::{
            ClipboardRequest, FrameSource, ImeEvent, KeyEvent, KeyPhase, Modifiers, UiEvent,
        };
        use plico_tree::TreeTester;
        use plico_tree::widgets::hosted::HostedWidget;

        fn key(key: &str, modifiers: Modifiers) -> UiEvent {
            UiEvent::Key(KeyEvent {
                phase: KeyPhase::Down,
                key: key.into(),
                key_without_modifiers: key.into(),
                code: String::new(),
                text: None,
                text_with_all_modifiers: None,
                location: KeyLocation::Standard,
                modifiers,
                repeat: false,
                synthetic: false,
            })
        }

        #[test]
        fn hosted_editor_routes_platform_input_and_keeps_toolbar_history() {
            let primary = if cfg!(target_os = "macos") {
                Modifiers::META
            } else {
                Modifiers::CONTROL
            };
            let mut demo = TreeTester::new(Demo::new("Hello"));
            assert!(demo.source.ime_state().is_none());

            // Move sequential focus through Undo and Redo to the editor.
            for _ in 0..3 {
                let response = demo
                    .source
                    .dispatch(&mut demo.text, key("Tab", Modifiers::empty()));
                assert!(response.handled);
            }
            demo.frame();
            let editor = demo
                .source
                .tree
                .find_widget::<HostedWidget<plico_editor::CodeEditor>>(|_| true)
                .unwrap();
            assert_eq!(demo.source.focused(), Some(editor));
            let area = demo.source.tree.rect_of(editor).expect("laid-out widget");
            assert!(area.width() > 600. && area.height() > 350., "{area:?}");
            let ime = demo
                .source
                .ime_state()
                .expect("focused editor exposes IME state");
            assert_eq!(ime.surrounding_text, "Hello");
            assert!(ime.cursor_area[0] >= area.x0 && ime.cursor_area[1] >= area.y0);

            demo.source.dispatch(&mut demo.text, key("a", primary));
            let copy = demo.source.dispatch(&mut demo.text, key("c", primary));
            assert_eq!(
                copy.clipboard,
                Some(ClipboardRequest::Write("Hello".into()))
            );
            let paste = demo.source.dispatch(&mut demo.text, key("v", primary));
            assert_eq!(paste.clipboard, Some(ClipboardRequest::Read));
            demo.source
                .dispatch(&mut demo.text, UiEvent::Paste("你好".into()));
            assert_eq!(demo.view().state.text(), "你好");

            demo.source.dispatch(
                &mut demo.text,
                UiEvent::Ime(ImeEvent::Preedit {
                    text: "せ".into(),
                    cursor: None,
                }),
            );
            demo.frame();
            let ime = demo.source.ime_state().unwrap();
            assert!(ime.marked_range_utf16.is_some());
            demo.source.dispatch(
                &mut demo.text,
                UiEvent::Ime(ImeEvent::Commit("世界".into())),
            );
            assert_eq!(demo.view().state.text(), "你好世界");
            assert_eq!(demo.source.ime_query_text(2..4).unwrap().value, "世界");

            demo.source.dispatch(&mut demo.text, UiEvent::Focus(false));
            assert!(demo.source.ime_state().is_none());
            demo.source.dispatch(&mut demo.text, UiEvent::Focus(true));
            assert!(demo.source.ime_state().is_some());
            demo.click_button("Undo");
            assert!(demo.source.ime_state().is_none());
            assert_eq!(demo.view().state.text(), "你好");
            demo.click_button("Redo");
            assert_eq!(demo.view().state.text(), "你好世界");
        }
    }

    pub fn run() -> Result<(), plico_desktop::DesktopError> {
        let demo = Demo::new(concat!(
            "// A small native editor, backed by Floem.\n",
            "// 中文输入、选区、撤销：试着编辑这里。\n\n",
            "fn main() {\n",
            "    let greeting = \"Hello, Plico!\";\n",
            "    println!(\"{greeting}\");\n",
            "}\n",
        ));
        plico_desktop::run_tree(
            demo,
            WindowOptions::new()
                .title("Plico · Code editor")
                .initial_inner_size(1000, 700),
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    native::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
