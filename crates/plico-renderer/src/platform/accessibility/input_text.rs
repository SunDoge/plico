use super::SemanticTextRun;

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
