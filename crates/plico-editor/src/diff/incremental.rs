//! Recompare the neighborhood of a live edit, preserving distant hunk alignment.

use std::ops::Range;

use crate::document::LineChange;

use super::{
    DiffHunk, Document,
    source::{SourceText, compare_lines, visible_line},
};

// MyGO's context and line limit. The byte limit also bounds edits involving very long lines.
const CONTEXT: usize = 3;
const MAX_LINES: usize = 20_000;
const MAX_BYTES: usize = 1 << 20;

pub(super) fn update(
    previous: &Document,
    text: &[SourceText; 2],
    change: LineChange,
) -> Option<Vec<DiffHunk>> {
    let hunks = &previous.hunks;
    let old_count = text[0].line_count(true);
    let previous_count = previous.text[1].line_count(true);
    let current_count = text[1].line_count(true);
    if change.before.end > previous_count
        || change.before.start > change.before.end
        || change.before.start > change.after_end
        || change.after_end > current_count
        || change.shift_after(previous_count) != current_count
    {
        return None;
    }

    // Cut the previous comparison at matched lines, taking any crossing hunk
    // whole. Edge deletions belong to the compared area even if they span no new lines.
    let start = change.before.start.saturating_sub(CONTEXT);
    let end = (change.before.end + CONTEXT).min(previous_count);
    let first = hunks.partition_point(|hunk| hunk.new.end < start);
    let last = hunks.partition_point(|hunk| hunk.new.start <= end);
    let before = &hunks[..first];
    let after = &hunks[last..];
    let mut previous_range = start..end;
    if let Some(first) = hunks.get(first).filter(|_| first < last) {
        previous_range.start = start.min(first.new.start);
        previous_range.end = end.max(hunks[last - 1].new.end);
    }
    let (old_left, new_left) = before.last().map_or((0, 0), |h| (h.old.end, h.new.end));
    let (old_right, new_right) = after
        .first()
        .map_or((old_count, previous_count), |h| (h.old.start, h.new.start));
    let baseline = old_left + previous_range.start.checked_sub(new_left)?
        ..old_right.checked_sub(new_right.checked_sub(previous_range.end)?)?;
    let current = previous_range.start..change.shift_after(previous_range.end);
    if baseline.start > baseline.end
        || baseline.end > old_count
        || current.start > current.end
        || current.end > current_count
        || baseline.len().saturating_add(current.len()) > MAX_LINES
        || text[0]
            .line_bytes(baseline.clone())
            .len()
            .saturating_add(text[1].line_bytes(current.clone()).len())
            > MAX_BYTES
    {
        return None;
    }

    let mut local = compare_lines(text, [baseline, current.clone()], true);
    prefer_nearby_insertions(
        &text[1],
        &mut local,
        current,
        change.before.start..change.after_end,
    );
    let mut result = Vec::with_capacity(before.len() + local.len() + after.len());
    for hunk in before
        .iter()
        .cloned()
        .chain(local)
        .chain(after.iter().map(|hunk| DiffHunk {
            old: hunk.old.clone(),
            new: change.shift_after(hunk.new.start)..change.shift_after(hunk.new.end),
        }))
    {
        if let Some(last) = result.last_mut()
            && touches(last, &hunk)
        {
            last.old.end = hunk.old.end;
            last.new.end = hunk.new.end;
        } else {
            result.push(hunk);
        }
    }
    Some(result)
}

fn touches(left: &DiffHunk, right: &DiffHunk) -> bool {
    left.old.end == right.old.start && left.new.end == right.new.start
}

