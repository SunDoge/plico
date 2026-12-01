// Image export contracts adapted from MyGO plugins/render/images.go and workers.go (MIT, 2b2ff53d).
use crate::{Composition, Error, Frame, FrameOptions, frames, image_pattern::Pattern};
use image::{
    ExtendedColorType, ImageEncoder,
    codecs::{
        jpeg::JpegEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
};
use plico::UiContext;
use plico_desktop::CapturedFrame;
use std::{
    io::{BufWriter, Write},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

#[derive(Default)]
pub struct ImageOptions {
    pub frames: FrameOptions,
    /// JPEG quality in 1..=100. Zero selects 90.
    pub quality: u8,
    /// Maximum concurrent image encoders, capped by available cores and frame count. Zero uses up to four cores.
    pub workers: usize,
}

/// Export a PNG or JPEG sequence with default quality and automatic encoder parallelism.
pub fn images<F>(
    comp: &mut Composition<F>,
    pattern: impl AsRef<str>,
    frames: FrameOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    images_with_options(
        comp,
        pattern,
        ImageOptions {
            frames,
            ..Default::default()
        },
    )
}

/// Encode frames while the composition continues to draw in order. Each completed frame file is
/// published atomically. A failed export leaves previously completed files in place.
pub fn images_with_options<F>(
    comp: &mut Composition<F>,
    pattern: impl AsRef<str>,
    options: ImageOptions,
) -> Result<(), Error>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    let pattern = Pattern::parse(pattern.as_ref())?;
    let path = pattern.path(options.frames.from);
    let quality = match options.quality {
        0 => 90,
        q @ 1..=100 => q,
        _ => return Err(Error::ImageQuality),
    };
    let format = match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => Format::Jpeg(quality),
        Some("png") => Format::Png {
            transparent: comp.transparent,
        },
        _ => return Err(Error::ImageFormat),
    };
    let to = options.frames.to.unwrap_or(comp.frame_count);
    if options.frames.from >= to || to > comp.frame_count {
        return Err(Error::InvalidRange {
            from: options.frames.from,
            to,
            frames: comp.frame_count,
        });
    }
    let count = usize::try_from(to - options.frames.from).unwrap_or(usize::MAX);
    let cores = thread::available_parallelism().map_or(1, usize::from);
    let requested = if options.workers == 0 {
        4
    } else {
        options.workers
    };
    let workers = requested.min(cores).min(count);
    encode_sequence(
        workers,
        |send| frames(comp, options.frames, send),
        |index, frame| write_frame(&pattern.path(index), format, frame),
    )
}

fn encode_sequence(
    workers: usize,
    render: impl FnOnce(&mut dyn FnMut(u64, CapturedFrame) -> Result<(), Error>) -> Result<(), Error>,
    encode: impl Fn(u64, CapturedFrame) -> Result<(), Error> + Sync,
) -> Result<(), Error> {
    let cancelled = AtomicBool::new(false);
    let first_error = Mutex::new(None);
    thread::scope(|scope| {
        let (sender, receiver) = crossbeam_channel::bounded(workers);
        for _ in 0..workers {
            let receiver = receiver.clone();
            let (cancelled, first_error, encode) = (&cancelled, &first_error, &encode);
            thread::Builder::new()
                .name("plico-image-encoder".into())
                .spawn_scoped(scope, move || {
                    for (index, frame) in receiver {
                        if !cancelled.load(Ordering::Acquire)
                            && let Err(error) = encode(index, frame)
                        {
                            first_error.lock().unwrap().get_or_insert(error);
                            cancelled.store(true, Ordering::Release);
                        }
                    }
                })
                .map_err(|source| Error::ImageWorker { source })?;
        }
        drop(receiver);
        let result = render(&mut |index, frame| {
            if let Some(error) = first_error.lock().unwrap().take() {
                return Err(error);
            }
            sender
                .send((index, frame))
                .expect("image encoders live until the sender is dropped");
            Ok(())
        });
        if result.is_err() {
            cancelled.store(true, Ordering::Release);
        }
        result
    })?;
    first_error.into_inner().unwrap().map_or(Ok(()), Err)
}

#[derive(Clone, Copy)]
enum Format {
    Png { transparent: bool },
    Jpeg(u8),
}

