use plico::prelude::*;
use plico_renderer::{FrameSource, TextContext};
use plico_runtime::{HostView, Source};

struct Flow(FlexDirection);

impl HostView for Flow {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx)
            .width(101.)
            .height(61.)
            .gap(0.)
            .align(Align::Center)
            .flex_direction(self.0)
            .children(|cx| {
                spacer(cx);
                divider(cx);
                spacer(cx);
            });
    }
}

#[test]
fn divider_and_spacers_respond_to_the_current_flow_in_one_frame() {
    let mut source = Source::new(Flow(FlexDirection::Column));
    let mut text = TextContext::new();
    for (flow, expected) in [
        (FlexDirection::Row, [50., 0., 51., 61.]),
        (FlexDirection::Column, [0., 30., 101., 31.]),
        (FlexDirection::RowReverse, [50., 0., 51., 61.]),
        (FlexDirection::ColumnReverse, [0., 30., 101., 31.]),
    ] {
        source.update(|view| view.0 = flow);
        let nodes = source.build_frame(&mut text, 101, 61);
        let line = nodes
            .iter()
            .find(|n| n.paint.background.is_some() && n.rect == expected);
        assert!(
            line.is_some(),
            "{flow:?} child bounds: {:?}",
            nodes.iter().map(|n| n.rect).collect::<Vec<_>>()
        );
    }
}
