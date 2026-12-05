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
