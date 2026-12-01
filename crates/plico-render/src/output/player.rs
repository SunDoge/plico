//! Composition decoder, after MyGO plugins/render/player.go at 2b2ff53d.
use super::{Composition, CompositionView, Frame, Runner, Settings, frame_rate};
use plico::{Bitmap, UiContext, VirtualClock};
use plico_video::{
    DecodeContext, DecodeResult, FrameDecoder, FramePlayer, FramePlayerError, VideoFrame,
};
use std::{cell::RefCell, rc::Rc, time::Duration};

/// Preview a composition through [`plico_video::video`]. The first frame is
/// ready on return. The decoder owns a private scene, virtual clock and wgpu
/// capture session on the video worker. Forward worker wakes to the window's
/// event loop. Playback, pause, seek, looping and reduced motion use the same
/// controls as other frame players. The preview plays no audio.
pub fn new_player<F>(
    composition: Composition<F>,
    wake: impl Fn() + Send + 'static,
) -> Result<FramePlayer<Bitmap>, FramePlayerError>
where
    F: FnMut(&mut UiContext<'_>, Frame) + Send + 'static,
{
    FramePlayer::from_decoder_factory(
        move || {
            let settings = Settings::from_composition(&composition)?;
            let rate = frame_rate(composition.fps);
            let timeline = Timeline::new(settings.frame_count, rate)?;
            let view = Rc::new(RefCell::new(composition.view));
            let draw =
                move |ui: &mut UiContext<'_>, frame: Frame<'_>| (view.borrow_mut())(ui, frame);
            Ok(Decoder {
                runner: Runner::from_view(settings, draw, false),
                timeline,
                next: 0,
            })
        },
        wake,
    )
}

struct Timeline {
    count: u64,
    num: u64,
    den: u64,
}
impl Timeline {
    fn new(count: u64, (num, den): (u64, u64)) -> DecodeResult<Self> {
        let result = Self { count, num, den };
        if count > i64::MAX as u64
            || result.nanos(count) > Duration::MAX.as_nanos()
            || Duration::try_from_secs_f64(count as f64 * den as f64 / num as f64).is_err()
        {
            return Err("composition duration is outside the playback clock range".into());
        }
        Ok(result)
    }
    fn nanos(&self, index: u64) -> u128 {
        (u128::from(index) * u128::from(self.den) * 1_000_000_000 + u128::from(self.num) / 2)
            / u128::from(self.num)
    }
    fn at(&self, index: u64) -> Duration {
        let n = self.nanos(index);
        Duration::new((n / 1_000_000_000) as u64, (n % 1_000_000_000) as u32)
    }
    fn index(&self, at: Duration) -> u64 {
        let guess = at.as_nanos() * u128::from(self.num) / (u128::from(self.den) * 1_000_000_000);
        let index = guess.min(u128::from(self.count - 1)) as u64;
        if index + 1 < self.count && self.at(index + 1) <= at {
            index + 1
        } else {
            index
        }
    }
}

struct Decoder<F: FnMut(&mut UiContext<'_>, Frame)> {
    runner: Runner<F>,
    timeline: Timeline,
    next: u64,
}
impl<F: FnMut(&mut UiContext<'_>, Frame) + Clone + 'static> FrameDecoder for Decoder<F> {
    type Image = Bitmap;
    fn next(&mut self, ctx: &DecodeContext) -> DecodeResult<Option<VideoFrame<Bitmap>>> {
        if ctx.cancelled() || self.next >= self.timeline.count {
            return Ok(None);
        }
        let index = self.next;
        let image = self.runner.render(index)?;
        let bitmap = Bitmap::from_rgba(
            self.runner.settings.width,
            self.runner.settings.height,
            image.into_straight_rgba(),
        )?;
        self.next += 1;
        Ok(Some(VideoFrame {
            image: bitmap,
            duration: self.timeline.at(index + 1) - self.timeline.at(index),
        }))
    }
    fn rewind(&mut self, _: &DecodeContext) -> DecodeResult<()> {
        let clock = VirtualClock::default();
        let view = CompositionView {
            frame: Frame::new(
                0,
                self.runner.settings.frame_count,
                self.runner.settings.fps,
            ),
            theme: self.runner.settings.theme,
            plays: None,
            view: self.runner.source.view().view.clone(),
        };
        self.runner.source = self.runner.settings.source(view, clock.clone());
        self.runner.clock = clock;
        self.next = 0;
        Ok(())
    }
    fn seek(&mut self, time: Duration, ctx: &DecodeContext) -> DecodeResult<Duration> {
        let target = self.timeline.index(time);
        if target < self.next {
            self.rewind(ctx)?;
        }
        while self.next < target && !ctx.cancelled() {
            self.runner.prepare(self.next)?;
            self.next += 1;
        }
        Ok(self.timeline.at(self.next))
    }
    fn duration(&self) -> Option<Duration> {
        Some(self.timeline.at(self.timeline.count))
    }
}
