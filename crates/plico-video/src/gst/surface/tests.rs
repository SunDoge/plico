use super::*;
use crate::GstreamerFrame;
use plico::Bitmap;

#[test]
fn progress_interval_keeps_video_frames_and_surfaces_state_changes() {
    let snapshot = Arc::new(Mutex::new(GstreamerSnapshot {
        state: GstreamerState::Playing,
        wants_playback: true,
        ..Default::default()
    }));
    let mut surface = GstreamerSurface::new(snapshot.clone(), Arc::default())
        .with_progress_interval(Duration::from_millis(100));
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);

    let mut host_updates = 0;
    for index in 1..=60 {
        let position = Duration::from_nanos(index * 1_000_000_000 / 60);
        {
            let mut snapshot = snapshot.lock().unwrap();
            snapshot.position = position;
            snapshot.frame = Some(GstreamerFrame {
                image: Bitmap::from_rgba(1, 1, vec![index as u8, 0, 0, 255]).unwrap(),
                timestamp: Some(position),
            });
        }
        let changes = surface.poll_async_changes();
        assert!(changes.contains(WidgetChanges::REDRAW));
        host_updates += usize::from(changes.contains(WidgetChanges::HOST_VIEW));
    }
    assert_eq!(host_updates, 10);
    assert!(surface.poll_async_changes().is_empty());

    snapshot.lock().unwrap().position = Duration::ZERO;
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);
    {
        let mut snapshot = snapshot.lock().unwrap();
        snapshot.state = GstreamerState::Paused;
        snapshot.wants_playback = false;
    }
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);
    snapshot.lock().unwrap().position = Duration::from_millis(20);
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);
    snapshot.lock().unwrap().seekable = true;
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);
    snapshot.lock().unwrap().error = Some("seek failed".into());
    assert_eq!(surface.poll_async_changes(), WidgetChanges::HOST_VIEW);
}
