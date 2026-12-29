use plico::Bitmap;
use plico_tree::{TreeTester, TreeView, Ui};
use plico_video::{FramePlayer, VideoFrame, video};
use std::time::Duration;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

struct Preview {
    player: FramePlayer<Bitmap>,
    mounted: bool,
}

impl TreeView for Preview {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.mounted {
            video(ui, &mut self.player).aria_label("Sample").show(ui);
        }
    }
}

#[test]
fn video_wakes_only_for_visible_motion_and_resumes_after_being_remounted() {
    let player = FramePlayer::from_frames(
        (0..3)
            .map(|v| VideoFrame {
                image: Bitmap::from_rgba(1, 1, vec![v, 0, 0, 255]).unwrap(),
                duration: ms(100),
            })
            .collect(),
    )
    .unwrap();
    let first = player.image().clone();
    let mut tester = TreeTester::new(Preview {
        player,
        mounted: true,
    });
    assert_eq!(tester.source.tree.rebuild_at(), Some(ms(100)));
    tester.advance(ms(125));
    tester.source.request_rebuild();
    tester.frame();
    let second = tester.view().player.image().clone();
    assert_ne!(second, first);

    tester.source.set_window_occluded(true);
    tester.frame();
    assert_eq!(tester.source.tree.rebuild_at(), None);
    tester.advance(ms(1875));
    tester.source.set_window_occluded(false);
    tester.frame();
    assert_eq!(tester.source.tree.rebuild_at(), Some(ms(2075)));

    tester.update(|view| view.mounted = false);
    tester.advance(ms(2000));
    tester.update(|view| view.mounted = true);
    assert_eq!(tester.source.tree.rebuild_at(), Some(ms(4075)));

    tester
        .source
        .tree
        .set_display_preferences(plico::DisplayPreferences::REDUCED_MOTION);
    tester.frame();
    assert_eq!(tester.view().player.image(), &first);
    assert_eq!(tester.source.tree.rebuild_at(), None);
    tester.advance(ms(1000));
    tester
        .source
        .tree
        .set_display_preferences(Default::default());
    tester.frame();
    assert_eq!(tester.view().player.image(), &second);
    assert_eq!(tester.source.tree.rebuild_at(), Some(ms(5075)));
}

#[test]
fn scrubber_disappears_for_live_streams_and_emits_duration_for_user_edits() {
    use plico_tree::Component;
    let mut tester =
        TreeTester::render_with((280., 64.), (None, Vec::new()), |(duration, seeks), ui| {
            seeks.extend(plico_video::seek_bar("Position", ms(1200), *duration, ms(50)).show(ui));
        });
    assert!(!tester.has_text("Position"));
    tester.update(|v| v.model.0 = Some(Duration::ZERO));
    assert!(!tester.has_text("Position"));
    tester.update(|v| v.model.0 = Some(ms(1000)));
    assert_eq!(tester.expect("Position").numeric_value, Some(1.));
    assert!(tester.view().model.1.is_empty());
    tester.set_slider_value("Position", 0.5);
    tester.frame();
    assert_eq!(tester.view().model.1, [ms(500)]);
}
