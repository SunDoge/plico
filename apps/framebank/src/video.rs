use crate::{
    media::DEMO_VIDEO,
    ui::{Library, Playback},
};
use plico_desktop::WakeCallback;
use plico_video::{GstreamerOptions, GstreamerPlayer, GstreamerState};
use std::time::Duration;

#[derive(Default)]
pub(crate) struct PlaybackHost {
    player: Option<GstreamerPlayer>,
    wake: Option<WakeCallback>,
    muted: bool,
}

impl PlaybackHost {
    pub(crate) fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.wake = Some(wake);
    }

    pub(crate) fn load(&mut self, app: &mut Library, id: u64) -> bool {
        if app.selected != Some(id) {
            return false;
        }
        let Some(asset) = app.assets.iter().find(|asset| asset.id == id) else {
            return false;
        };
        self.stop();
        let options = GstreamerOptions {
            autoplay: false,
            muted: self.muted,
            ..Default::default()
        };
        let wake = self.wake.clone();
        let notify = move || {
            if let Some(wake) = &wake {
                wake();
            }
        };
        let opened = match &asset.path {
            Some(path) => GstreamerPlayer::open_path(path, options, notify),
            None => GstreamerPlayer::open_owned_bytes(DEMO_VIDEO, options, notify),
        };
        let mut playback = Playback {
            paused: true,
            muted: self.muted,
            ..Default::default()
        };
        match opened {
            Ok(player) => self.player = Some(player),
            Err(error) => playback.error = Some(error.to_string()),
        }
        app.playback = Some(playback);
        true
    }

    pub(crate) fn stop(&mut self) {
        self.player = None;
    }

    pub(crate) fn pause(&self, paused: bool) {
        if let Some(player) = &self.player {
            if paused {
                player.pause();
            } else {
                player.play();
            }
        }
    }

    pub(crate) fn seek(&self, seconds: f64) {
        if let Some((player, position)) = self
            .player
            .as_ref()
            .zip(Duration::try_from_secs_f64(seconds).ok())
        {
            player.seek(position);
        }
    }

    pub(crate) fn mute(&mut self, app: &mut Library, muted: bool) -> bool {
        let Some((player, playback)) = self.player.as_ref().zip(app.playback.as_mut()) else {
            return false;
        };
        self.muted = muted;
        playback.muted = muted;
        player.set_muted(muted);
        true
    }

    pub(crate) fn poll(&self, app: &mut Library) -> bool {
        let Some((player, current)) = self.player.as_ref().zip(app.playback.as_mut()) else {
            return false;
        };
        let snapshot = player.snapshot();
        let next = Playback {
            position: (snapshot.position.as_secs_f64() * 8.).floor() / 8.,
            duration: snapshot.duration.unwrap_or_default().as_secs_f64(),
            paused: !snapshot.wants_playback,
            ended: snapshot.state == GstreamerState::Ended,
            muted: self.muted,
            seekable: snapshot.seekable,
            error: snapshot.error,
        };
        let controls_changed = *current != next;
        *current = next;
        let frame_changed = if let Some(frame) = snapshot.frame.filter(|frame| {
            app.video_frame
                .as_ref()
                .is_none_or(|current| current.pixel_blob().id() != frame.image.pixel_blob().id())
        }) {
            app.video_frame = Some(frame.image);
            true
        } else {
            false
        };
        controls_changed || frame_changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Design, media};
    use std::{
        sync::{Arc, mpsc},
        time::Instant,
    };

    #[test]
    #[ignore = "requires GStreamer MP4 and H.264 playback plugins"]
    fn preview_prerolls_seeks_and_stops_the_bundled_video() {
        let mut app = Library::new(media::samples().unwrap(), true, Design::Framebank);
        let video = app
            .assets
            .iter()
            .find(|asset| asset.kind == media::Kind::Video)
            .unwrap()
            .id;
        let mut host = PlaybackHost::default();
        let (wake, wakes) = mpsc::sync_channel(1);
        host.set_wake_callback(Arc::new(move || {
            let _ = wake.try_send(());
        }));
        let wait_for = |host: &PlaybackHost,
                        app: &mut Library,
                        older_frame: Option<u64>,
                        predicate: fn(&Playback) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(8);
            loop {
                host.poll(app);
                let playback = app.playback.as_ref().unwrap();
                assert!(playback.error.is_none(), "{:?}", playback.error);
                if predicate(playback)
                    && app
                        .video_frame
                        .as_ref()
                        .is_some_and(|frame| Some(frame.pixel_blob().id()) != older_frame)
                {
                    break;
                }
                wakes
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap();
            }
        };

        app.select(video);
        assert!(host.load(&mut app, video));
        wait_for(&host, &mut app, None, |playback| {
            playback.paused && playback.seekable
        });
        let first_frame = app.video_frame.as_ref().unwrap().pixel_blob().id();

        host.seek(4.);
        wait_for(&host, &mut app, Some(first_frame), |playback| {
            playback.paused && playback.position >= 4.
        });
        host.pause(false);
        wait_for(&host, &mut app, None, |playback| !playback.paused);

        host.stop();
        assert!(!host.poll(&mut app));
    }
}
