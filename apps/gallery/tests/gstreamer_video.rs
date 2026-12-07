#![cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]

use gallery::component_preview::ComponentPreview;
use plico::{DisplayPreferences, Engine, Entity, Kind};
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

fn play_button(engine: &Engine, entity: Entity) -> Option<Entity> {
    let node = engine.node(entity)?;
    if matches!(node.kind, Kind::Button | Kind::ButtonBase)
        && engine.accessible_name(entity).as_deref() == Some("Play")
    {
        return Some(entity);
    }
    node.children
        .iter()
        .find_map(|&child| play_button(engine, child))
}

fn video_pixel(engine: &Engine, entity: Entity) -> Option<[u8; 3]> {
    if let Some(bitmap) = engine.bitmap(entity)
        && bitmap.dimensions() == [64, 48]
    {
        return bitmap.pixels().get(..3)?.try_into().ok();
    }
    engine
        .node(entity)?
        .children
        .iter()
        .find_map(|&child| video_pixel(engine, child))
}

#[test]
#[ignore = "requires GStreamer playback, WebM, VP9 and Opus plugins"]
fn native_gallery_preview_prerolls_and_plays_real_video() {
    let preview = ComponentPreview::from_slug("video").unwrap();
    let mut engine = Engine::default();
    engine.set_display_preferences(DisplayPreferences {
        reduce_motion: true,
        ..Default::default()
    });
    let (wake, wakes) = mpsc::sync_channel(1);
    engine.set_component_wake(Arc::new(move || {
        let _ = wake.try_send(());
    }));

    let wait_for_color = |engine: &mut Engine, channel: usize| {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            engine
                .frame_declarations(|cx| preview.show_legacy(cx))
                .unwrap();
            if video_pixel(engine, engine.root()).is_some_and(|rgb| rgb[channel] > 150) {
                break;
            }
            wakes
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .unwrap_or_else(|_| panic!("Gallery video did not reach color channel {channel}"));
        }
    };

    wait_for_color(&mut engine, 0);
    let play = play_button(&engine, engine.root()).expect("reduced motion starts video paused");
    engine.queue_click(play);
    wait_for_color(&mut engine, 1);
}
