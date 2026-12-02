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
            .get_or_init(|| self.pixels().as_chunks::<4>().0.iter().all(|p| p[3] == 255))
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
