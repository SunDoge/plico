//! Thread-local immutable CoreGraphics resources, like MyGO's retained sRGB space.
use super::{Error, Result};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo, CGImageByteOrderInfo,
    kCGColorSpaceSRGB,
};
use std::cell::OnceCell;

thread_local! {
    // No cross-thread native ownership or process-global teardown ordering.
    // Failed creation leaves the cell empty, permitting a later retry.
    static SRGB: OnceCell<CFRetained<CGColorSpace>> = const { OnceCell::new() };
}

fn with_srgb<T>(draw: impl FnOnce(&CGColorSpace) -> Result<T>) -> Result<T> {
    SRGB.with(|slot| {
        if slot.get().is_none() {
            // SAFETY: CoreGraphics exports an immutable standard-space name.
            let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
                .ok_or(Error::Allocation)?;
            // This thread has exclusive initialization; creation has no callback.
            let _ = slot.set(space);
        }
        // Borrow instead of retaining/releasing a local native owner per raster.
        // A created CGContext independently retains its color space.
        draw(slot.get().expect("initialized sRGB color space"))
    })
}

/// An sRGB bitmap for grayscale-antialiased text. The caller still chooses
/// the coordinate system and subpixel placement for each writing direction.
///
/// # Safety
/// Do not access, move or free the pixel storage until every reference to
/// the returned Core Graphics context has been released.
pub(super) unsafe fn text_bitmap(
    pixels: &mut [u8],
    [width, height]: [u32; 2],
) -> Result<CFRetained<CGContext>> {
    let width = width as usize;
    let height = height as usize;
    let stride = width.checked_mul(4).ok_or(Error::InvalidRequest)?;
    if stride.checked_mul(height) != Some(pixels.len()) {
        return Err(Error::InvalidRequest);
    }
    let context = with_srgb(|space| {
        // SAFETY: Length and stride were checked. The caller guarantees
        // exclusive, stable storage for the lifetime of this context.
        unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                stride,
                Some(space),
                CGImageAlphaInfo::PremultipliedLast.0 | CGImageByteOrderInfo::Order32Big.0,
            )
        }
        .ok_or(Error::Allocation)
    })?;
    let ctx = Some(&*context);
    CGContext::set_allows_antialiasing(ctx, true);
    CGContext::set_should_antialias(ctx, true);
    CGContext::set_allows_font_smoothing(ctx, false);
    CGContext::set_should_smooth_fonts(ctx, false);
    Ok(context)
}