fn prefer_nearby_insertions(
    text: &SourceText,
    hunks: &mut [DiffHunk],
    window: Range<usize>,
    edit: Range<usize>,
) {
    let same = |a, b| visible_line(&text.line(a)) == visible_line(&text.line(b));
    let overlap = |start: usize, len: usize| {
        (start + len)
            .min(edit.end)
            .saturating_sub(start.max(edit.start))
    };
    for index in 0..hunks.len() {
        let hunk = &hunks[index];
        if !hunk.old.is_empty() {
            continue;
        }
        let len = hunk.new.len();
        let min = if index == 0 {
            window.start
        } else {
            hunks[index - 1].new.end + 1
        };
        let max = hunks
            .get(index + 1)
            .map_or(window.end, |next| next.new.start - 1)
            - len;
        let start = hunk.new.start;
        let mut best = start;
        let mut score = overlap(start, len);
        for lo in (min..start).rev() {
            if !same(lo, lo + len) {
                break;
            }
            let candidate = overlap(lo, len);
            if candidate > score {
                best = lo;
                score = candidate;
            }
        }
        for hi in start..max {
            if !same(hi, hi + len) {
                break;
            }
            let candidate = overlap(hi + 1, len);
            if candidate > score {
                best = hi + 1;
                score = candidate;
            }
        }
        let hunk = &mut hunks[index];
        let baseline = hunk.old.start + best - start;
        hunk.old = baseline..baseline;
        hunk.new = best..best + len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CodeEditorState, diff::DiffDocument};
    use std::fmt::Write;

    fn live_hunks(previous: &DiffDocument, editor: &CodeEditorState, since: u64) -> DiffDocument {
        let snapshot = editor.snapshot_since(Some(since)).expect("edited snapshot");
        let text = [
            previous.0.text[0].clone(),
            SourceText::from_rope(snapshot.text.clone()),
        ];
        let hunks = update(
            &previous.0,
            &text,
            snapshot.change.clone().expect("retained edit"),
        )
        .expect("bounded recompare");
        let rebuilt = previous.apply_editor_edit(snapshot.text, snapshot.change);
        assert_eq!(rebuilt.hunks(), hunks);
        assert_valid(&rebuilt);
        rebuilt
    }

    fn assert_valid(document: &DiffDocument) {
        let mut previous = [0, 0];
        let mut different = false;
        for hunk in document.hunks() {
            let start = [hunk.old.start, hunk.new.start];
            let end = [hunk.old.end, hunk.new.end];
            assert_eq!(start[0] - previous[0], start[1] - previous[1]);
            for (a, b) in (previous[0]..start[0]).zip(previous[1]..start[1]) {
                assert_eq!(
                    visible_line(&document.line(0, a)),
                    visible_line(&document.line(1, b))
                );
            }
            assert!(!hunk.old.is_empty() || !hunk.new.is_empty());
            different |= hunk.old.len() != hunk.new.len()
                || hunk.old.clone().zip(hunk.new.clone()).any(|(a, b)| {
                    visible_line(&document.line(0, a)) != visible_line(&document.line(1, b))
                });
            previous = end;
        }
        assert_eq!(
            document.line_count(0) - previous[0],
            document.line_count(1) - previous[1]
        );
        for (a, b) in (previous[0]..document.line_count(0)).zip(previous[1]..document.line_count(1))
        {
            assert_eq!(
                visible_line(&document.line(0, a)),
                visible_line(&document.line(1, b))
            );
        }
        assert_eq!(different, !document.hunks().is_empty());
    }

    fn compare_editor(baseline: &str, editor: &CodeEditorState) -> DiffDocument {
        DiffDocument::compare(
            [
                SourceText::from_text(baseline.into()),
                SourceText::from_rope(editor.snapshot_since(None).unwrap().text),
            ],
            true,
        )
    }

    #[test]
    fn retains_distant_hunks_in_a_fifty_thousand_line_document() {
        let mut baseline = String::new();
        for index in 0..50_000 {
            writeln!(baseline, "source {index:05}").unwrap();
        }
        let current = baseline
            .replace("source 00020", "ahead")
            .replace("source 49000", "behind");
        let editor = CodeEditorState::new(&current);
        let original = compare_editor(&baseline, &editor);
        let position = current.find("source 25000").unwrap();
        editor.select(position, position);
        editor.insert("first\nsecond\n");
        let edited = live_hunks(&original, &editor, 0);
        assert_eq!(edited.hunks().len(), 3);
        assert_eq!(edited.hunks()[0], original.hunks()[0]);
        assert_eq!(edited.hunks()[2].old, original.hunks()[1].old);
        assert_eq!(
            edited.hunks()[2].new.start,
            original.hunks()[1].new.start + 2
        );
        assert_eq!(edited.hunks(), compare_editor(&baseline, &editor).hunks());
        assert!(editor.undo());
        let restored = live_hunks(&edited, &editor, 1);
        assert_eq!(restored.hunks(), original.hunks());
        assert!(editor.redo());
        assert_eq!(live_hunks(&restored, &editor, 2).hunks(), edited.hunks());
    }

    #[test]
    fn recomposes_multiline_edits_across_hunks_before_layout() {
        let old =
            "a\r\nb\r\nc\r\nd\r\ne\r\nf\r\ng\r\nh\r\ni\r\nj\r\nk\r\nl\r\nm\r\nn\r\no\r\np\r\n";
        let new = old.replace("d\r\n", "更\r\n").replace("i\r\n", "改\r\n");
        let editor = CodeEditorState::new(&new);
        let base = compare_editor(old, &editor);
        let from = new.find("更").unwrap();
        let to = new.find("j\r").unwrap();
        editor.select(from, to);
        editor.insert("跨块\n新增\n");
        editor.select(0, 0);
        editor.insert("开头\n");
        let length = editor.text().len();
        editor.select(length, length);
        editor.insert("结尾");
        let after = live_hunks(&base, &editor, 0);
        assert_eq!(after.new_text(), editor.text());
        assert_eq!(after.hunks(), compare_editor(old, &editor).hunks());
    }

    #[test]
    fn inserted_blank_line_shows_where_enter_was_pressed() {
        let old = "first\n\n\n\nlast\n";
        let editor = CodeEditorState::new(old);
        let base = compare_editor(old, &editor);
        let at = old.find("\n\n").unwrap() + 1;
        editor.select(at, at);
        editor.insert("\n");
        let edit = live_hunks(&base, &editor, 0);
        assert_eq!(
            edit.hunks(),
            &[DiffHunk {
                old: 2..2,
                new: 2..3
            }]
        );
    }

    #[test]
    fn repeated_edits_and_undo_keep_every_unchanged_gap_aligned() {
        let old = "α\n\nfoo\nα\nbar\n".repeat(18);
        let editor = CodeEditorState::new(&old);
        let mut comparison = compare_editor(&old, &editor);
        let mut revision = editor.revision();
        let mut seed = 887_u64;
        let mut bound = |max: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((seed >> 32) as usize) % max
        };
        for round in 0..160 {
            let current = editor.text();
            let positions: Vec<_> = current
                .char_indices()
                .map(|(i, _)| i)
                .chain(std::iter::once(current.len()))
                .collect();
            let start = bound(positions.len());
            let end = (start + bound(12)).min(positions.len() - 1);
            editor.select(positions[start], positions[end]);
            editor.insert(["γ\n", "\n\n", "foo", "bar\n", "测试"][bound(5)]);
            if round % 5 == 0 {
                assert!(editor.undo());
                if round % 10 == 0 {
                    assert!(editor.redo());
                }
            }
            if round % 4 == 3 {
                comparison = live_hunks(&comparison, &editor, revision);
                revision = editor.revision();
            }
        }
        assert_eq!(comparison.new_text(), editor.text());
    }

    #[test]
    fn large_or_untracked_changes_recompare_the_entire_snapshot() {
        let old = "previous";
        let editor = CodeEditorState::new(old);
        let base = compare_editor(old, &editor);
        editor.insert(&"λ".repeat(MAX_BYTES));
        let snapshot = editor.snapshot_since(Some(0)).unwrap();
        let text = [
            base.0.text[0].clone(),
            SourceText::from_rope(snapshot.text.clone()),
        ];
        assert!(update(&base.0, &text, snapshot.change.unwrap()).is_none());

        let editor = CodeEditorState::new(old);
        for _ in 0..200 {
            editor.insert("x");
        }
        let snapshot = editor.snapshot_since(Some(0)).unwrap();
        assert!(snapshot.change.is_none());
        let result = base.apply_editor_edit(snapshot.text, snapshot.change);
        assert_eq!(result.hunks(), compare_editor(old, &editor).hunks());
    }
}
