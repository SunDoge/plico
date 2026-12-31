//! Shaping, editing geometry and drawing share the same native paragraph request.
use super::{Gpu, Resource, with_gpu};
use crate::{
    abi::{Bytes, Rect, Size, input, output},
    error::{Error, Result, argument, boundary, host},
};
use plico_text::{NativeParagraph, ParagraphRequest, TextAlign, TextSystem, valid_device_scale};
use std::{rc::Rc, sync::Arc};

#[repr(C)]
pub struct Text {
    text: Bytes,
    family: Bytes,
    size: f32,
    weight: f32,
    width: f32,
    line_height: f32,
    tracking: f32,
    rgba: u32,
    flags: u32,
    align: u32,
    max_lines: u32,
}

#[repr(C)]
pub struct Metrics {
    size: Size,
    first_baseline: f32,
    last_baseline: f32,
    first_line_height: f32,
}

impl Text {
    unsafe fn request(&self) -> Result<ParagraphRequest> {
        if !(0.01..=4096.).contains(&self.size)
            || !(0. ..=1000.).contains(&self.weight)
            || !self.width.is_finite()
            || self.width < 0.
            || !self.line_height.is_finite()
            || self.line_height < 0.
            || !self.tracking.is_finite()
            || self.flags & !31 != 0
        {
            return Err(argument("invalid text parameters"));
        }
        let text = unsafe { self.text.utf8()? };
        let family = unsafe { self.family.utf8()? };
        let mut request = ParagraphRequest::new(text, self.size);
        if !family.is_empty() {
            request.family = family.into();
        }
        request.align = match self.align {
            0 => TextAlign::Start,
            1 => TextAlign::Center,
            2 => TextAlign::End,
            3 => TextAlign::Justify,
            _ => return Err(argument("unknown text alignment")),
        };
        request.color = self.rgba.to_be_bytes();
        request.font_weight = if self.weight == 0. { 400. } else { self.weight };
        request.width = (self.width > 0.).then_some(self.width);
        request.line_height = (self.line_height > 0.).then_some((self.line_height, false));
        request.letter_spacing = self.tracking;
        request.max_lines = self.max_lines as usize;
        request.wrap = self.flags & 1 != 0;
        request.ellipsis = self.flags & 2 != 0;
        request.italic = self.flags & 4 != 0;
        request.tabular_nums = self.flags & 8 != 0;
        request.break_all = self.flags & 16 != 0;
        Ok(request)
    }
}

impl Gpu {
    fn paragraph(
        &mut self,
        key: u64,
        scale: f32,
        range: Option<(usize, usize)>,
    ) -> Result<Rc<dyn NativeParagraph>> {
        let Some(Resource::Text(request)) = self.resources.get(&key) else {
            return Err(Error::Closed);
        };
        if !valid_device_scale(scale.into()) {
            return Err(argument("invalid device scale"));
        }
        if let Some((start, end)) = range
            && request.text.get(start..end).is_none()
        {
            return Err(argument("expected a valid UTF-8 byte range"));
        }
        let system = match self.text.as_mut() {
            Some(system) => system,
            None => self.text.insert(TextSystem::new().map_err(host)?),
        };
        system.set_device_scale(scale.into());
        system.layout(Arc::clone(request)).map_err(host)
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_text_create_v1(gpu: u64, text: *const Text, out: *mut u64) -> i32 {
    boundary(|| {
        let out = output(out)?;
        let text = &unsafe { input(text, 1)? }[0];
        with_gpu(gpu, |gpu| {
            let request = unsafe { text.request()? };
            let key = gpu.insert(Resource::Text(Arc::new(request)))?;
            unsafe { out.write(key) };
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_text_metrics_v1(
    gpu: u64,
    text: u64,
    scale: f32,
    out: *mut Metrics,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        with_gpu(gpu, |gpu| {
            let geometry = gpu.paragraph(text, scale, None)?.geometry();
            let [width, height] = geometry.size;
            let [first, last] = geometry.baselines;
            let metrics = Metrics {
                size: Size { width, height },
                first_baseline: first.unwrap_or(-1.),
                last_baseline: last.unwrap_or(-1.),
                first_line_height: geometry.first_line_height,
            };
            unsafe { out.write(metrics) };
            Ok(())
        })
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_text_hit_v1(
    gpu: u64,
    text: u64,
    scale: f32,
    x: f32,
    y: f32,
    out: *mut usize,
) -> i32 {
    boundary(|| {
        let out = output(out)?;
        if !x.is_finite() || !y.is_finite() {
            return Err(argument("invalid text hit position"));
        }
        with_gpu(gpu, |gpu| {
            let byte = gpu.paragraph(text, scale, None)?.hit_test(x, y);
            unsafe { out.write(byte) };
            Ok(())
        })
    })
}

fn rect([x, y, right, bottom]: [f32; 4]) -> Rect {
    Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_text_range_v1(
    gpu: u64,
    text: u64,
    scale: f32,
    start: usize,
    end: usize,
    out: *mut Rect,
    capacity: usize,
    count: *mut usize,
) -> i32 {
    boundary(|| {
        let count = output(count)?;
        with_gpu(gpu, |gpu| {
            let layout = gpu.paragraph(text, scale, Some((start, end)))?;
            let rects = if start == end {
                layout.caret_rect(start).into_iter().collect()
            } else {
                layout.selection_rects(start..end)
            };
            unsafe { count.write(rects.len()) };
            if rects.is_empty() || (out.is_null() && capacity == 0) {
                return Ok(());
            }
            if rects.len() > capacity {
                return Err(Error::Capacity {
                    required: rects.len(),
                });
            }
            let out = output(out)?;
            for (i, bounds) in rects.into_iter().enumerate() {
                unsafe { out.add(i).write(rect(bounds)) };
            }
            Ok(())
        })
    })
}
