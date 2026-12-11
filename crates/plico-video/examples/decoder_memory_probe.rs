//! Inspect the actual buffers leaving a Linux H.264 decoder without mapping them.

#[cfg(target_os = "linux")]
mod linux {
    use gst::prelude::*;
    use gstreamer as gst;
    use gstreamer_app as gst_app;
    use gstreamer_video::VideoMeta;
    use std::{error::Error, time::Instant};

    pub fn run() -> Result<(), Box<dyn Error>> {
        let mut args = std::env::args().skip(1);
        let path = args.next().ok_or(
            "usage: decoder_memory_probe <Annex B H.264 file> [auto|va|dma-buf|nv12] [decoder factory] [DRM format]",
        )?;
        let mode = args.next().unwrap_or_else(|| "auto".into());
        let decoder_name = args.next().unwrap_or_else(|| "vah264dec".into());
        let drm_format = args.next();
        let requested_caps = match mode.as_str() {
            "auto" => None,
            "va" => Some("video/x-raw(memory:VAMemory),format=NV12"),
            "dma-buf" => Some("video/x-raw(memory:DMABuf),format=DMA_DRM"),
            "nv12" => Some("video/x-raw,format=NV12"),
            _ => return Err(format!("unknown memory mode {mode}").into()),
        };

        gst::init()?;
        let pipeline = gst::Pipeline::new();
        let source = gst::ElementFactory::make("filesrc")
            .property("location", path)
            .build()?;
        let parser = gst::ElementFactory::make("h264parse").build()?;
        let decoder = gst::ElementFactory::make(&decoder_name).build()?;
        let sink = gst_app::AppSink::builder()
            .sync(false)
            .max_buffers(2)
            .build();
        if let Some(caps) = requested_caps {
            let mut caps: gst::Caps = caps.parse()?;
            if let Some(drm_format) = drm_format {
                if mode != "dma-buf" {
                    return Err("the DRM format applies only in dma-buf mode".into());
                }
                caps.get_mut()
                    .expect("newly parsed caps are writable")
                    .set("drm-format", drm_format);
            }
            sink.set_caps(Some(&caps));
        }
        pipeline.add_many([&source, &parser, &decoder, sink.upcast_ref()])?;
        gst::Element::link_many([&source, &parser, &decoder, sink.upcast_ref()])?;
        sink.static_pad("sink")
            .ok_or("appsink has no sink pad")?
            .add_probe(gst::PadProbeType::QUERY_DOWNSTREAM, |_, probe| {
                if let Some(gst::QueryViewMut::Allocation(query)) =
                    probe.query_mut().map(gst::QueryRef::view_mut)
                {
                    // The consumer can read VideoMeta and does not require tightly packed planes.
                    query.add_allocation_meta::<VideoMeta>(None);
                    return gst::PadProbeReturn::Handled;
                }
                gst::PadProbeReturn::Ok
            });
        let result = inspect(&pipeline, &sink, &decoder_name, &mode);
        pipeline.set_state(gst::State::Null)?;
        result
    }

    fn inspect(
        pipeline: &gst::Pipeline,
        sink: &gst_app::AppSink,
        decoder: &str,
        mode: &str,
    ) -> Result<(), Box<dyn Error>> {
        let bus = pipeline.bus().expect("pipeline has a bus");
        let started = Instant::now();
        pipeline.set_state(gst::State::Playing)?;
        let mut frames = 0;
        let mut dma_buf_frames = 0;
        let mut va_frames = 0;
        let mut video_meta_frames = 0;
        let mut first_frame = None;
        while let Some(sample) = sink.try_pull_sample(gst::ClockTime::from_seconds(5)) {
            let buffer = sample.buffer().ok_or("sample has no buffer")?;
            let meta = buffer.meta::<VideoMeta>();
            let memory_count = buffer.n_memory();
            if memory_count > 0
                && (0..memory_count).all(|i| buffer.peek_memory(i).is_type("dmabuf"))
            {
                dma_buf_frames += 1;
            }
            if sample
                .caps()
                .and_then(|caps| caps.features(0))
                .is_some_and(|features| features.contains("memory:VAMemory"))
            {
                va_frames += 1;
            }
            if meta.is_some() {
                video_meta_frames += 1;
            }
            frames += 1;
            if frames == 1 {
                first_frame = Some(started.elapsed());
                println!(
                    "first_sample_caps={}",
                    sample.caps().ok_or("sample has no caps")?
                );
                for index in 0..memory_count {
                    let memory = buffer.peek_memory(index);
                    println!(
                        "memory[{index}] dmabuf={} offset={} size={}",
                        memory.is_type("dmabuf"),
                        memory.offset(),
                        memory.size()
                    );
                }
                if let Some(meta) = meta {
                    println!(
                        "plane_offsets={:?} plane_strides={:?}",
                        meta.offset(),
                        meta.stride()
                    );
                }
            }
        }

        for message in bus.iter() {
            if let gst::MessageView::Error(error) = message.view() {
                return Err(format!(
                    "{decoder} ({mode}): {} ({:?})",
                    error.error(),
                    error.debug()
                )
                .into());
            }
        }
        if !sink.is_eos() {
            return Err("timed out waiting for a decoded frame".into());
        }
        let first_frame = first_frame.ok_or("decoder produced no frames")?;
        println!(
            "decoder={decoder} mode={mode} frames={frames} dma_buf_frames={dma_buf_frames} va_frames={va_frames} video_meta_frames={video_meta_frames} first_frame_ms={:.2} total_ms={:.2}",
            first_frame.as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1000.0
        );
        if mode == "dma-buf" && (dma_buf_frames != frames || video_meta_frames != frames) {
            return Err("at least one frame lacked DMA-BUF memory or plane metadata".into());
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("decoder_memory_probe requires Linux");
}
