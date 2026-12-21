//! Deterministic geometry for tests. See MyGO 492277acc internal/text/fixed.go.
use crate::{
    FontAsset, NativeParagraph, ParagraphEngine, ParagraphError, ParagraphMetrics,
    ParagraphRequest, TextAlign,
};
use std::{ops::Range, rc::Rc, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

/// Font-free layout fixture. Each scalar advances half an em and caret stops
/// follow grapheme boundaries. Left-to-right geometry only, no glyph rasterization.
#[derive(Default)]
pub struct FixedTextEngine;

struct Line {
    stops: Vec<(usize, f32)>,
    top: f32,
    bottom: f32,
    left: f32,
}

impl Line {
    fn range(&self) -> Range<usize> {
        self.stops[0].0..self.stops.last().unwrap().0
    }

    fn x(&self, byte: usize) -> f32 {
        let i = self.stops.partition_point(|&(b, _)| b <= byte);
        self.left + self.stops[i.saturating_sub(1)].1
    }
}

#[derive(Default)]
struct FixedParagraph {
    lines: Vec<Line>,
    metrics: ParagraphMetrics,
}

impl FixedParagraph {
    fn push(&mut self, r: &ParagraphRequest, range: Range<usize>, advance: f32) {
        if r.max_lines != 0 && self.lines.len() >= r.max_lines {
            return;
        }
        let text = &r.text[range.clone()];
        let mut stops = vec![(range.start, 0.)];
        let mut width = 0.;
        for (i, g) in text.grapheme_indices(true) {
            width += advance * g.chars().count() as f32;
            stops.push((range.start + i + g.len(), width));
        }
        let slack = (r.width.unwrap_or(width) - width).max(0.);
        let left = match r.align {
            TextAlign::Center => slack / 2.,
            TextAlign::End => slack,
            _ => 0.,
        };
        let ascent = if text.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)) {
            r.font_size
        } else {
            r.font_size * 0.8
        };
        let natural = ascent + r.font_size * 0.2;
        let height = match r.line_height {
            Some((h, true)) => h * r.font_size,
            Some((h, false)) => h,
            None => natural,
        };
        let m = &mut self.metrics;
        let top = m.height;
        let baseline = top + ascent + (height - natural) / 2.;
        if self.lines.is_empty() {
            m.first_line_height = height;
            m.baselines[0] = Some(baseline);
        }
        m.baselines[1] = Some(baseline);
        m.height += height;
        m.width = m.width.max(width);
        self.lines.push(Line {
            stops,
            top,
            bottom: m.height,
            left,
        });
    }

    fn line(&self, y: f32) -> &Line {
        &self.lines[self
            .lines
            .partition_point(|l| l.bottom <= y)
            .min(self.lines.len() - 1)]
    }
}

impl ParagraphEngine for FixedTextEngine {
    fn name(&self) -> &'static str {
        "fixed"
    }
    fn supports_editing(&self) -> bool {
        true
    }
    fn supports_tabular_nums(&self) -> bool {
        true
    }
    fn register_font(&mut self, _: &FontAsset) {}
    fn clear(&mut self) {}

    fn layout(
        &mut self,
        r: Arc<ParagraphRequest>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
        if r.ellipsis || !r.runs.is_empty() || !r.font_size.is_finite() || r.font_size <= 0. {
            return Err(ParagraphError {
                message: "fixed layout requires plain text and a positive font size".into(),
            });
        }
        let mut p = FixedParagraph::default();
        let advance = (r.font_size / 2. + r.letter_spacing).max(0.);
        let limit = r.width.filter(|_| r.wrap).unwrap_or(f32::INFINITY);
        let mut base = 0;
        for raw in r.text.split('\n') {
            let text = raw.strip_suffix('\r').unwrap_or(raw);
            let full = text.chars().count() as f32 * advance;
            p.metrics.intrinsic[1] = p.metrics.intrinsic[1].max(full);
            let mut start = base;
            let mut used = 0.;
            let mut consume = |offset: usize, token: &str| {
                let width = token.chars().count() as f32 * advance;
                let ink = if r.break_all {
                    width
                } else {
                    token.trim_end_matches(' ').chars().count() as f32 * advance
                };
                p.metrics.intrinsic[0] = p.metrics.intrinsic[0].max(ink);
                if offset > start && used + ink > limit {
                    p.push(&r, start..offset, advance);
                    start = offset;
                    used = 0.;
                }
                used += width;
            };
            if r.break_all {
                for (i, cluster) in text.grapheme_indices(true) {
                    consume(base + i, cluster);
                }
            } else {
                let mut rest = text;
                while !rest.is_empty() {
                    let end = rest.find(' ').unwrap_or(rest.len());
                    let next = rest[end..].trim_start_matches(' ');
                    consume(
                        base + text.len() - rest.len(),
                        &rest[..rest.len() - next.len()],
                    );
                    rest = next;
                }
            }
            p.push(&r, start..base + text.len(), advance);
            base += raw.len() + 1;
        }
        if !r.wrap {
            p.metrics.intrinsic[0] = p.metrics.intrinsic[1];
        }
        Ok(Rc::new(p))
    }
}

impl NativeParagraph for FixedParagraph {
    fn metrics(&self) -> ParagraphMetrics {
        self.metrics
    }
    fn line_range_at(&self, y: f32) -> Option<Range<usize>> {
        Some(self.line(y).range())
    }
    fn hit_test(&self, x: f32, y: f32) -> usize {
        let line = self.line(y);
        let stops = &line.stops;
        let i = stops
            .partition_point(|&(_, pos)| pos + line.left < x)
            .min(stops.len() - 1);
        if i > 0 && x - line.left < (stops[i - 1].1 + stops[i].1) / 2. {
            stops[i - 1].0
        } else {
            stops[i].0
        }
    }
    fn caret_rect(&self, byte: usize) -> Option<[f32; 4]> {
        let line = self.lines.iter().rev().find(|l| l.range().start <= byte)?;
        let x = line.x(byte);
        Some([x, line.top, x + 1., line.bottom])
    }
    fn selection_rects(&self, range: Range<usize>) -> Vec<[f32; 4]> {
        self.lines
            .iter()
            .filter_map(|l| {
                let a = l.range().start.max(range.start);
                let b = l.range().end.min(range.end);
                (a < b).then(|| [l.x(a), l.top, l.x(b), l.bottom])
            })
            .collect()
    }
}
