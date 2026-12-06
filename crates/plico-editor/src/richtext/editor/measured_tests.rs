use super::*;
use crate::richtext::Attributes;
use std::sync::Arc;

fn measured_height(editor: &mut RichTextEditor, text: &Text, index: usize, height: f32) {
    let previous = editor.measured.insert(
        index,
        Measured {
            leaf: text.leaf_at(index).1.clone(),
            height,
            shaped: None,
        },
    );
    editor
        .heights
        .set(index, previous.map(|old| old.height), Some(height));
}

fn editor(text: &Text) -> RichTextEditor {
    let mut editor = RichTextEditor::new(Document::new(text.clone()));
    editor.size = [360., 240.];
    editor.layout_width = editor.size[0];
    editor.rebuild_measured(None, text, false);
    editor
}

#[test]
fn prepared_paragraph_tops_follow_measurement_and_bottom_clamp() {
    let mut tcx = TextContext::new();
    let text = Text::new("café 🙂\n\n".repeat(38));
    let mut editor = editor(&text);
    editor.shown = Some(text.clone());
    editor.font_generation = Some(tcx.cache_generation());
    editor.heights.reset(text.paragraph_count(), 85.);
    editor.scroll = editor.max_scroll(&text) - 0.25;
    let old_scroll = editor.scroll;
    let old_anchor = editor.scroll_anchor().0;

    let assert_tops = |editor: &RichTextEditor| {
        assert_eq!(editor.visible_tops.len(), editor.visible.len());
        for (index, &top) in editor.visible.clone().zip(&editor.visible_tops) {
            assert_eq!(top, editor.heights.top(index));
            assert!(editor.shaped(index).is_some());
        }
    };
    let view = editor.view();
    editor.prepare(&mut tcx, &view);
    assert!(editor.scroll < old_scroll);
    assert!(editor.visible.start < old_anchor);
    assert_tops(&editor);

    editor.size = [181.5, 311.];
    editor.scroll = 9.125;
    editor.prepare(&mut tcx, &view);
    assert_tops(&editor);
    editor.scroll += 13.125;
    let fractional_scroll = editor.scroll;
    editor.prepare(&mut tcx, &view);
    assert_eq!(editor.scroll, fractional_scroll);
    assert_tops(&editor);
}

#[test]
fn ordered_marker_layout_follows_splices_and_font_changes() {
    use crate::richtext::{ListKind, Paragraph, ParagraphStyle, Run};

    let item = Paragraph {
        style: ParagraphStyle {
            list: ListKind::Numbers,
            ..Default::default()
        },
        runs: vec![Run::new("list entry", Attributes::default())],
        ..Default::default()
    };
    let original = Text::from_paragraphs(std::iter::repeat_n(item.clone(), 4));
    let mut editor = editor(&original);
    let mut fonts = TextContext::new();
    let paint = |editor: &mut RichTextEditor, fonts: &mut TextContext| {
        editor.paint(&mut PaintContext::new(360., 240., 1., fonts));
    };
    let marker = |editor: &RichTextEditor, index| {
        let marker = editor.shaped(index).unwrap().numbered_marker.borrow();
        let marker = marker.as_ref().unwrap();
        (marker.ordinal, marker.label.clone())
    };

    paint(&mut editor, &mut fonts);
    let (number, label) = marker(&editor, 2);
    let body = editor.shaped(2).unwrap().layout.clone();
    assert_eq!(number, 3);
    paint(&mut editor, &mut fonts);
    assert!(Arc::ptr_eq(&label, &marker(&editor, 2).1));

    let prefix = Text::from_paragraphs([item, Paragraph::default()]);
    editor.document.set_text(original.replace(0..0, &prefix));
    paint(&mut editor, &mut fonts);
    assert!(Arc::ptr_eq(&body, &editor.shaped(3).unwrap().layout));
    let (number, moved_label) = marker(&editor, 3);
    assert_eq!(number, 4);
    assert!(!Arc::ptr_eq(&label, &moved_label));

    fonts.clear_caches();
    paint(&mut editor, &mut fonts);
    let (_, updated_label) = marker(&editor, 3);
    assert!(!Arc::ptr_eq(&moved_label, &updated_label));
    let mut theme = editor.theme;
    theme.metrics.font_size += 2;
    editor.set_theme(theme);
    paint(&mut editor, &mut fonts);
    let (number, themed_label) = marker(&editor, 3);
    assert_eq!(number, 4);
    assert!(themed_label.width() > updated_label.width());
}

