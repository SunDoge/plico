#![cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]

use gallery::component_preview::ComponentPreview;
use peniko::Brush;
use plico_renderer::{
    FrameSource, PaintCommand, Scene, SemanticAction, SemanticRole, TextContext, UiEvent,
    WindowMetrics,
};
use plico_tree::{Theme, TreeSource};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

fn video_pixel(scene: &Scene) -> Option<[u8; 3]> {
    scene.flattened().commands.iter().find_map(|command| {
        let PaintCommand::Fill {
            brush: Brush::Image(brush),
            ..
        } = command
        else {
            return None;
        };
        let image = &brush.image;
        if (image.width, image.height) != (64, 48) {
            return None;
        }
        image.data.as_ref().get(..3)?.try_into().ok()
    })
}

#[test]
#[ignore = "requires GStreamer playback, WebM, VP9 and Opus plugins"]
fn native_gallery_preview_prerolls_and_plays_real_video() {
    let view = ComponentPreview::from_slug("video")
        .unwrap()
        .tree_view(Theme::light())
        .unwrap();
    let mut source = TreeSource::new(view);
    source.set_semantics_enabled(true);
    source.handle_event(UiEvent::WindowMetrics(WindowMetrics {
        reduced_motion: true,
        ..WindowMetrics::default()
    }));
    let (wake, wakes) = mpsc::sync_channel(1);
    source.set_wake_callback(Arc::new(move || {
        let _ = wake.try_send(());
    }));
    let mut scene = Scene::new();
    let mut text = TextContext::new();
    let mut wait_for_color = |source: &mut TreeSource<_>, channel: usize| {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            source.poll_async();
            source
                .render_frame(&mut scene, &mut text, (420, 320), 1.)
                .unwrap();
            if video_pixel(&scene).is_some_and(|rgb| rgb[channel] > 150) {
                return;
            }
            wakes
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("Gallery video did not reach color channel {channel}"));
        }
    };

    wait_for_color(&mut source, 0);
    let snapshot = source.semantics();
    let play = snapshot
        .nodes
        .iter()
        .find(|node| node.role == SemanticRole::Button && node.label.as_deref() == Some("Play"))
        .expect("reduced motion starts video paused");
    assert!(source.handle_semantic_action(SemanticAction::Click { target: play.id }));
    wait_for_color(&mut source, 1);
}
