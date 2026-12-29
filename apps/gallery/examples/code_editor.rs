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

        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().size_full().padding(20.).gap(12.).background(Color::Literal(0x10151e)).show(ui, |ui| {
                control_row(12.).show(ui, |ui| {
                    svg(&gallery::icons::CODE).square(22.).color(Color::Literal(0x89b4fa)).show(ui);
                    text("Code editor").font_size(24.).weight(700).color(Color::Literal(0xe2e8f0)).grow(1.).show(ui);
                    button("Undo").on_click(|| { self.state.undo(); }).show(ui);
                    button("Redo").on_click(|| { self.state.redo(); }).show(ui);
                });
                text("Floem editing core · Parley text · Rust highlighting").color(Color::Literal(0x94a3b8)).show(ui);
                hosted(&self.editor).revision(self.state.revision()).grow(1.).width_full().clip(true).radius(10.)
                    .background(Color::Literal(0x181d27)).show(ui);
                text("Click to edit · Ctrl/Cmd+Z undo · Shift+arrows select · Ctrl/Cmd+C/V clipboard").font_size(12.)
                    .color(Color::Literal(0x94a3b8)).show(ui);
            });
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Demo;
        use plico_renderer::{ClipboardRequest, FrameSource, Modifiers, UiEvent};
        use plico_tree::{TreeTester, widgets::hosted::HostedWidget};

        fn key(key: &str, modifiers: Modifiers) -> UiEvent {
            UiEvent::key_down(key, modifiers)
        }

        #[test]
        fn hosted_editor_routes_platform_input_and_keeps_toolbar_history() {
            let primary = Modifiers::PRIMARY;
            let mut demo = TreeTester::new(Demo::new("Hello"));
            assert!(demo.source.ime_state().is_none());

            // Move sequential focus through Undo and Redo to the editor.
            for _ in 0..3 {
                let response = demo.dispatch_without_frame(key("Tab", Modifiers::empty()));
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
            assert_eq!(ime.input.surrounding_text, "Hello");
            assert!(ime.cursor_area[0] >= area.x0 && ime.cursor_area[1] >= area.y0);

            demo.dispatch_without_frame(key("a", primary));
            let copy = demo.dispatch_without_frame(key("c", primary));
            assert_eq!(
                copy.clipboard,
                Some(ClipboardRequest::Write("Hello".into()))
            );
            let paste = demo.dispatch_without_frame(key("v", primary));
            assert_eq!(paste.clipboard, Some(ClipboardRequest::Read));
            demo.dispatch_without_frame(UiEvent::Paste("你好".into()));
            assert_eq!(demo.view().state.text(), "你好");

            demo.dispatch_event(UiEvent::ime_preedit("せ", None));
            let ime = demo.source.ime_state().unwrap();
            assert!(ime.input.marked_range_utf16.is_some());
            demo.dispatch_without_frame(UiEvent::ime_commit("世界"));
            assert_eq!(demo.view().state.text(), "你好世界");
            assert_eq!(demo.source.ime_query_text(2..4).unwrap().value, "世界");

            demo.dispatch_without_frame(UiEvent::Focus(false));
            assert!(demo.source.ime_state().is_none());
            demo.dispatch_without_frame(UiEvent::Focus(true));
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
        plico_desktop::run_tree_with_services(
            demo,
            WindowOptions::titled("Plico · Code editor", 1000, 700),
            plico_desktop::DesktopServices::interactive().clipboard(),
        )
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    native::run()
}

#[cfg(target_arch = "wasm32")]
fn main() {}
