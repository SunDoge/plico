//! Keep the captured pixels in Rust. Scripts only transfer metadata or a region.
use super::*;
use plico_desktop::{CaptureOptions, CaptureSession, CapturedFrame, GoldenTolerance};
use std::path::PathBuf;

thread_local! {
    static SESSION: RefCell<CaptureSession> = RefCell::default();
    static FRAME: RefCell<Option<CapturedFrame>> = const { RefCell::new(None) };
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
