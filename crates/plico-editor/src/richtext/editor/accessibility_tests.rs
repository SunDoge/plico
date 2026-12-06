use super::*;
use crate::richtext::Document;
use plico_renderer::TextContext;

fn wrapped_editor(repeats: usize) -> (RichTextEditor, TextContext) {
    let value = "Plico café עברית 日本語 e\u{301} 🙂 ".repeat(repeats);
    let mut editor = RichTextEditor::new(Document::new(Text::new(value)));
    let mut text = TextContext::new();
    editor.size = [320., 240.];
    editor.prepare(&mut text, &editor.view());
    (editor, text)
}

#[test]
fn scrolling_reuses_bidi_runs_but_resizing_reflows_them() {
    let (mut editor, mut text) = wrapped_editor(100);
    let first = editor.semantic_text();
    assert!(
        first.visible[0]
            .runs
            .iter()
            .any(|run| run.geometry.as_ref().is_some_and(|g| g.right_to_left))
    );
    editor.scroll += 21.25;
    editor.prepare(&mut text, &editor.view());
    let scrolled = editor.semantic_text();
    assert!(Arc::ptr_eq(
        &scrolled.visible[0].runs,
        &first.visible[0].runs
    ));
    assert_eq!(
        scrolled.visible[0].offset_y,
        first.visible[0].offset_y - 21.25
    );
    assert_ne!(scrolled.visible, first.visible);

    editor.size[0] = 500.;
    editor.prepare(&mut text, &editor.view());
    let resized = editor.semantic_text();
    assert!(!Arc::ptr_eq(
        &scrolled.visible[0].runs,
        &resized.visible[0].runs
    ));
    assert_ne!(
        scrolled.visible[0].runs.len(),
        resized.visible[0].runs.len()
    );
    assert!(Arc::ptr_eq(&scrolled.runs, &resized.runs));
}

#[test]
#[ignore = "manual CPU benchmark for accessibility snapshot reuse"]
fn profile_richtext_accessible_scroll() {
    use std::{hint::black_box, time::Instant};

    let (mut editor, mut text) = wrapped_editor(2_000);
    let first = editor.semantic_text();
    let mut times = [Vec::with_capacity(80), Vec::with_capacity(80)];
    for step in 0..90 {
        editor.scroll += 11.5;
        editor.prepare(&mut text, &editor.view());
        // Keep the same logical text cache for both paths, and restore the
        // previous visual result if the cold path is sampled first.
        let cached = {
            let mut cache = editor.accessibility_text.borrow_mut();
            cache.as_mut().unwrap().visual.remove(&0).unwrap()
        };
        let mut results = [None, None];
        for path in [step % 2, 1 - step % 2] {
            let mut cache = editor.accessibility_text.borrow_mut();
            let visual = &mut cache.as_mut().unwrap().visual;
            if path == 0 {
                visual.remove(&0);
            } else {
                visual.insert(
                    0,
                    CachedVisual {
                        layout: cached.layout.clone(),
                        runs: cached.runs.clone(),
                    },
                );
            }
            drop(cache);
            let start = Instant::now();
            results[path] = Some(black_box(editor.semantic_text()));
            let elapsed = start.elapsed();
            if step >= 10 {
                times[path].push(elapsed);
            }
        }
        assert!(results[0] == results[1]);
    }
    eprintln!("{} positioned runs", first.visible[0].runs.len());
    for (label, samples) in ["rebuild", "reuse"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[40], samples[76]);
    }
}
