use super::harness;
use plico::Modifiers;
use plico_editor::richtext::{Document, Text};
use plico_renderer::{GesturePhase, PaintCommand, Point, UiEvent, WheelDeltaMode, WheelEvent};
use std::{hint::black_box, time::Instant};

#[test]
#[ignore = "manual CPU benchmark for wrapped rich-text paragraphs"]
fn benchmark_wrapped_paragraph_scroll() {
    for words in [250, 2_500, 25_000] {
        let text = "Plico café 漢字 🙂 ".repeat(words);
        let mut view = harness(Document::new(Text::new(&text)), [440., 240.]);
        let start = Instant::now();
        let scene = view.paint();
        let cold = start.elapsed();
        let runs = scene
            .flattened()
            .commands
            .iter()
            .filter(|command| matches!(command, PaintCommand::GlyphRun { .. }))
            .count();
        let mut record = Vec::new();
        let mut assemble = Vec::new();
        for _ in 0..120 {
            view.event(&UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 11.5,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }));
            let start = Instant::now();
            let widget = view.paint();
            record.push(start.elapsed());
            let mut window = plico_renderer::Scene::new();
            window.append_cached_scene(widget, kurbo::Affine::IDENTITY);
            black_box(window.flattened());
            assemble.push(start.elapsed());
        }
        record.sort_unstable();
        assemble.sort_unstable();
        eprintln!(
            "{words:>6} repeats | {runs:>6} glyph runs | cold {cold:>10.3?} | record p50 {:>10.3?} p95 {:>10.3?} | record + flatten p50 {:>10.3?} p95 {:>10.3?}",
            record[60], record[113], assemble[60], assemble[113]
        );
    }
}

#[test]
#[ignore = "manual CPU benchmark for visible paragraph painting"]
fn profile_visible_paragraph_walk() {
    profile_paragraph_scroll(Text::new(&"café 漢字 🙂\n\n".repeat(8192)));
}

#[test]
#[ignore = "manual CPU benchmark for ordered list markers"]
fn profile_ordered_list_markers() {
    use plico_editor::richtext::{Attributes, ListKind, Paragraph, ParagraphStyle, Run};

    let item = Paragraph {
        style: ParagraphStyle {
            list: ListKind::Numbers,
            ..Default::default()
        },
        runs: vec![Run::new("café 漢字 🙂", Attributes::default())],
        ..Default::default()
    };
    profile_paragraph_scroll(Text::from_paragraphs(std::iter::repeat_n(item, 4096)));
}

fn profile_paragraph_scroll(text: Text) {
    use std::time::Duration;

    for height in [240., 1080.] {
        let document = Document::new(text.clone());
        document.set_selection(2, text.len() - 2);
        let mut view = harness(document, [440., height]);
        view.paint();
        let mut samples = [Duration::ZERO; 161];
        let mut total_commands = 0;
        for sample in &mut samples {
            view.event(&UiEvent::Wheel(WheelEvent {
                position: Point { x: 50., y: 50. },
                delta_x: 0.,
                delta_y: 3.25,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: Modifiers::empty(),
            }));
            let start = Instant::now();
            let scene = black_box(view.paint());
            *sample = start.elapsed();
            total_commands += scene.commands.len();
        }
        samples[16..].sort_unstable();
        eprintln!(
            "{height}px p50 {:?}, {total_commands} commands",
            samples[88]
        );
    }
}
