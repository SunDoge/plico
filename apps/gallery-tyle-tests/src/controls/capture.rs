//! Keep the captured pixels in Rust. Scripts only transfer metadata or a region.
use super::*;
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame, GoldenTolerance};
use std::path::PathBuf;

thread_local! {
    static SESSION: RefCell<CaptureSession> = RefCell::default();
    static FRAME: RefCell<Option<CapturedFrame>> = const { RefCell::new(None) };
    static SAVED: RefCell<[Option<CapturedFrame>; 4]> = RefCell::default();
    static SCRATCH: RefCell<Option<tempfile::TempDir>> = const { RefCell::new(None) };
}

pub(super) fn clear() {
    SESSION.set(Default::default());
    FRAME.set(None);
    SCRATCH.set(None);
}

#[derive(tyle::Tyle)]
pub struct Screenshot {
    width: u32,
    height: u32,
    byte_count: i64,
    changed: bool,
}

#[tyle::export]
pub fn screenshot(scale: f64) -> Screenshot {
    assert!(scale.is_finite() && scale > 0.);
    let frame = UI.with_borrow_mut(|ui| {
        let t = ui.as_mut().unwrap();
        let (width, height) = t.viewport_size();
        let frame = SESSION
            .with_borrow_mut(|session| {
                session.render_with_text(
                    &mut t.source,
                    &mut t.text,
                    CaptureOptions {
                        width,
                        height,
                        scale,
                        settle_passes: 0,
                    },
                )
            })
            .expect("offscreen capture");
        t.frame();
        frame
    });
    let (width, height) = (frame.width(), frame.height());
    let bytes = frame.rgba().len() as i64;
    let changed = FRAME.with_borrow_mut(|last| {
        let changed = last.as_ref().is_none_or(|prev| {
            prev.width() != width || prev.height() != height || prev.rgba() != frame.rgba()
        });
        *last = Some(frame);
        changed
    });
    Screenshot {
        width,
        height,
        byte_count: bytes,
        changed,
    }
}

fn with_frame<R>(read: impl FnOnce(&CapturedFrame) -> R) -> R {
    FRAME.with_borrow(|frame| read(frame.as_ref().expect("call screenshot first")))
}

#[tyle::export]
pub fn pixels(x: u32, y: u32, width: u32, height: u32) -> Vec<u32> {
    with_frame(|frame| {
        assert!(width > 0 && height > 0);
        assert!(x.checked_add(width).is_some_and(|end| end <= frame.width()));
        assert!(
            y.checked_add(height)
                .is_some_and(|end| end <= frame.height())
        );
        let stride = frame.width() as usize * 4;
        let mut result = Vec::with_capacity(width as usize * height as usize * 4);
        for row in y..y + height {
            let start = row as usize * stride + x as usize * 4;
            result.extend(
                frame.rgba()[start..start + width as usize * 4]
                    .iter()
                    .copied()
                    .map(u32::from),
            );
        }
        result
    })
}

fn path(name: &str, reference: bool) -> PathBuf {
    let path = std::path::Path::new(name);
    assert!(
        path.components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
    );
    if reference {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("gpu/references")
            .join(path)
    } else if let Some(out) =
        std::env::var_os("GALLERY_OUTPUT").filter(|_| std::env::var_os("GALLERY_RECIPE").is_some())
    {
        PathBuf::from(out).join(path)
    } else {
        SCRATCH.with_borrow_mut(|s| {
            s.get_or_insert_with(|| tempfile::tempdir().unwrap())
                .path()
                .join(path)
        })
    }
}

#[tyle::export]
pub fn write_png(name: String) {
    with_frame(|frame| frame.write_golden(path(&name, false)).unwrap());
}

#[tyle::export]
pub fn png_dimensions(name: String) -> Vec<u32> {
    let bytes = std::fs::read(path(&name, false)).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    bytes[16..24]
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(u32::from_be_bytes)
        .collect()
}

#[tyle::export]
pub fn golden_error(name: String, reference: bool, channel: u32, per_mille: u32) -> String {
    let tolerance = GoldenTolerance {
        channel: channel.try_into().unwrap(),
        per_mille: per_mille.try_into().unwrap(),
    };
    with_frame(|frame| {
        frame
            .match_golden(path(&name, reference), tolerance)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default()
    })
}

#[tyle::export]
pub fn pixel_index(position: f64, round_up: bool) -> u32 {
    assert!(position.is_finite() && (0.0..=f64::from(u32::MAX)).contains(&position));
    if round_up {
        position.ceil() as u32
    } else {
        position.floor() as u32
    }
}

#[tyle::export]
pub fn pixel_position(index: u32) -> f64 {
    f64::from(index)
}

#[tyle::export]
pub fn capture_scale() -> f64 {
    std::env::var("GALLERY_SCALE").map_or(1., |v| v.parse().expect("numeric capture scale"))
}

#[tyle::export]
pub fn write_bounds(role: String) {
    let rows: Vec<_> = controls_by_role(role).into_iter().map(|node| {
        serde_json::json!({
            "label": node.label,
            "bounds": {"left": node.left, "top": node.top, "right": node.right, "bottom": node.bottom}
        })
    }).collect();
    std::fs::write(
        path("bounds.json", false),
        serde_json::to_vec(&rows).unwrap(),
    )
    .unwrap();
}

