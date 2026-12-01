// System raster and catalog lookup adapted from MyGO plugins/sfsymbols (MIT, 2b2ff53d).
use crate::{
    Options, Weight, available,
    cache::{Cache, Failure, Shape},
};
use objc2_app_kit::{NSImage, NSImageSymbolConfiguration};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_foundation::NSString;
use plico::Bitmap;
use std::sync::{Mutex, OnceLock};

pub(super) fn names() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let resources = std::path::Path::new(
            "/System/Library/CoreServices/CoreGlyphs.bundle/Contents/Resources/",
        );
        crate::catalog::names(|filename| plist::Value::from_file(resources.join(filename)).ok())
    })
}

pub(super) fn image(name: &str, px: u32, rgba: [u8; 4], options: Options) -> Option<Bitmap> {
    if !available() {
        return None;
    }
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE
        .get_or_init(|| Mutex::new(Cache::new(256.try_into().unwrap(), 512.try_into().unwrap())))
        .lock()
        .unwrap()
        .get(name, px, rgba, options, |shape| {
            objc2::rc::autoreleasepool(|_| draw(shape))
        })
}

fn weight(value: Weight) -> f64 {
    match value {
        Weight::UltraLight => -0.8,
        Weight::Thin => -0.6,
        Weight::Light => -0.4,
        Weight::Regular => 0.,
        Weight::Medium => 0.23,
        Weight::Semibold => 0.3,
        Weight::Bold => 0.4,
        Weight::Heavy => 0.56,
        Weight::Black => 0.62,
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> CGRect {
    CGRect::new(CGPoint::new(x, y), CGSize::new(w, h))
}

fn coverage(image: &CGImage, w: usize, h: usize, dest: CGRect) -> Option<Vec<u8>> {
    let stride = w.checked_mul(4)?;
    let mut data = vec![0u8; stride.checked_mul(h)?];
    let rgb = CGColorSpace::new_device_rgb()?;
    // The context borrows the RGBA buffer only until dropped, before Rust reads it.
    let context = unsafe {
        CGBitmapContextCreate(
            data.as_mut_ptr().cast(),
            w,
            h,
            8,
            stride,
            Some(&rgb),
            CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
        )
    }?;
    CGContext::draw_image(Some(&context), dest, Some(image));
    drop(context);
    Some(data.as_chunks::<4>().0.iter().map(|p| p[3]).collect())
}

fn draw(shape: &Shape) -> Result<Vec<u8>, Failure> {
    let ns_image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(&shape.name),
        None,
    )
    .ok_or(Failure::Missing)?;
    let px = f64::from(shape.px);
    let config = NSImageSymbolConfiguration::configurationWithPointSize_weight(
        px,
        weight(shape.options.weight),
    );
    let configured = ns_image
        .imageWithSymbolConfiguration(&config)
        .ok_or(Failure::Unavailable)?;
    let points = configured.size().width;
    // No proposed rectangle, drawing context, or hints are requested.
    let image = unsafe {
        configured.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)
    }
    .ok_or(Failure::Unavailable)?;
    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    if points <= 0. || w == 0 || h == 0 {
        return Err(Failure::Unavailable);
    }
    let source =
        coverage(&image, w, h, rect(0., 0., w as f64, h as f64)).ok_or(Failure::Unavailable)?;
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    for (i, &alpha) in source.iter().enumerate() {
        if alpha > 0 {
            let (x, y) = (i % w, i / w);
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
    }
    if left == w {
        return Err(Failure::Unavailable);
    }
    let (gw, gh) = ((right - left + 1) as f64, (bottom - top + 1) as f64);
    let mut scale = 0.85 * px / gw.max(gh);
    if shape.options.natural {
        scale = scale.min(0.92 / (1.25 * w as f64 / points));
    }
    // CG positions from the bottom left. The alpha buffer starts at the top.
    let dest = rect(
        (px - gw * scale) / 2. - left as f64 * scale,
        (px - gh * scale) / 2. - (h - 1 - bottom) as f64 * scale,
        w as f64 * scale,
        h as f64 * scale,
    );
    coverage(&image, shape.px as usize, shape.px as usize, dest).ok_or(Failure::Unavailable)
}