#[test]
fn retaining_heights_across_edits_matches_full_refresh() {
    let original = Text::new("line\n".repeat(95)).format_paragraph_indices(34..39, |style| {
        style.code_block = true;
    });
    let after = original.format_paragraph_indices(35..36, |style| {
        style.code_block = false;
    });
    let inserted = original.replace_string(0..0, "new\n", Attributes::default());
    let end = inserted.leaf_at(inserted.paragraph_count() - 1).0;
    let moved = inserted.replace_string(end - 1..inserted.len(), "", Attributes::default());
    assert_eq!(original.paragraph_count(), moved.paragraph_count());

    let mut tcx = TextContext::new();
    for (old, new) in [
        (&original, &after),
        (&after, &original),
        (&original, &moved),
    ] {
        let mut indexed = editor(old);
        let mut baseline = editor(old);
        for index in [0, 4, 15, 32, 34, 35, 36, 37, 40, 90, 95] {
            indexed.ensure(&mut tcx, old, index);
            baseline.ensure(&mut tcx, old, index);
        }
        indexed.update_measured(old, new);
        baseline.rebuild_measured(Some(old), new, false);
        assert_eq!(indexed.shaped_indices, baseline.shaped_indices);
        assert!(indexed.measured.keys().eq(baseline.measured.keys()));
        for index in 0..=new.paragraph_count() {
            let expected = baseline.heights.top(index);
            assert_eq!(indexed.heights.top(index), expected);
            for offset in [-0.25, 0., 0.25] {
                assert_eq!(
                    indexed.heights.at(expected + offset),
                    baseline.heights.at(expected + offset)
                );
            }
        }
        if new.same(&after) {
            assert!(
                [34, 35, 36]
                    .iter()
                    .all(|index| indexed.shaped(*index).is_none())
            );
            assert!(indexed.shaped(37).is_some());
        }
    }
}

#[test]
fn shared_edges_match_the_leaves_after_structural_edits() {
    let original = Text::new("row\n".repeat(195));
    for index in [0, 1, 17, 47, 97, 146, 194, 195] {
        let start = original.leaf_at(index).0;
        for inserted in ["new\n", "new\n\n", "x\nx\nx\nx\nx"] {
            let edited = original.replace_string(start..start, inserted, Attributes::default());
            let shorter = original.paragraph_count().min(edited.paragraph_count());
            let prefix = (0..shorter)
                .take_while(|&i| Arc::ptr_eq(original.leaf_at(i).1, edited.leaf_at(i).1))
                .count();
            let suffix = (1..=shorter - prefix)
                .take_while(|&i| {
                    Arc::ptr_eq(
                        original.leaf_at(original.paragraph_count() - i).1,
                        edited.leaf_at(edited.paragraph_count() - i).1,
                    )
                })
                .count();
            assert_eq!(original.shared_paragraph_edges(&edited), (prefix, suffix));
            assert_eq!(edited.shared_paragraph_edges(&original), (prefix, suffix));
        }
    }
}

#[test]
fn structural_edits_keep_the_visible_suffix_and_its_scroll_offset() {
    let mut tcx = TextContext::new();
    let original = Text::new("row\n".repeat(85)).format_paragraph_indices(40..44, |style| {
        style.code_block = true;
    });
    let edit = original.leaf_at(41).0;
    let inserted = original.replace(edit..edit, &Text::new("new\n\n"));
    assert_eq!(inserted.paragraph_count(), original.paragraph_count() + 2);
    assert!(inserted.paragraph(40).unwrap().style.code_block);
    assert!(!inserted.paragraph(41).unwrap().style.code_block);

    let mut editor = editor(&original);
    for i in 0..original.paragraph_count() {
        editor.ensure(&mut tcx, &original, i);
    }
    editor.shown = Some(original.clone());
    editor.font_generation = Some(tcx.cache_generation());
    let anchor = 52;
    editor.scroll = editor.heights.top(anchor) + f64::from(padding(editor.theme)[1]) + 4.;
    let original_layout = editor.shaped(anchor).unwrap().layout.clone();
    let origin = editor.vertical_origin(anchor, editor.shaped(anchor).unwrap());

    for (text, expected) in [(inserted, anchor + 2), (original, anchor)] {
        editor.document.set_text(text);
        let view = editor.view();
        editor.prepare(&mut tcx, &view);
        assert_eq!(editor.scroll_anchor(), (expected, 4.));
        assert!(editor.visible.contains(&expected));
        let shaped = editor.shaped(expected).unwrap();
        assert!(Arc::ptr_eq(&original_layout, &shaped.layout));
        assert_eq!(editor.vertical_origin(expected, shaped), origin);
        assert!(editor.measured.contains_key(&(expected + 6)));
        // Code-block neighbors at the splice boundary must lose their stale measurements.
        assert!(!editor.measured.contains_key(&40));
    }
}

