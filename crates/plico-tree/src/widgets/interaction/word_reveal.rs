//! Style complete paragraphs while their words fade into view.

use plico::{Color, Easing, TextSpan, Theme};

/// Timing of a word-by-word fade. Times are expressed in seconds on the host clock.
#[derive(Clone, Copy, Debug)]
pub struct WordReveal {
    pub start: f32,
    pub stagger: f32,
    pub fade: f32,
    pub weight: u16,
    pub easing: Easing,
}

impl WordReveal {
    /// Finish time for a paragraph rendered with this timing.
    pub fn end(self, text: &str) -> f32 {
        self.start
            + self.stagger * text.split_whitespace().count().saturating_sub(1) as f32
            + self.fade
    }

    /// Opacity of the word at `index` at the sampled time.
    pub fn opacity(self, index: usize, age: f32) -> f32 {
        let elapsed = age - self.start - index as f32 * self.stagger;
        if self.fade > 0. {
            self.easing
                .sample(f64::from(elapsed / self.fade))
                .clamp(0., 1.) as f32
        } else {
            f32::from(elapsed >= 0.)
        }
    }

    /// Build spans without changing the paragraph or its typographic metrics.
    ///
    /// Emphasis ranges should align to word boundaries. The same weight and size
    /// are used for each word throughout the reveal, including when it is hidden.
    pub fn spans(
        self,
        text: &str,
        emphasis: &[TextSpan],
        base: Color,
        age: f32,
        theme: Theme,
    ) -> Vec<TextSpan> {
        let mut spans: Vec<TextSpan> = Vec::new();
        let mut remaining = text;
        let mut offset = 0;
        for (index, word) in text.split_whitespace().enumerate() {
            let skip = remaining.len() - remaining.trim_start().len();
            let start = offset + skip;
            let tail = &text[start + word.len()..];
            remaining = tail.trim_start();
            let end = text.len() - remaining.len();
            offset = end;

            let alpha = self.opacity(index, age);
            let style = emphasis.iter().find(|span| span.range.contains(&start));
            let color = theme.with_alpha(style.and_then(|span| span.color).unwrap_or(base), alpha);
            let span = TextSpan {
                range: start..end,
                color: Some(color),
                weight: style.map_or(self.weight, |span| span.weight),
                italic: style.is_some_and(|span| span.italic),
                strikethrough: style.is_some_and(|span| span.strikethrough),
                font_size_percent: style.and_then(|span| span.font_size_percent),
            };
            // A brush change must never add or remove a shaping boundary.
            spans.push(span);
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_utf8_ranges_and_emphasis_through_the_fade() {
        let text = "京都 café and maples";
        let emphasis = [TextSpan {
            range: "京都 ".len().."京都 café and".len(),
            weight: 650,
            italic: true,
            font_size_percent: None,
            strikethrough: false,
            color: Some(Color::Accent),
        }];
        let reveal = WordReveal {
            start: 0.2,
            stagger: 0.1,
            fade: 0.4,
            weight: 400,
            easing: Easing::EaseOut,
        };
        let initial = reveal.spans(text, &emphasis, Color::Foreground, 0., Theme::light());
        for age in [0., 0.4, reveal.end(text) + 0.01] {
            let spans = reveal.spans(text, &emphasis, Color::Foreground, age, Theme::light());
            assert!(
                spans
                    .iter()
                    .map(|span| &span.range)
                    .eq(initial.iter().map(|span| &span.range))
            );
            assert!(spans.iter().all(|span| span.valid_for(text)));
            for (word, expected) in [("京都", 400), ("café", 650), ("and", 650), ("maples", 400)]
            {
                let byte = text.find(word).unwrap();
                let span = spans
                    .iter()
                    .find(|span| span.range.contains(&byte))
                    .unwrap();
                assert_eq!(span.weight, expected);
                assert_eq!(span.italic, expected == 650);
            }
        }
    }
}
