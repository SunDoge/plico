use super::{AvailableSpace, text_measurement_width};
use crate::{paragraph::ParagraphMetrics, style::Paint, text::TextContext};
use std::sync::Arc;

// A text leaf may need both intrinsic widths and laid-out metrics. Keep the
// metrics from the constraint that was actually measured for its baseline pass.
pub(super) fn measure_native_text(
    text: &mut TextContext,
    paint: &Paint,
    known_width: Option<f32>,
    available_width: AvailableSpace,
) -> Option<(f32, Option<f32>, ParagraphMetrics)> {
    let mut request = text.paragraph_request(paint, None)?;
    if let Some(width) = known_width {
        request.width = request.wrap.then_some(width);
        let layout_width = request.width;
        let metrics = text.native_paragraph(Arc::new(request))?.metrics();
        return Some((width, layout_width, metrics));
    }

    let wraps = request.wrap;
    let uses_intrinsic_request = request.max_lines == 0 && !request.ellipsis;
    let mut intrinsic_request = request.clone();
    intrinsic_request.max_lines = 0;
    intrinsic_request.ellipsis = false;
    let intrinsic_metrics = text
        .native_paragraph(Arc::new(intrinsic_request))?
        .metrics();
    let intrinsic = if wraps {
        intrinsic_metrics.intrinsic
    } else {
        [intrinsic_metrics.intrinsic[1]; 2]
    };
    let (width, layout_width) = text_measurement_width(None, available_width, wraps, intrinsic);
    let metrics = if uses_intrinsic_request && layout_width.is_none() {
        intrinsic_metrics
    } else {
        request.width = layout_width;
        text.native_paragraph(Arc::new(request))?.metrics()
    };
    Some((width, layout_width, metrics))
}

#[cfg(test)]
mod tests;
