//! Decoded streaming images, following MyGO ui/bitmap.go (MIT, 2b2ff53d).
use linebender_resource_handle::Blob;
use snafu::Snafu;
use std::sync::{Arc, OnceLock};

/// A shared snapshot of tightly packed, straight-alpha RGBA8 pixels.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Bitmap(#[cfg_attr(feature = "archive", rkyv(with = rkyv::with::Unshare))] Arc<Frame>);

#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Frame {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    #[serde(skip)]
    #[cfg_attr(feature = "archive", rkyv(with = rkyv::with::Skip))]
    blob_id: OnceLock<u64>,
    #[serde(skip)]
    #[cfg_attr(feature = "archive", rkyv(with = rkyv::with::Skip))]
    opaque: OnceLock<bool>,
}
impl AsRef<[u8]> for Frame {
    fn as_ref(&self) -> &[u8] {
        &self.pixels
    }
}

#[derive(Debug, Snafu)]
#[snafu(display("invalid {width} × {height} RGBA8 bitmap with {bytes} bytes"))]
pub struct BitmapError {
    width: u32,
    height: u32,
    bytes: usize,
}

impl Bitmap {
    /// Take ownership of the decoded buffer without copying or encoding it.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> Result<Self, BitmapError> {
        if !valid_size(width, height, pixels.len()) {
            return Err(BitmapError {
                width,
                height,
                bytes: pixels.len(),
            });
        }
        Ok(Self(Arc::new(Frame {
            width,
            height,
            pixels,
            blob_id: OnceLock::new(),
            opaque: OnceLock::new(),
        })))
    }
    /// Replace this frame. Other clones and previously recorded scenes retain their original pixels.
    pub fn update_rgba(
        &mut self,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Result<(), BitmapError> {
        *self = Self::from_rgba(width, height, pixels)?;
        Ok(())
    }
    pub fn dimensions(&self) -> [u32; 2] {
        [self.0.width, self.0.height]
    }
    pub fn pixels(&self) -> &[u8] {
        &self.0.pixels
    }
    /// Recover the pixel allocation when no other snapshot or renderer resource
    /// shares it. On failure, return the original bitmap.
    pub fn try_into_rgba(self) -> Result<Vec<u8>, Self> {
        Arc::try_unwrap(self.0)
            .map(|frame| frame.pixels)
            .map_err(Self)
    }
    #[doc(hidden)]
    pub fn valid(&self) -> bool {
        valid_size(self.0.width, self.0.height, self.0.pixels.len())
    }
    pub(crate) fn same_frame(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    #[doc(hidden)]
    pub fn opaque(&self) -> bool {
        *self
            .0
            .opaque
            .get_or_init(|| all_alpha_opaque(self.pixels()))
    }
    /// Stable immutable resource identity, allocated in the renderer's normal blob namespace.
    #[doc(hidden)]
    pub fn pixel_blob(&self) -> Blob<u8> {
        let id = self
            .0
            .blob_id
            .get_or_init(|| Blob::new(self.0.clone()).id());
        Blob::from_raw_parts(self.0.clone(), *id)
    }
}

fn all_alpha_opaque(pixels: &[u8]) -> bool {
    // Larger reductions let the compiler vectorize the scan over video frames.
    // Check each block before moving on so translucent images still exit early.
    let (blocks, remaining) = pixels.as_chunks::<1024>();
    let (small_blocks, tail) = remaining.as_chunks::<64>();
    blocks.iter().all(opaque_block)
        && small_blocks.iter().all(opaque_block)
        && tail.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255)
}

#[inline]
fn opaque_block<const N: usize>(block: &[u8; N]) -> bool {
    const ALPHA: u64 = 0xff00_0000_ff00_0000;
    block
        .as_chunks::<8>()
        .0
        .iter()
        .fold(ALPHA, |mask, word| mask & u64::from_le_bytes(*word))
        == ALPHA
}
impl std::fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bitmap")
            .field("dimensions", &self.dimensions())
            .finish_non_exhaustive()
    }
}
impl PartialEq for Bitmap {
    fn eq(&self, other: &Self) -> bool {
        self.same_frame(other)
            || self.dimensions() == other.dimensions() && self.pixels() == other.pixels()
    }
}
fn valid_size(width: u32, height: u32, bytes: usize) -> bool {
    width > 0
        && height > 0
        && u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|n| n.checked_mul(4))
            == Some(bytes as u64)
}

#[cfg(test)]
mod tests {
    use super::{Bitmap, all_alpha_opaque};

    #[test]
    fn opaque_scan_checks_every_alpha_and_ignores_color_bytes() {
        for width in (1..=66).chain([255, 256, 257, 511, 512, 513]) {
            let mut pixels: Vec<u8> = (0..width)
                .flat_map(|i| [i as u8, 255 - i as u8, 170, 255])
                .collect();
            assert!(all_alpha_opaque(&pixels));
            for pixel in 0..width {
                let alpha = pixel * 4 + 3;
                pixels[alpha] = 254;
                assert!(!all_alpha_opaque(&pixels), "width {width}, pixel {pixel}");
                pixels[alpha] = 255;
            }
        }
    }

    #[test]
    #[ignore = "release benchmark"]
    fn profile_uncached_bitmap_opacity() {
        use std::{hint::black_box, time::Instant};
        for (width, height) in [(1920, 1080), (3840, 2160)] {
            let mut pixels = [30, 120, 230, 255].repeat((width * height) as usize);
            let mut samples = Vec::with_capacity(160);
            for frame in 0..180 {
                let bitmap = Bitmap::from_rgba(width, height, pixels).unwrap();
                let start = Instant::now();
                assert!(black_box(&bitmap).opaque());
                let elapsed = start.elapsed();
                pixels = bitmap.try_into_rgba().unwrap();
                if frame >= 20 {
                    samples.push(elapsed);
                }
            }
            samples.sort_unstable();
            eprintln!(
                "{width}x{height} alpha scan p50 {:?}, p95 {:?}",
                samples[80], samples[152]
            );
        }
    }

    #[test]
    fn pixels_can_be_reclaimed_after_the_renderer_releases_its_blob() {
        let bitmap = Bitmap::from_rgba(1, 1, vec![11, 22, 33, 255]).unwrap();
        assert!(bitmap.opaque());
        let allocation = bitmap.pixels().as_ptr();
        let blob = bitmap.pixel_blob();
        let id = blob.id();
        let bitmap = bitmap.try_into_rgba().unwrap_err();
        assert_eq!(bitmap.pixels(), &[11, 22, 33, 255]);
        drop(blob);
        let mut pixels = bitmap.try_into_rgba().unwrap();
        assert_eq!(pixels.as_ptr(), allocation);
        pixels[0] = 99;
        pixels[3] = 128;
        let next = Bitmap::from_rgba(1, 1, pixels).unwrap();
        assert_ne!(next.pixel_blob().id(), id);
        assert!(!next.opaque());
        assert_eq!(next.pixels(), &[99, 22, 33, 128]);
    }
}
