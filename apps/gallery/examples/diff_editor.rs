//! Native editable comparison: cargo run -p gallery --example diff_editor.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    use plico_desktop::WindowOptions;
    use plico_editor::{
        CodeEditorState, DiffLayout, DiffState,
        retained_diff::{InlineEditor, editable_diff_view, inline_editor},
    };
    use plico_tree::prelude::*;

    struct Demo {
        diff: DiffState,
        editor: InlineEditor,
        layout: usize,
    }

    impl TreeView for Demo {
        #[rustfmt::skip]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let height = (ui.viewport_size()[1] - 135.).max(120.);
            column().width_full().padding(16.).gap(12.).show(ui, |ui| {
                row().gap(10.).align(Align::Center).show(ui, |ui| {
                    segmented(&mut self.layout, &["Split", "Unified"]).show(ui);
                    checkbox("Wrap lines", &mut self.diff.wrap).show(ui);
                });
                self.diff.layout = if self.layout == 0 { DiffLayout::Split } else { DiffLayout::Unified };
                if let Some(request) =
                    editable_diff_view(ui, &mut self.diff, &self.editor, height).review
                {
                    self.diff.finish_review(request.resolve());
                    ui.request_rebuild();
                }
            });
        }
    }

    let old = "fn refresh() {\n    let timeout = 500;\n    let retries = 2;\n    send(timeout, retries);\n}\n";
    let new = "fn refresh() {\n    let timeout = 750;\n    let retries = 4;\n    send(timeout, retries);\n}\n";
    let mut diff = DiffState::from_editor(old, CodeEditorState::new(new));
    diff.hunk_actions = true;
    diff.line_selection = true;
    let editor = inline_editor(&mut diff).expect("linked editor");
    let source = TreeSource::with_clock(
        Demo {
            diff,
            editor,
            layout: 0,
        },
        plico::SystemClock::default(),
    );
    plico_desktop::DesktopServices::interactive()
        .clipboard()
        .run_source(
            source,
            WindowOptions::new()
                .title("Plico · Editable diff")
                .initial_inner_size(1000, 600),
        )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
