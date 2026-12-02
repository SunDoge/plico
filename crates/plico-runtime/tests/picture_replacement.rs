use plico::{VirtualClock, prelude::*};
use plico_renderer::{FrameSource, FrameStats, Scene, TextContext};
use plico_runtime::{HostView, Source};
use std::time::Duration;

struct Demo {
    alternate: bool,
    declarations: usize,
}
impl HostView for Demo {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        const A: plico::SvgAsset = plico::SvgAsset::new(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>"#,
        );
        const B: plico::SvgAsset = plico::SvgAsset::new(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#,
        );
        self.declarations += 1;
        icon(cx, if self.alternate { &A } else { &B })
            .size(40., 40.)
            .content_transition();
    }
}

#[test]
fn picture_replacement_uses_paint_only_frames_and_retires_its_old_asset() {
    let clock = VirtualClock::default();
    let mut source = Source::with_clock(
        Demo {
            alternate: false,
            declarations: 0,
        },
        clock.clone(),
    );
    let (mut scene, mut text) = (Scene::new(), TextContext::new());
    let mut frame = |s: &mut Source<Demo>, ms| {
        clock.advance(Duration::from_millis(ms)).unwrap();
        s.render_frame(&mut scene, &mut text, (100, 100), 1.)
            .unwrap();
        s.placed_nodes()
            .iter()
            .find_map(|n| n.paint.picture_blend().map(|b| b.progress))
    };
    assert_eq!(frame(&mut source, 0), None);
    source.update(|v| v.alternate = true);
    assert_eq!(frame(&mut source, 0), Some(0.));
    let count = source.view().declarations;
    let progress = frame(&mut source, 100).unwrap();
    assert!(progress > 0. && progress < 1.);
    let mut stats = FrameStats::default();
    source.augment_frame_stats(&mut stats);
    assert_eq!(
        (
            source.view().declarations,
            stats.layout_runs,
            stats.flatten_visits
        ),
        (count, 0, 0)
    );
    assert!(source.has_anim());
    source.update(|v| v.alternate = false);
    assert_eq!(frame(&mut source, 0), Some(0.));
    assert_eq!(frame(&mut source, 2000), None);
    assert!(!source.has_anim());
}
