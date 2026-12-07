use peniko::{Brush, Color as PaintColor};
use plico::TextSpan;
use plico_renderer::{PaintCommand, SemanticRole};
use plico_tree::{TreeTester, prelude::*};

const LABEL: &str = "Plico 中文 inline";

#[derive(Default)]
struct Paragraph {
    rich: bool,
}

impl TreeView for Paragraph {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let spans = [
            TextSpan {
                range: 0..5,
                weight: 700,
                italic: true,
                font_size_percent: Some(150),
                strikethrough: true,
                color: Some(Color::Literal(0x0088cc)),
            },
            TextSpan {
                // Intentionally falls inside the UTF-8 encoding of 中.
                range: 7..8,
                weight: 400,
                italic: false,
                font_size_percent: Some(800),
                strikethrough: false,
                color: Some(Color::Literal(0xff0000)),
            },
        ];
        let spans = if self.rich { &spans[..] } else { &[] };
        column().align(Align::Start).show(ui, |ui| {
            text(LABEL)
                .font_size(16.)
                .opacity(0.5)
                .spans(spans)
                .show(ui);
        });
    }
}

#[test]
fn spans_keep_one_text_node_and_update_shaping_and_foreground() {
    let mut test = TreeTester::new(Paragraph::default());
    let plain = test
        .semantics()
        .node_by_role(SemanticRole::Label, LABEL, None)
        .unwrap()
        .clone();
    test.source.update(|view| view.rich = true);
    test.frame();

    let semantics = test.semantics();
    let rich = semantics
        .node_by_role(SemanticRole::Label, LABEL, None)
        .unwrap();
    assert_eq!(plain.id, rich.id);
    assert!(rich.bounds[3] - rich.bounds[1] > plain.bounds[3] - plain.bounds[1]);
    assert_eq!(
        semantics
            .exposed_nodes()
            .into_iter()
            .filter(|n| n.role == SemanticRole::Label)
            .count(),
        1
    );

    let scene = test.scene.flattened();
    let brushes: Vec<_> = scene
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::GlyphRun {
                font_size,
                brush: Brush::Solid(color),
                ..
            } => Some((*font_size, color.to_rgba8().to_u8_array())),
            _ => None,
        })
        .collect();
    assert!(brushes.contains(&(24., [0, 136, 204, 128])));
    assert!(brushes.iter().any(|(size, _)| *size == 16.));
    assert!(brushes.iter().all(|(_, color)| {
        *color
            != PaintColor::from_rgba8(255, 0, 0, 128)
                .to_rgba8()
                .to_u8_array()
    }));
}
