//! One resolved paragraph owned by a mounted control. Paint can also change
//! its color without a layout pass (e.g. after switching themes).
use std::{cell::RefCell, sync::Arc};

use plico_renderer::{TextContext, text::ShapedParagraph};

#[derive(Default)]
pub(super) struct ControlLabel(RefCell<Option<Box<Resolved>>>);

#[derive(PartialEq)]
struct Style {
    generation: usize,
    size: f32,
    weight: u16,
    color: [u8; 4],
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fit {
    Natural,
    Wrap(f32),
    Ellipsis(f32),
}

struct Resolved {
    source: Arc<str>,
    style: Style,
    fit: Fit,
    paragraph: ShapedParagraph,
}

impl Resolved {
    fn fits(&self, fit: Fit) -> bool {
        if self.fit == fit {
            return true;
        }
        // A natural one-line button needs no truncation if there is room
        // for native rounding. Never use a clipped result to measure it.
        matches!((self.fit, fit), (Fit::Natural, Fit::Ellipsis(width))
            if self.paragraph.width().ceil() + 1. <= width
                && self.source.bytes().all(|b| b.is_ascii() && !b.is_ascii_control()))
    }
}

impl ControlLabel {
    pub(super) fn resolve(
        &self,
        text: &mut TextContext,
        label: &str,
        size: f32,
        weight: u16,
        color: [u8; 4],
        fit: Fit,
    ) -> ShapedParagraph {
        let style = Style {
            generation: text.cache_generation(),
            size,
            weight,
            color,
        };
        let mut slot = self.0.borrow_mut();
        let previous = slot.as_ref().filter(|old| old.source.as_ref() == label);
        if let Some(old) = previous
            && old.style == style
            && old.fits(fit)
        {
            return old.paragraph.clone();
        }
        let source = previous.map_or_else(|| Arc::from(label), |old| old.source.clone());
        let width = match fit {
            Fit::Natural => None,
            Fit::Wrap(w) | Fit::Ellipsis(w) => Some(w),
        };
        let paragraph = text.layout_label(
            source.clone(),
            size,
            f32::from(weight),
            color,
            width,
            matches!(fit, Fit::Ellipsis(_)),
        );
        let resolved = Resolved {
            source,
            style,
            fit,
            paragraph: paragraph.clone(),
        };
        if let Some(old) = slot.as_deref_mut() {
            *old = resolved;
        } else {
            *slot = Some(Box::new(resolved));
        }
        paragraph
    }
}