// Fixed-size slots keep full-resolution comparisons out of the script heap.
#[tyle::export]
pub fn save_frame(slot: u32) {
    SAVED.with_borrow_mut(|frames| frames[slot as usize] = Some(with_frame(Clone::clone)));
}

/// A threshold of zero compares RGBA exactly. Positive thresholds compare RGB only.
#[tyle::export]
pub fn changed_pixels(slot: u32, x: u32, y: u32, width: u32, height: u32, threshold: u32) -> u32 {
    SAVED.with_borrow(|frames| {
        let saved = frames[slot as usize]
            .as_ref()
            .expect("call save_frame first");
        with_frame(|frame| {
            assert_eq!(
                (saved.width(), saved.height()),
                (frame.width(), frame.height())
            );
            assert!(width > 0 && height > 0 && width <= frame.width() && height <= frame.height());
            assert!(x <= frame.width() - width && y <= frame.height() - height);
            let mut count = 0;
            for row in y..y + height {
                let start = (row as usize * frame.width() as usize + x as usize) * 4;
                let range = start..start + width as usize * 4;
                let a = frame.rgba()[range.clone()].as_chunks::<4>().0;
                let b = saved.rgba()[range].as_chunks::<4>().0;
                for (current, previous) in a.iter().zip(b) {
                    let changed = if threshold == 0 {
                        current != previous
                    } else {
                        (0..3).any(|i| u32::from(current[i].abs_diff(previous[i])) > threshold)
                    };
                    if changed {
                        count += 1;
                    }
                }
            }
            count
        })
    })
}

#[tyle::export]
pub fn rgb_distance(x: f64, y: f64, base_x: f64, base_y: f64) -> f64 {
    with_frame(|frame| {
        let pixel = |px: f64, py: f64| {
            let px = pixel_index(px, false);
            let py = pixel_index(py, false);
            assert!(px < frame.width() && py < frame.height());
            (py as usize * frame.width() as usize + px as usize) * 4
        };
        let a = pixel(x, y);
        let b = pixel(base_x, base_y);
        f64::from(
            (0..3)
                .map(|i| frame.rgba()[a + i].abs_diff(frame.rgba()[b + i]))
                .max()
                .unwrap(),
        )
    })
}

pub(crate) fn reset_snapshots() {
    SAVED.set(Default::default());
}

#[tyle::export]
pub fn polar_distance(cx: f64, cy: f64, degrees: f64, radius: f64, bx: f64, by: f64) -> f64 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    rgb_distance(cx + sin * radius, cy - cos * radius, bx, by)
}

#[tyle::export]
pub fn count_rgb(x: u32, y: u32, width: u32, height: u32, rgb: u32, tolerance: u32) -> f64 {
    let [_, r, g, b] = rgb.to_be_bytes();
    with_frame(|frame| {
        assert!(width <= frame.width() && height <= frame.height());
        assert!(x <= frame.width() - width && y <= frame.height() - height);
        let mut count = 0;
        for row in y..y + height {
            let start = (row as usize * frame.width() as usize + x as usize) * 4;
            for pixel in frame.rgba()[start..start + width as usize * 4]
                .as_chunks::<4>()
                .0
            {
                if [r, g, b]
                    .iter()
                    .zip(pixel)
                    .all(|(v, p)| u32::from(v.abs_diff(*p)) <= tolerance)
                {
                    count += 1;
                }
            }
        }
        f64::from(count)
    })
}

#[tyle::export]
pub fn rgb_bounds(rgb: u32) -> Vec<f64> {
    let [_, r, g, b] = rgb.to_be_bytes();
    with_frame(|frame| {
        let width = frame.width() as usize;
        let (mut left, mut top, mut right, mut bottom) = (width, frame.height() as usize, 0, 0);
        for (i, pixel) in frame.rgba().as_chunks::<4>().0.iter().enumerate() {
            if pixel[..3] == [r, g, b] {
                let (x, y) = (i % width, i / width);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x);
                bottom = bottom.max(y);
            }
        }
        assert!(left <= right && top <= bottom, "missing color {rgb:#x}");
        [left, top, right, bottom].map(|n| n as f64).to_vec()
    })
}

/// Horizontal extent of pixels whose chosen channel differs from the top-left sample.
#[tyle::export]
pub fn channel_extent(
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    channel: u32,
    threshold: u32,
) -> i64 {
    with_frame(|frame| {
        assert!(
            channel < 4
                && width > 0
                && height > 0
                && width <= frame.width()
                && height <= frame.height()
        );
        assert!(x <= frame.width() - width && y <= frame.height() - height);
        let offset =
            |row: u32| (row as usize * frame.width() as usize + x as usize) * 4 + channel as usize;
        let background = frame.rgba()[offset(y)];
        let (mut first, mut last) = (width, 0);
        for row in y..y + height {
            let start = offset(row);
            for dx in 0..width {
                if u32::from(frame.rgba()[start + dx as usize * 4].abs_diff(background)) > threshold
                {
                    first = first.min(dx);
                    last = last.max(dx);
                }
            }
        }
        i64::from(last) - i64::from(first)
    })
}