fn write_frame(path: &Path, format: Format, frame: CapturedFrame) -> Result<(), Error> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let io = |operation, source| Error::Io {
        operation,
        path: path.to_owned(),
        source,
    };
    std::fs::create_dir_all(dir).map_err(|e| io("create image directory", e))?;
    let mut temporary = tempfile::NamedTempFile::new_in(dir).map_err(|e| io("create image", e))?;
    let (w, h) = (frame.width(), frame.height());
    {
        let mut output = BufWriter::with_capacity(65536, temporary.as_file_mut());
        let encoded = match format {
            Format::Png { transparent: true } => PngEncoder::new_with_quality(
                &mut output,
                CompressionType::Fast,
                FilterType::Adaptive,
            )
            .write_image(&frame.into_straight_rgba(), w, h, ExtendedColorType::Rgba8),
            _ => {
                // Over black, straight RGB × alpha equals the captured premultiplied RGB.
                let mut rgb = frame.into_rgba();
                for i in 0..rgb.len() / 4 {
                    rgb.copy_within(i * 4..i * 4 + 3, i * 3);
                }
                rgb.truncate(rgb.len() / 4 * 3);
                match format {
                    Format::Jpeg(quality) => JpegEncoder::new_with_quality(&mut output, quality)
                        .write_image(&rgb, w, h, ExtendedColorType::Rgb8),
                    Format::Png { .. } => PngEncoder::new_with_quality(
                        &mut output,
                        CompressionType::Fast,
                        FilterType::Adaptive,
                    )
                    .write_image(&rgb, w, h, ExtendedColorType::Rgb8),
                }
            }
        };
        encoded.map_err(|source| Error::ImageEncode {
            path: path.to_owned(),
            source,
        })?;
        output.flush().map_err(|e| io("flush encoded image", e))?;
    }
    temporary
        .persist(path)
        .map_err(|e| io("publish image", e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    fn frame() -> CapturedFrame {
        CapturedFrame::from_premultiplied_rgba(1, 1, vec![80, 20, 10, 100]).unwrap()
    }

    #[test]
    fn opaque_png_composites_over_black_and_jpeg_quality_changes_real_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.png");
        write_frame(&path, Format::Png { transparent: false }, frame()).unwrap();
        assert_eq!(
            image::open(&path).unwrap().to_rgba8().get_pixel(0, 0).0,
            [80, 20, 10, 255]
        );
        let pixels: Vec<_> = (0..64 * 64u32)
            .flat_map(|i| [(i * 47) as u8, (i * 99) as u8, (i * 31) as u8, 255])
            .collect();
        let mut sizes = Vec::new();
        for quality in [8, 98] {
            let path = dir.path().join(format!("{quality}.jpg"));
            write_frame(
                &path,
                Format::Jpeg(quality),
                CapturedFrame::from_premultiplied_rgba(64, 64, pixels.clone()).unwrap(),
            )
            .unwrap();
            assert_eq!(image::open(&path).unwrap().width(), 64);
            sizes.push(path.metadata().unwrap().len());
        }
        assert!(sizes[1] > sizes[0]);
    }

    #[test]
    fn workers_overlap_and_complete_before_returning() {
        let barrier = Barrier::new(2);
        let done = Mutex::new(Vec::new());
        encode_sequence(
            2,
            |send| {
                send(0, frame())?;
                send(1, frame())
            },
            |i, _| {
                barrier.wait();
                done.lock().unwrap().push(i);
                Ok(())
            },
        )
        .unwrap();
        let mut done = done.into_inner().unwrap();
        done.sort();
        assert_eq!(done, [0, 1]);
    }

    #[test]
    fn worker_failure_is_returned_even_after_the_last_frame_is_submitted() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, b"keep").unwrap();
        for path in [file.join("child.png"), dir.path().to_owned()] {
            let err = encode_sequence(
                2,
                |send| send(0, frame()),
                |_, frame| write_frame(&path, Format::Jpeg(90), frame),
            )
            .unwrap_err();
            assert!(
                matches!(err, Error::Io {path:ref failed,..} if failed==&path),
                "{err}"
            );
        }
        assert_eq!(std::fs::read(file).unwrap(), b"keep");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
