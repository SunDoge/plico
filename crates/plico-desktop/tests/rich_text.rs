use peniko::Brush;
use plico::TextSpan;
use plico_tree::testing::prelude::*;

const LABEL: &str = "中文 bold paragraph";

struct Paragraph {
    styled: bool,
    font_size_percent: Option<u16>,
}

impl TreeView for Paragraph {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let spans = [TextSpan {
            range: 7..11,
            weight: 700,
            italic: true,
            font_size_percent: self.font_size_percent,
            strikethrough: false,
            color: Some(Color::Literal(0x0088cc)),
        }];
        text(LABEL).font_size(16.).spans(if self.styled { &spans } else { &[] }).show(ui);
    }
}

fn highlighted_sizes(tester: &TreeTester<Paragraph>) -> Vec<f32> {
    tester.scene.collect_commands(|command| match command {
        PaintCommand::GlyphRun {
            font_size,
            brush: Brush::Solid(color),
            ..
        } if color.to_rgba8().to_u8_array() == [0, 136, 204, 255] => Some(*font_size),
        _ => None,
    })
}

#[test]
fn styled_ranges_reach_shaper_and_can_be_removed_without_replacing_node() {
    let mut tester = TreeTester::new(Paragraph {
        styled: true,
        font_size_percent: None,
    });
    let id = tester.expect(LABEL).id;
    assert_eq!(highlighted_sizes(&tester), [16.]);
    tester.frame();
    assert_eq!(tester.source.tree.last_paint_runs(), 0);

    tester.update(|view| view.font_size_percent = Some(75));
    assert_eq!(tester.expect(LABEL).id, id);
    assert_eq!(highlighted_sizes(&tester), [12.]);
    assert!(tester.source.tree.last_layout_runs() > 0);

    tester.update(|view| view.styled = false);
    assert_eq!(tester.expect(LABEL).id, id);
    assert!(highlighted_sizes(&tester).is_empty());
    assert_eq!(tester.source.tree.last_created_nodes(), 0);
    assert!(tester.source.tree.last_layout_runs() > 0);
}
