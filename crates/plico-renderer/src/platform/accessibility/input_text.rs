use std::collections::BTreeMap;

use super::{SemanticTextGeometry, SemanticTextLayout, SemanticTextRun};

/// A shaped character's position relative to its editor.
pub struct TextCharacterGeometry {
    /// Identity of the visual line.
    pub line: usize,
    /// Character bounds in the same coordinate system as the document.
    pub bounds: [f32; 4],
    /// Whether the character belongs to a right-to-left run.
    pub rtl: bool,
}

/// Split an editor document into public semantic runs, preserving graphemes,
/// word starts and hard line breaks.
pub fn plain_text_runs(value: &str, template: SemanticTextRun) -> Vec<SemanticTextRun> {
    use unicode_segmentation::UnicodeSegmentation;

    let mut runs = Vec::new();
    let mut run = template.clone();
    let mut start = 0;
    let mut words = value
        .unicode_word_indices()
        .map(|(byte, _)| byte)
        .peekable();
    for (byte, grapheme) in value.grapheme_indices(true) {
        if run.character_lengths.len() >= 255 || run.ends_line {
            runs.push(run);
            run = SemanticTextRun {
                start,
                ..template.clone()
            };
        }
        while words.peek().is_some_and(|&word| word < byte) {
            words.next();
        }
        if words.next_if_eq(&byte).is_some() {
            run.word_starts.push(run.character_lengths.len() as u8);
        }
        if let Ok(length) = u8::try_from(grapheme.len()) {
            run.character_lengths.push(length);
        } else {
            run.character_lengths
                .extend(grapheme.chars().map(|ch| ch.len_utf8() as u8));
        }
        run.value.push_str(grapheme);
        start += grapheme.chars().count();
        run.ends_line = matches!(
            grapheme,
            "\n" | "\r\n" | "\r" | "\u{0085}" | "\u{2028}" | "\u{2029}"
        );
    }
    if run.ends_line {
        runs.push(run);
        run = SemanticTextRun { start, ..template };
    }
    run.ends_line = true;
    runs.push(run);
    runs
}

/// Project logical editor runs onto shaped lines with character geometry.
pub fn positioned_text_runs(
    logical: &[SemanticTextRun],
    template: &SemanticTextRun,
    characters: &BTreeMap<usize, TextCharacterGeometry>,
) -> Vec<SemanticTextLayout> {
    let mut byte = 0;
    let mut visible = Vec::new();
    for (index, run) in logical.iter().enumerate() {
        let end = byte + run.value.len();
        if characters.range(byte..end).next().is_some() {
            visible.push(SemanticTextLayout {
                replaces: index..index + 1,
                runs: position_run(run, template, characters, byte).into(),
                offset_y: 0.,
            });
        }
        byte = end;
    }
    visible
}

fn position_run(
    logical: &SemanticTextRun,
    template: &SemanticTextRun,
    characters: &BTreeMap<usize, TextCharacterGeometry>,
    origin: usize,
) -> Vec<SemanticTextRun> {
    let mut output = Vec::new();
    let mut run = SemanticTextRun {
        start: logical.start,
        ..template.clone()
    };
    let mut rectangles = Vec::new();
    let mut span = None::<(usize, bool)>;
    let mut byte = 0;
    let mut scalar = logical.start;
    let mut words = logical.word_starts.iter().copied().peekable();
    for (index, &length) in logical.character_lengths.iter().enumerate() {
        let position = characters.get(&(origin + byte));
        let key = position.map(|character| (character.line, character.rtl));
        if key != span && !run.character_lengths.is_empty() {
            run.ends_line = span.zip(key).is_some_and(|(old, new)| old.0 != new.0);
            run.geometry = SemanticTextGeometry::from_rects(
                rectangles.iter().copied(),
                span.is_some_and(|(_, rtl)| rtl),
            );
            output.push(run);
            run = SemanticTextRun {
                start: scalar,
                ..template.clone()
            };
            rectangles.clear();
        }
        span = key;
        if let Some(character) = position {
            rectangles.push(character.bounds);
        }
        if words.next_if_eq(&(index as u8)).is_some() {
            run.word_starts.push(run.character_lengths.len() as u8);
        }
        let end = byte + usize::from(length);
        let value = &logical.value[byte..end];
        run.value.push_str(value);
        run.character_lengths.push(length);
        scalar += value.chars().count();
        byte = end;
    }
    run.ends_line = logical.ends_line
        || span
            .zip(characters.get(&(origin + byte)))
            .is_some_and(|((line, _), next)| line != next.line);
    run.geometry = SemanticTextGeometry::from_rects(
        rectangles.iter().copied(),
        span.is_some_and(|(_, rtl)| rtl),
    );
    output.push(run);
    output
}
