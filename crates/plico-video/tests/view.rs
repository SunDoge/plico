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

    tester.source.update(|view| view.mounted = false);
    tester.frame();
    tester.advance(ms(2000));
    tester.source.update(|view| view.mounted = true);
    tester.frame();
    assert_eq!(tester.source.tree.rebuild_at(), Some(ms(4075)));

    tester
        .source
        .tree
        .set_display_preferences(plico::DisplayPreferences {
            reduce_motion: true,
            ..Default::default()
        });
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
