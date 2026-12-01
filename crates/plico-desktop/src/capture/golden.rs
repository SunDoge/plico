//! Reference PNG comparison adapted from MyGO ui/golden/golden.go (MIT,
//! 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc; see the repository licenses/MyGo-MIT.txt).
use super::{CaptureError, CapturedFrame};
use snafu::Snafu;
use std::path::{Path, PathBuf};

/// Maximum channel difference and permitted differing pixels per thousand.
/// The default requires identical physical pixels.
#[derive(Clone, Copy, Debug, Default)]
pub struct GoldenTolerance {
    pub channel: u8,
    pub per_mille: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PixelDiff {
    pub different: u64,
    pub total: u64,
}

#[derive(Debug, Snafu)]
pub enum GoldenError {
    #[snafu(display("pixel tolerance must be between 0 and 1000 per mille"))]
    InvalidTolerance,
    #[snafu(display("cannot load reference PNG {}: {source}", path.display()))]
    Reference {
        path: PathBuf,
        source: image::ImageError,
    },
    #[snafu(display("cannot create golden image {}: {source}", path.display()))]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[snafu(display("cannot encode golden image {}: {source}", path.display()))]
    Encode { path: PathBuf, source: CaptureError },
    #[snafu(display("{different} of {total} pixels differ from {}; captured frame: {}", reference.display(), actual.display()))]
    Mismatch {
        different: u64,
        total: u64,
        reference: PathBuf,
        actual: PathBuf,
    },
}

impl CapturedFrame {
    /// Compare premultiplied RGBA8. The area outside the overlap counts as different.
    pub fn pixel_diff(&self, other: &Self, channel: u8) -> PixelDiff {
        let total =
            u64::from(self.width.max(other.width)) * u64::from(self.height.max(other.height));
        let width = self.width.min(other.width) as usize;
        let height = self.height.min(other.height) as usize;
        let mut different = total - width as u64 * height as u64;
        for (a, b) in self
            .rgba
            .chunks_exact(self.width as usize * 4)
            .zip(other.rgba.chunks_exact(other.width as usize * 4))
        {
            for (a, b) in a[..width * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .zip(b[..width * 4].as_chunks::<4>().0)
            {
                if a.iter().zip(b).any(|(&x, &y)| x.abs_diff(y) > channel) {
                    different += 1;
                }
            }
        }
        PixelDiff { different, total }
    }

    /// Create or replace a reference PNG atomically. The caller chooses when to update.
    pub fn write_golden(&self, path: impl AsRef<Path>) -> Result<(), GoldenError> {
        let path = path.as_ref();
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let io = |source| GoldenError::File {
            path: path.into(),
            source,
        };
        std::fs::create_dir_all(dir).map_err(io)?;
        let tmp = tempfile::NamedTempFile::new_in(dir).map_err(io)?;
        self.write_png(tmp.path())
            .map_err(|source| GoldenError::Encode {
                path: path.into(),
                source,
            })?;
        tmp.persist(path).map_err(|e| io(e.error))?;
        Ok(())
    }

    /// Compare a reference PNG. On mismatch preserve the reference and write a sibling
    /// `*.got.png` containing the actual frame.
    pub fn match_golden(
        &self,
        path: impl AsRef<Path>,
        tolerance: GoldenTolerance,
    ) -> Result<(), GoldenError> {
        if tolerance.per_mille > 1000 {
            return Err(GoldenError::InvalidTolerance);
        }
        let path = path.as_ref();
        let load_error = |source| GoldenError::Reference {
            path: path.into(),
            source,
        };
        let file = std::fs::File::open(path).map_err(|e| load_error(e.into()))?;
        let img =
            image::ImageReader::with_format(std::io::BufReader::new(file), image::ImageFormat::Png)
                .decode()
                .map_err(load_error)?
                .into_rgba8();
        let (width, height) = img.dimensions();
        let mut rgba = img.into_raw();
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            for c in &mut pixel[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
        let diff = self.pixel_diff(
            &Self {
                width,
                height,
                rgba: rgba.into(),
            },
            tolerance.channel,
        );
        if u128::from(diff.different) * 1000
            <= u128::from(diff.total) * u128::from(tolerance.per_mille)
        {
            return Ok(());
        }
        let actual = path.with_extension("got.png");
        self.write_golden(&actual)?;
        Err(GoldenError::Mismatch {
            different: diff.different,
            total: diff.total,
            reference: path.into(),
            actual,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_and_coverage_thresholds_are_inclusive() {
        let reference =
            CapturedFrame::from_premultiplied_rgba(2, 2, [90, 20, 45, 128].repeat(4)).unwrap();
        let mut actual = reference.clone();
        std::sync::Arc::make_mut(&mut actual.rgba)[1] += 10;
        assert_eq!(
            reference.pixel_diff(&actual, 9),
            PixelDiff {
                different: 1,
                total: 4
            }
        );
        assert_eq!(reference.pixel_diff(&actual, 10).different, 0);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/alpha.png");
        reference.write_golden(&path).unwrap();
        reference
            .match_golden(&path, GoldenTolerance::default())
            .unwrap();
        actual
            .match_golden(
                &path,
                GoldenTolerance {
                    channel: 9,
                    per_mille: 250,
                },
            )
            .unwrap();
        assert!(matches!(
            actual.match_golden(
                &path,
                GoldenTolerance {
                    channel: 9,
                    per_mille: 249
                }
            ),
            Err(GoldenError::Mismatch {
                different: 1,
                total: 4,
                ..
            })
        ));
        actual
            .match_golden(path.with_extension("got.png"), GoldenTolerance::default())
            .unwrap();
        reference
            .match_golden(path, GoldenTolerance::default())
            .unwrap();
    }

    #[test]
    fn crossed_extents_compare_the_bounding_rectangle() {
        let tall = CapturedFrame::from_premultiplied_rgba(2, 3, vec![255; 24]).unwrap();
        let wide = CapturedFrame::from_premultiplied_rgba(3, 2, vec![255; 24]).unwrap();
        assert_eq!(
            tall.pixel_diff(&wide, 255),
            PixelDiff {
                different: 5,
                total: 9
            }
        );
    }
}
