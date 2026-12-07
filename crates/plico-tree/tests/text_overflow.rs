use plico_renderer::PaintCommand;
use plico_tree::{Size, TreeTester, prelude::*};

const LABEL: &str = "Workspace synchronization and scheduled maintenance";

struct View {
    formatted: bool,
    label: &'static str,
}

impl TreeView for View {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.formatted {
            fmt!("{}", self.label)
                .font_size(16.)
                .ellipsis(true)
                .show(ui);
        } else {
            text(self.label).font_size(16.).ellipsis(true).show(ui);
        }
    }
}

fn glyphs(tester: &TreeTester<View>) -> Vec<u32> {
    tester
        .scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::GlyphRun { glyphs, .. } => Some(glyphs.iter().map(|glyph| glyph.id)),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn text_and_formatted_text_share_single_line_ellipsis_and_full_accessible_names() {
    let narrow = Size::new(120., 70.);
    let plain = TreeTester::with_viewport(
        View {
            formatted: false,
            label: LABEL,
        },
        narrow,
    );
    let mut formatted = TreeTester::with_viewport(
        View {
            formatted: true,
            label: LABEL,
        },
        narrow,
    );
    let mark = TreeTester::with_viewport(
        View {
            formatted: false,
            label: "…",
        },
        narrow,
    );
    let truncated = glyphs(&formatted);
    assert_eq!(truncated, glyphs(&plain));
    assert_eq!(truncated.last(), glyphs(&mark).last());
    assert_eq!(plain.find(LABEL).unwrap().label.as_deref(), Some(LABEL));
    let id = formatted.find(LABEL).unwrap().id;

    formatted.resize(720, 70);
    assert!(glyphs(&formatted).len() > truncated.len());
    assert_eq!(formatted.find(LABEL).unwrap().id, id);
}

#[test]
fn an_explicit_second_line_is_truncated_even_with_room_for_both_lines() {
    let narrow = Size::new(200., 80.);
    let input = "One\nTwo";
    let formatted = TreeTester::with_viewport(
        View {
            formatted: true,
            label: input,
        },
        narrow,
    );
    let first_line = TreeTester::with_viewport(
        View {
            formatted: false,
            label: "One…",
        },
        narrow,
    );
    assert_eq!(glyphs(&formatted), glyphs(&first_line));
    assert_eq!(formatted.find(input).unwrap().label.as_deref(), Some(input));
}
