//! CoreText vertical forms plus native CTFramesetter vertical-rl line breaking.
use super::*;
use crate::vertical::{Bitmap, Request as VerticalRequest};
use objc2_core_foundation::{CGRect, CGSize};
use objc2_core_graphics::{CGContext, CGPath};
use objc2_core_text::{
    CTFrameProgression, CTFramesetter, kCTFrameProgressionAttributeName,
    kCTVerticalFormsAttributeName,
};

pub(crate) fn rasterize(request: &VerticalRequest<'_>) -> Result<Bitmap> {
    let native = Request::new(request.text)
        .family(family_or_system(request.family))
        .size(request.size)
        .style(FontStyle {
            weight: FontWeight::from_css(f64::from(request.weight))?,
            italic: false,
        });
    let (_font, attributed) = Line::attributed_text(&native, &[], true)?;
    let units = request.text.encode_utf16().count();
    // SAFETY: The mutable string is newly owned. Native attributes are retained,
    // cover the validated UTF-16 range, and remain immutable during framesetting.
    let frame = unsafe {
        CFMutableAttributedString::set_attribute(
            Some(&attributed),
            CFRange::new(0, units as isize),
            Some(kCTVerticalFormsAttributeName),
            Some(CFBoolean::new(true)),
        );
        let setter = CTFramesetter::with_attributed_string(&attributed);
        let path = CGPath::with_rect(
            CGRect {
                origin: CGPoint { x: 0., y: 0. },
                size: CGSize {
                    width: request.bounds[0],
                    height: request.bounds[1],
                },
            },
            std::ptr::null(),
        );
        let progression = CFNumber::new_i32(CTFrameProgression::RightToLeft.0 as i32);
        let attrs =
            CFDictionary::from_slices(&[kCTFrameProgressionAttributeName], &[&*progression]);
        setter.frame(
            CFRange::new(0, units as isize),
            &path,
            Some(attrs.as_opaque()),
        )
    };
    // CTFrame reports truncation directly; never silently export the visible prefix.
    let visible = unsafe { frame.visible_string_range() };
    let fits = visible.location == 0 && visible.length == units as isize;
    let width = (request.bounds[0] * request.scale).ceil() as u32;
    let height = (request.bounds[1] * request.scale).ceil() as u32;
    let mut rgba = vec![0_u8; width as usize * height as usize * 4];
    // SAFETY: Storage is exactly width*height*4 and not touched until CGContext
    // is released. The frame owns its fonts, strings and paths while drawing.
    let context = unsafe { super::drawing::text_bitmap(&mut rgba, [width, height])? };
    let ctx = Some(&*context);
    CGContext::scale_ctm(ctx, request.scale, request.scale);
    let c = request.color.map(|n| f64::from(n) / 255.);
    CGContext::set_rgb_fill_color(ctx, c[0], c[1], c[2], c[3]);
    unsafe {
        frame.draw(&context);
    }
    CGContext::flush(ctx);
    drop(context);
    Ok(Bitmap::from_premultiplied([width, height], rgba, fits))
}
