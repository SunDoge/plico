//! Native editable comparison: cargo run -p gallery --example diff_editor.
#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), plico_desktop::DesktopError> {
    use plico::prelude::*;
    use plico_desktop::{HostView, SurfaceSource, WindowOptions};
    use plico_editor::{CodeEditorState, DiffLayout, DiffState, diff_view};

    struct Demo {
        diff: DiffState,
        layout: usize,
    }

    impl HostView for Demo {
        #[component]
        fn show(&mut self, cx: &mut UiContext<'_>) {
            let height = (cx.viewport_size()[1] - 135.).max(120.);
            column(cx).padding(16).gap(12).children(|cx| {
                row(cx).gap(10).align(Align::Center).children(|cx| {
                    segmented(cx, &mut self.layout, &["Split", "Unified"]);
                    checkbox(cx, "Wrap lines", &mut self.diff.wrap);
                });
                self.diff.layout = if self.layout == 0 {
                    DiffLayout::Split
                } else {
                    DiffLayout::Unified
                };
                if let Some(request) = diff_view(cx, &mut self.diff, height).review {
                    self.diff.finish_review(request.resolve());
                    cx.request_rebuild();
                }
            });
        }
    }

    let old = "fn refresh() {\n    let timeout = 500;\n    let retries = 2;\n    send(timeout, retries);\n}\n";
    let new = "fn refresh() {\n    let timeout = 750;\n    let retries = 4;\n    send(timeout, retries);\n}\n";
    let slot = "inline-diff-editor";
    let mut diff = DiffState::from_editor(old, CodeEditorState::new(new));
    diff.hunk_actions = true;
    diff.line_selection = true;
    let editor = diff.inline_editor(slot).expect("linked editor");
    let source = SurfaceSource::new(Demo { diff, layout: 0 }, editor, slot);
    plico_desktop::run_source(
        source,
        WindowOptions::new()
            .title("Plico · Editable diff")
            .initial_inner_size(1000, 600),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {}
