use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::paragraph::{NativeParagraph, ParagraphEngine, ParagraphError, ParagraphRequest};
use crate::text::FontAsset;

#[derive(Default)]
struct RequestLog(RefCell<Vec<Arc<ParagraphRequest>>>);

impl RequestLog {
    fn take(&self) -> Vec<Arc<ParagraphRequest>> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
}

struct TestEngine(Rc<RequestLog>);

impl ParagraphEngine for TestEngine {
    fn name(&self) -> &'static str {
        "test"
    }

    fn layout(
        &mut self,
        request: Arc<ParagraphRequest>,
    ) -> Result<Rc<dyn NativeParagraph>, ParagraphError> {
        let lines = if request.width.is_some_and(|width| width < 120.25)
            && (request.max_lines == 0 || request.max_lines > 1)
        {
            2.0
        } else {
            1.0
        };
        let first_baseline = request.font_size * 0.8;
        self.0.0.borrow_mut().push(request);
        Ok(Rc::new(TestParagraph(ParagraphMetrics {
            height: lines * 20.0,
            intrinsic: [50.25, 120.25],
            baselines: [
                Some(first_baseline),
                Some(first_baseline + (lines - 1.0) * 20.0),
            ],
            ..Default::default()
        })))
    }

    fn register_font(&mut self, _: &FontAsset) {}

    fn clear(&mut self) {}
}

struct TestParagraph(ParagraphMetrics);

impl NativeParagraph for TestParagraph {
    fn metrics(&self) -> ParagraphMetrics {
        self.0
    }

    fn hit_test(&self, _: f32, _: f32) -> usize {
        0
    }

    fn selection_rects(&self, _: std::ops::Range<usize>) -> Vec<[f32; 4]> {
        Vec::new()
    }
}

fn text_context() -> (TextContext, Rc<RequestLog>) {
    let log = Rc::new(RequestLog::default());
    let mut context = TextContext::new();
    context.set_paragraph_engine(Box::new(TestEngine(log.clone())));
    (context, log)
}

#[test]
fn only_requests_geometry_that_affects_native_leaf_measurement() {
    let (mut text, log) = text_context();
    let mut paint = Paint {
        text: Some("Wrapping native paragraph".into()),
        wrap_text: true,
        ..Default::default()
    };
    let (width, wrapped, metrics) =
        measure_native_text(&mut text, &paint, Some(72.5), AvailableSpace::MaxContent).unwrap();
    assert_eq!((width, wrapped, metrics.height), (72.5, Some(72.5), 40.0));
    let requests = log.take();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].width, wrapped);

    let (width, wrapped, metrics) =
        measure_native_text(&mut text, &paint, None, AvailableSpace::MaxContent).unwrap();
    assert_eq!((width, wrapped, metrics.height), (121.0, None, 20.0));
    let requests = log.take();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].width, None);

    paint.text_max_lines = 1;
    let (width, wrapped, metrics) =
        measure_native_text(&mut text, &paint, None, AvailableSpace::MinContent).unwrap();
    assert_eq!((width, wrapped, metrics.height), (51.0, Some(51.0), 20.0));
    let requests = log.take();
    assert_eq!(requests.len(), 2);
    assert_eq!((requests[0].width, requests[0].max_lines), (None, 0));
    assert!(!requests[0].ellipsis);
    assert_eq!((requests[1].width, requests[1].max_lines), (wrapped, 1));
    assert!(requests[1].ellipsis);
}

#[test]
fn taffy_reuses_wrapped_metrics_for_baseline_with_content_box_padding() {
    use taffy::prelude::*;

    let (mut text, log) = text_context();
    let mut tree = TaffyTree::<Paint>::new();
    tree.disable_rounding();
    let mut leaf = |label: &str, font_size| {
        tree.new_leaf_with_context(
            Style {
                size: Size {
                    width: length(80.5),
                    height: auto(),
                },
                padding: Rect {
                    left: length(4.0),
                    right: length(4.0),
                    top: length(2.0),
                    bottom: length(2.0),
                },
                ..Default::default()
            },
            Paint {
                text: Some(label.into()),
                font_size,
                wrap_text: true,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let small = leaf("small", 12.5);
    let large = leaf("large", 20.0);
    let root = tree
        .new_with_children(
            Style {
                align_items: AlignItems::BASELINE,
                ..Default::default()
            },
            &[small, large],
        )
        .unwrap();
    super::super::compute_layout_with_widgets(
        &mut tree,
        root,
        [300.0, 100.0],
        &mut text,
        1.0,
        |_, _| None,
    );

    let small = tree.layout(small).unwrap();
    let large = tree.layout(large).unwrap();
    assert_eq!(small.size.height, 44.0);
    assert_eq!(large.size.height, 44.0);
    assert_eq!(small.location.y + 12.0, large.location.y + 18.0);
    let requests = log.take();
    let widths: Vec<_> = requests
        .iter()
        .map(|request| (request.text.as_ref(), request.width))
        .collect();
    assert_eq!(requests.len(), 12, "{widths:?}");
}