#[test]
#[ignore = "manual CPU benchmark for layout reuse after a structural edit"]
fn profile_richtext_paragraph_splice() {
    use std::{hint::black_box, time::Instant};

    let wrapped = "Plico café 日本語 עברית 🙂 ".repeat(256);
    let mut lines = vec!["row"; 128];
    let anchor = 92;
    lines[anchor] = &wrapped;
    let original = Text::new(lines.join("\n"));
    let inserted = original.replace_string(1..1, "new\n", Attributes::default());
    let mut tcx = TextContext::new();
    let mut times = [Vec::with_capacity(60), Vec::with_capacity(60)];
    for step in 0..72 {
        let mut results = [0.; 2];
        for path in [step % 2, 1 - step % 2] {
            let mut editor = editor(&original);
            editor.ensure(&mut tcx, &original, anchor);
            let start = Instant::now();
            if path == 0 {
                editor.rebuild_measured(Some(&original), &inserted, false);
            } else {
                assert_eq!(
                    editor.splice_measured(&original, &inserted, false, (anchor, 4.)),
                    (anchor + 1, 4.)
                );
            }
            editor.ensure(&mut tcx, &inserted, anchor + 1);
            results[path] = black_box(editor.shaped(anchor + 1).unwrap().height);
            let elapsed = start.elapsed();
            if step >= 12 {
                times[path].push(elapsed);
            }
        }
        assert_eq!(results[0], results[1]);
    }
    for (label, samples) in ["full", "splice"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[30], samples[57]);
    }
}

#[test]
#[ignore = "manual CPU benchmark for rich-text edit layout invalidation"]
fn profile_richtext_paragraph_edits() {
    use std::{hint::black_box, time::Instant};

    let original = Text::new("line\n".repeat(16_383));
    let mut editors = [editor(&original), editor(&original)];
    let count = original.paragraph_count();
    let height = |index| 18. + (index % 13) as f32 * 1.25;
    for editor in &mut editors {
        for i in 0..count {
            measured_height(editor, &original, i, height(i));
        }
    }
    let mut times = [Vec::with_capacity(120), Vec::with_capacity(120)];
    for step in 0..140 {
        let index = (step * 523 + 31) % count;
        let start = original.leaf_at(index).0;
        let edited = original.replace_string(start..start, "x", Attributes::default());
        for path in [step % 2, 1 - step % 2] {
            let editor = &mut editors[path];
            let start = Instant::now();
            if path == 0 {
                editor.rebuild_measured(Some(&original), &edited, false);
            } else {
                editor.update_measured(&original, &edited);
            }
            black_box(editor.heights.top(count));
            let elapsed = start.elapsed();
            if step >= 20 {
                times[path].push(elapsed);
            }
        }
        for i in [index, index + 1, count] {
            assert_eq!(editors[0].heights.top(i), editors[1].heights.top(i));
        }
        for editor in &mut editors {
            assert_eq!(editor.measured.len(), count - 1);
            assert!(!editor.measured.contains_key(&index));
            measured_height(editor, &original, index, height(index));
        }
    }
    eprintln!("{count} measured paragraphs");
    for (label, samples) in ["full", "incremental"].into_iter().zip(&mut times) {
        samples.sort_unstable();
        eprintln!("{label}: p50 {:?} p95 {:?}", samples[60], samples[114]);
    }
}
