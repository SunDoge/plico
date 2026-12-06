use gstreamer::{self as gst, prelude::*};
use gstreamer_app::{AppSrc, AppSrcCallbacks, AppStreamType};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub(super) enum Input {
    Uri(String),
    Bytes(Box<dyn FnOnce() -> gst::Buffer + Send>),
}

impl Input {
    pub(super) fn install(self, pipeline: &gst::Pipeline) -> bool {
        match self {
            Self::Uri(uri) => {
                pipeline.set_property("uri", &uri);
                uri.starts_with("http://") || uri.starts_with("https://")
            }
            Self::Bytes(make_buffer) => {
                let buffer = make_buffer();
                pipeline.connect("source-setup", false, move |args| {
                    if let Ok(source) = args[1].get::<AppSrc>() {
                        set_byte_source(&source, buffer.clone());
                    }
                    None
                });
                pipeline.set_property("uri", "appsrc://");
                false
            }
        }
    }
}

fn set_byte_source(source: &AppSrc, input: gst::Buffer) {
    let size = input.size();
    let offset = Arc::new(AtomicUsize::new(0));
    let read_offset = offset.clone();
    // Keep byte seeking while avoiding pull-mode reactivation during typefinding.
    source.set_stream_type(AppStreamType::Seekable);
    source.set_size(size as i64);
    source.set_callbacks(
        AppSrcCallbacks::builder()
            .seek_data(move |_, position| {
                let Ok(position) = usize::try_from(position) else {
                    return false;
                };
                if position > size {
                    return false;
                }
                offset.store(position, Ordering::Relaxed);
                true
            })
            .need_data(move |source, requested| {
                let start = read_offset.load(Ordering::Relaxed);
                if start == size {
                    let _ = source.end_of_stream();
                    return;
                }
                let length = match requested {
                    u32::MAX => 64 * 1024,
                    requested => requested as usize,
                };
                let end = start.saturating_add(length).min(size);
                // Copy the buffer descriptor while sharing the underlying encoded bytes.
                let Ok(mut chunk) = input.copy_region(gst::BufferCopyFlags::MEMORY, start..end)
                else {
                    gst::element_error!(
                        source,
                        gst::ResourceError::Read,
                        ["Could not read encoded video bytes"]
                    );
                    return;
                };
                let metadata = chunk.get_mut().expect("fresh buffer region");
                metadata.set_offset(start as u64);
                metadata.set_offset_end(end as u64);
                read_offset.store(end, Ordering::Relaxed);
                let _ = source.push_buffer(chunk);
            })
            .build(),
    );
}
