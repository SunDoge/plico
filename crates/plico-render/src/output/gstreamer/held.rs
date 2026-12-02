// MyGO plugins/render/sink_linux.go at 2b2ff53d (MIT).
use gstreamer::Buffer;
use plico_desktop::CapturedFrame;

/// Only the last distinct image is retained. Its duration is known when the next
/// image arrives. Keep its pixels shared while timestamping the final copies.
pub(super) struct HeldFrames {
    constant_rate: bool,
    pending: Option<(u64, Buffer)>,
    end: u64,
}

impl HeldFrames {
    pub(super) fn new(constant_rate: bool) -> Self {
        Self {
            constant_rate,
            pending: None,
            end: 0,
        }
    }

    pub(super) fn frame<E>(
        &mut self,
        index: u64,
        pixels: CapturedFrame,
        push: &mut impl FnMut(Buffer, u64, u64) -> Result<(), E>,
    ) -> Result<(), E> {
        self.end = index + 1;
        if self.constant_rate {
            return push(Buffer::from_slice(pixels), index, self.end);
        }
        if let Some((_, last)) = &self.pending
            && last.map_readable().expect("owned RAM buffer").as_slice() == pixels.rgba()
        {
            return Ok(());
        }
        if let Some((start, last)) = self.pending.replace((index, Buffer::from_slice(pixels))) {
            push(last, start, index)?;
        }
        Ok(())
    }

    pub(super) fn finish<E>(
        &mut self,
        push: &mut impl FnMut(Buffer, u64, u64) -> Result<(), E>,
    ) -> Result<(), E> {
        if let Some((start, last)) = self.pending.take() {
            // With B-frame reordering the last decoded sample may precede the last displayed one.
            // Timestamp every trailing frame so even these muxers end at the right time.
            for at in start..self.end - 1 {
                push(last.clone(), at, at + 1)?;
            }
            push(last, self.end - 1, self.end)?;
        }
        Ok(())
    }
}
