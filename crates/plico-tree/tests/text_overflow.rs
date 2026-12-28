use plico_tree::testing::prelude::*;

const LABEL: &str = "Workspace synchronization and scheduled maintenance";

struct View {
    formatted: bool,
    label: &'static str,
}

impl TreeView for View {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.formatted {
            fmt!("{}", self.label).font_size(16.).ellipsis(true).show(ui);
        } else {
            text(self.label).font_size(16.).ellipsis(true).show(ui);
        }
    }
}

fn fixture(label: &'static str, formatted: bool, viewport: Size) -> TreeTester<View> {
    TreeTester::with_viewport(View { formatted, label }, viewport)
}

fn glyphs(tester: &TreeTester<View>) -> Vec<u32> {
    let mut ids = Vec::new();
    tester.scene.for_each_command(|command| {
        if let PaintCommand::GlyphRun { glyphs, .. } = command {
            ids.extend(glyphs.iter().map(|glyph| glyph.id));
        }
    });
    ids
}

#[test]
fn text_and_formatted_text_share_single_line_ellipsis_and_full_accessible_names() {
    let narrow = Size::new(120., 70.);
    let plain = fixture(LABEL, false, narrow);
    let mut formatted = fixture(LABEL, true, narrow);
    let mark = fixture("…", false, narrow);
    let truncated = glyphs(&formatted);
    assert_eq!(truncated, glyphs(&plain));
    assert_eq!(truncated.last(), glyphs(&mark).last());
    assert_eq!(plain.expect(LABEL).label.as_deref(), Some(LABEL));
    let id = formatted.expect(LABEL).id;

    formatted.resize(720, 70);
    assert!(glyphs(&formatted).len() > truncated.len());
    assert_eq!(formatted.expect(LABEL).id, id);
}

#[test]
fn an_explicit_second_line_is_truncated_even_with_room_for_both_lines() {
    let narrow = Size::new(200., 80.);
    let input = "One\nTwo";
    let formatted = fixture(input, true, narrow);
    let first_line = fixture("One…", false, narrow);
    assert_eq!(glyphs(&formatted), glyphs(&first_line));
    assert_eq!(formatted.expect(input).label.as_deref(), Some(input));
}

#[test]
fn formatted_text_uses_the_same_layout_and_accessibility_options_as_plain_text() {
    use plico_renderer::SemanticRole;
    use plico_tree::testing::TestView;

    let ui = TreeTester::new(TestView(|ui| {
        column().show(ui, |ui| {
            text("First").line_height(32.).status().show(ui);
            fmt!("{}", "Second").line_height(32.).status().show(ui);
            fmt!("For display only").semantic_hidden().show(ui);
        });
    }));
    let height = |label| {
        let [_, y0, _, y1] = ui.node_bounds(SemanticRole::Status, label);
        y1 - y0
    };
    assert_eq!(height("First"), height("Second"));
    assert_eq!(height("Second"), 32.);
    assert!(ui.find("For display only").is_none());
    assert!(ui.text_bounds("For display only").is_some());
}
