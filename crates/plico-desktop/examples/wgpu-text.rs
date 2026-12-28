//! System-text window acceptance fixture, without shader or application-font requirements.
//! Run with --no-default-features --features wgpu --example wgpu-text.
use plico_desktop::WindowOptions;
use plico_tree::prelude::*;

#[derive(Default)]
struct TextFixture {
    input: String,
    large: bool,
    revision: u32,
}

impl TreeView for TextFixture {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().size_full().padding(20.).gap(12.).background(Color::Surface).show(ui, |ui| {
            text("System text / wgpu").font_size(26.).weight(600).show(ui);
            text("Scroll / resize / edit / move between displays.").font_size(14.).color(Color::Muted).show(ui);
            control_row(12.).show(ui, |ui| {
                button(if self.large { "Normal type" } else { "Large type" }).toggle_on_click(&mut self.large)
                    .show(ui);
                button("Update one row").primary().on_click(|| self.revision += 1).show(ui);
            });
            text_input("Native editing", &mut self.input).width_full()
                .placeholder("Type / paste / select: Latin, 中文, 日本語, العربية").show(ui);
            text("System fonts: Latin / Chinese / Japanese / Arabic / Hebrew.").font_size(13.).color(Color::Muted)
                .show(ui);
            scroll().width_full().flex_height().gap(8.).padding(12.).background(Color::Panel)
                .radius(8.).show(ui, |ui| {
                    for index in 0..120 {
                        column().key(index).width_full().gap(3.).padding(8.).border(1., Color::Border).radius(4.)
                            .shrink(0.).show(ui, |ui| {
                                let size = if self.large { 22. } else { 14. };
                                text(match index % 4 {
                                    0 => "Hamburgefontsiv · ffi fl · 0123456789 · café",
                                    1 => "中文笔画与标点：横竖撇捺，测试文字。",
                                    2 => "日本語の表示・ひらがな・カタカナ・漢字",
                                    _ => "مرحبا بالعالم — שלום עולם",
                                }).font_size(size).weight(if index % 3 == 0 { 500 } else { 400 }).show(ui);
                                let revision = if index == 2 { self.revision } else { 0 };
                                fmt!("Row {index} / revision {revision}").font_size(12.).color(Color::Muted)
                                    .show(ui);
                            });
                    }
                });
        });
    }
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();
    plico_desktop::run_tree(
        TextFixture::default(),
        WindowOptions::titled("Plico — native text acceptance", 780, 680).min_inner_size(540, 400),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico_renderer::{SemanticRole, UiEvent};
    use plico_tree::{Size, TreeTester};

    #[test]
    fn applies_ime_input_and_preserves_unchanged_rows_during_updates() {
        let mut tester = TreeTester::with_viewport(TextFixture::default(), (780., 680.));
        let samples = ["Row 1 / revision 0", "Row 2 / revision 0"];
        let unchanged = tester.find(samples[0]).unwrap();
        let modified = tester.find(samples[1]).unwrap();

        tester.focus_input("Native editing");
        tester.dispatch_without_frame(UiEvent::ime_preedit("に", None));
        assert!(tester.view().input.is_empty());
        tester.dispatch_event(UiEvent::ime_commit("日本語"));
        let snapshot = tester.semantics();
        let input = snapshot
            .node_by_role(SemanticRole::TextInput, "Native editing", None)
            .unwrap();
        assert_eq!(input.value.as_deref(), Some("日本語"));

        tester.click_button("Update one row");
        assert_eq!(tester.find(samples[0]).unwrap().id, unchanged.id);
        assert_eq!(tester.expect("Row 2 / revision 1").id, modified.id);
        let latin = "Hamburgefontsiv · ffi fl · 0123456789 · café";
        let small = tester.expect(latin).bounds;
        tester.click_button("Large type");
        let large = tester.expect(latin).bounds;
        assert!(large[3] - large[1] > small[3] - small[1]);
    }
}
