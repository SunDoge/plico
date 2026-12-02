use super::{InputLayout, Shaped};
use plico_renderer::paragraph::{VisualCaret, VisualCarets};
use std::ops::Range;

impl Shaped {
    fn carets(&self) -> &VisualCarets {
        self.visual
            .get_or_init(|| VisualCarets::new(&self.layout, &self.text))
    }
}

impl InputLayout {
    fn part_at(&self, caret: VisualCaret) -> Option<(&Shaped, usize, [f32; 2])> {
        match self {
            Self::Flat(part) => Some((part, 0, [0.; 2])),
            Self::Windowed(v) => {
                let index = v.paragraph_at(caret.byte);
                Some((
                    v.parts.get(&index)?,
                    v.starts[index],
                    [v.leading(index), v.top(index)],
                ))
            }
        }
    }

    pub(crate) fn visual_rect(&self, caret: VisualCaret) -> Option<[f32; 4]> {
        let (part, start, [x, y]) = self.part_at(caret)?;
        let local = VisualCaret {
            byte: caret.byte - start,
            ..caret
        };
        let [left, top, right, bottom] = part.carets().caret_rect(local)?;
        Some([left + x, top + y, right + x, bottom + y])
    }

    pub(crate) fn upstream_at(&self, byte: usize, x: f32, y: f32) -> bool {
        let distance = |upstream| {
            self.visual_rect(VisualCaret { byte, upstream })
                .map_or(f32::INFINITY, |r| {
                    let dy = (y - r[3]).max(r[1] - y).max(0.);
                    (r[0] - x).powi(2) + dy.powi(2)
                })
        };
        distance(true) < distance(false)
    }

    pub(crate) fn visual_step(
        &self,
        caret: VisualCaret,
        right: bool,
    ) -> Option<(VisualCaret, Range<usize>)> {
        let (part, start, _) = self.part_at(caret)?;
        let local = VisualCaret {
            byte: caret.byte - start,
            ..caret
        };
        if let Some((next, crossed)) = part.carets().step(local, right) {
            return Some((
                VisualCaret {
                    byte: start + next.byte,
                    ..next
                },
                start + crossed.start..start + crossed.end,
            ));
        }
        if let Self::Windowed(v) = self {
            let index = v.paragraph_at(caret.byte);
            let range = v.range(index);
            let forward = right
                != (unicode_bidi::get_base_direction(&v.text[range.clone()])
                    == unicode_bidi::Direction::Rtl);
            let next = if forward {
                *v.starts.get(index + 1)?
            } else {
                v.range(index.checked_sub(1)?).end
            };
            let newline = if forward {
                range.end..next
            } else {
                next..range.start
            };
            return Some((
                VisualCaret {
                    byte: next,
                    upstream: !forward,
                },
                newline,
            ));
        }
        None
    }
}
