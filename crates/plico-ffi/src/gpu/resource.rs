use super::{rgba_size, with_gpu};
use crate::{
    abi::{input, output, utf8},
    error::{Error, argument, boundary, host},
};
use kurbo::BezPath;
use peniko::{ImageAlphaType, ImageData};
use plico_renderer::{ShaderEffectId, ShaderEffectSource, image::rgba8_image};
use plico_text::ParagraphRequest;
use std::sync::Arc;

pub(super) enum Resource {
    Text(Arc<ParagraphRequest>),
    Image(ImageData),
    Svg(plico_renderer::svg::SvgImage),
    Shader(ShaderEffectId, ShaderEffectSource),
    Path(BezPath),
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_svg_create_v1(
    gpu: u64,
    source: *const u8,
    len: usize,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        with_gpu(gpu, |gpu| {
            let svg = plico_renderer::svg::SvgImage::parse(unsafe { utf8(source, len)? })
                .map_err(host)?;
            let key = gpu.insert(Resource::Svg(svg))?;
            unsafe { out.write(key) };
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn plico_resource_destroy_v1(gpu: u64, key: u64) -> i32 {
    boundary(|| {
        with_gpu(gpu, |gpu| {
            if gpu.resources.remove(&key).is_none()
                && !gpu.device.as_mut().is_some_and(|d| d.remove(key))
            {
                return Err(Error::Closed);
            }
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_image_create_v1(
    gpu: u64,
    width: u32,
    height: u32,
    pixels: *const u8,
    len: usize,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        if len != rgba_size(width, height)? {
            return Err(argument("expected tightly packed RGBA8 pixels"));
        }
        with_gpu(gpu, |gpu| {
            let bytes = unsafe { input(pixels, len)? };
            let image = rgba8_image(
                [width, height],
                ImageAlphaType::Alpha,
                bytes.to_vec().into(),
            );
            let key = gpu.insert(Resource::Image(image))?;
            unsafe { out.write(key) };
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_shader_create_v1(
    gpu: u64,
    wgsl: *const u8,
    len: usize,
    mode: u32,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        let source = unsafe { utf8(wgsl, len)? };
        with_gpu(gpu, |gpu| {
            let shader = match mode {
                0 => ShaderEffectSource::new(source),
                1 => ShaderEffectSource::with_backdrop(source, true),
                2 => ShaderEffectSource::new_module(source),
                _ => return Err(argument("unknown WGSL interface")),
            }
            .map_err(host)?;
            let key = gpu.insert(Resource::Shader(ShaderEffectId::new(), shader))?;
            unsafe { out.write(key) };
            Ok(())
        })
    })
}

#[repr(C)]
pub struct PathElement {
    verb: u32,
    xy: [f32; 6],
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_path_create_v1(
    gpu: u64,
    elements: *const PathElement,
    count: usize,
    out: *mut u64,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        if !(1..=1_048_576).contains(&count) {
            return Err(argument("invalid path length"));
        }
        let elements = unsafe { input(elements, count)? };
        let mut path = BezPath::new();
        let mut open = false;
        for (index, el) in elements.iter().enumerate() {
            let invalid = |reason| Error::Invalid {
                kind: "path element",
                index,
                reason,
            };
            if !open && el.verb != 0 {
                return Err(invalid("expected move-to"));
            }
            if !el.xy.iter().all(|v| v.is_finite()) {
                return Err(invalid("invalid path coordinate"));
            }
            let [x, y, x1, y1, x2, y2] = el.xy.map(f64::from);
            match el.verb {
                0 => path.move_to((x, y)),
                1 => path.line_to((x, y)),
                2 => path.quad_to((x, y), (x1, y1)),
                3 => path.curve_to((x, y), (x1, y1), (x2, y2)),
                4 => path.close_path(),
                _ => return Err(invalid("unknown path verb")),
            }
            open = el.verb != 4;
        }
        with_gpu(gpu, |gpu| {
            let key = gpu.insert(Resource::Path(path))?;
            unsafe { out.write(key) };
            Ok(())
        })
    })
}
