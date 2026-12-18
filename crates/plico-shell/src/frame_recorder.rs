//! One bounded producer per desktop event loop. No JSON or disk I/O on redraw.
use serde::Serialize;
use std::{
    cell::RefCell,
    fs::File,
    io::{self, BufWriter, Write},
    sync::mpsc::{self, Receiver, SyncSender},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Serialize)]
pub(crate) struct Cpu {
    pub frame_id: u64,
    pub window: u64,
    pub start_us: u64,
    pub redraw_ms: f64,
    pub resized: bool,
    pub presented: bool,
    pub node_count: usize,
    pub build_ms: f64,
    pub scene_ms: f64,
    pub present_ms: f64,
    #[cfg(feature = "wgpu")]
    pub scene_prepare_ms: Option<f64>,
    #[cfg(feature = "wgpu")]
    pub queue_present_ms: Option<f64>,
    #[cfg(feature = "wgpu")]
    pub acquire_ms: Option<f64>,
    #[cfg(feature = "wgpu")]
    pub surface_configure_ms: Option<f64>,
    #[cfg(feature = "wgpu")]
    pub pipeline_create_ms: f64,
    #[cfg(feature = "wgpu")]
    pub present_mode: &'static str,
    #[serde(flatten)]
    pub budget: Option<Budget>,
}

#[derive(Serialize)]
pub(crate) struct Budget {
    pub prepare_ms: f64,
    pub upload_ms: f64,
    pub encode_ms: f64,
    pub submit_ms: f64,
    pub upload_bytes: u64,
    pub draw_calls: u64,
    pub passes: u64,
    pub layer_bytes: u64,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Record {
    Header {
        version: u32,
    },
    Cpu(Cpu),
    #[cfg(feature = "wgpu")]
    Gpu {
        frame_id: u64,
        gpu_ms: f64,
    },
    #[cfg(feature = "wgpu")]
    Display {
        frame_id: u64,
        displayed_ns: Option<u64>,
        refresh_ns: Option<u32>,
        discarded: bool,
    },
    End {
        dropped: u64,
    },
}

struct Producer {
    epoch: Instant,
    next: u64,
    dropped: u64,
    tx: SyncSender<Record>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Producer>> = const { RefCell::new(None) };
}

pub(crate) struct Frame {
    pub id: u64,
    pub start: Instant,
    pub start_us: u64,
}

impl Frame {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish(
        self,
        window: u64,
        present_end: Instant,
        resized: bool,
        presented: bool,
        node_count: usize,
        [build_frame_ms, scene_ms, present_ms]: [f64; 3],
        budget: Option<plico_renderer::FrameBudgetSample>,
        #[cfg(feature = "wgpu")] surface: plico_wgpu::SurfaceTimings,
    ) {
        let frame = self;
        crate::frame_recorder::cpu(crate::frame_recorder::Cpu {
            frame_id: frame.id,
            window,
            start_us: frame.start_us,
            redraw_ms: (present_end - frame.start).as_secs_f64() * 1000.,
            resized,
            presented,
            node_count,
            build_ms: build_frame_ms,
            scene_ms,
            present_ms,
            #[cfg(feature = "wgpu")]
            scene_prepare_ms: surface.scene_prepare_ms,
            #[cfg(feature = "wgpu")]
            queue_present_ms: surface.queue_present_ms,
            #[cfg(feature = "wgpu")]
            acquire_ms: surface.acquire_ms,
            #[cfg(feature = "wgpu")]
            surface_configure_ms: surface.surface_configure_ms,
            #[cfg(feature = "wgpu")]
            pipeline_create_ms: surface.pipeline_create_ms,
            #[cfg(feature = "wgpu")]
            present_mode: surface.present_mode,
            budget: budget.map(|b| crate::frame_recorder::Budget {
                prepare_ms: b.prepare_ms,
                upload_ms: b.upload_ms,
                encode_ms: b.encode_ms,
                submit_ms: b.submit_ms,
                upload_bytes: b.upload_bytes,
                draw_calls: b.draw_calls,
                passes: b.passes,
                layer_bytes: b.layer_bytes,
            }),
        });
    }
}
pub(crate) fn begin() -> Option<Frame> {
    ACTIVE.with_borrow_mut(|active| {
        let producer = active.as_mut()?;
        producer.next += 1;
        let start = Instant::now();
        Some(Frame {
            id: producer.next,
            start,
            start_us: start.duration_since(producer.epoch).as_micros() as u64,
        })
    })
}

pub(crate) fn cpu(sample: Cpu) {
    emit(Record::Cpu(sample));
}

#[cfg(feature = "wgpu")]
pub(crate) fn gpu(frame_id: u64, gpu_ms: f64) {
    emit(Record::Gpu { frame_id, gpu_ms });
}

#[cfg(feature = "wgpu")]
pub(crate) fn display(frame_id: u64, timing: Option<(u64, u32)>) {
    emit(Record::Display {
        frame_id,
        displayed_ns: timing.map(|t| t.0),
        refresh_ns: timing.map(|t| t.1),
        discarded: timing.is_none(),
    });
}

fn emit(record: Record) {
    ACTIVE.with_borrow_mut(|active| {
        if let Some(producer) = active
            && producer.tx.try_send(record).is_err()
        {
            producer.dropped += 1;
        }
    });
}

fn line(out: &mut impl Write, record: Record) -> io::Result<()> {
    serde_json::to_writer(&mut *out, &record)?;
    out.write_all(b"\n")
}

fn write_stream(mut out: impl Write, rx: Receiver<Record>) -> io::Result<()> {
    line(&mut out, Record::Header { version: 1 })?;
    out.flush()?;
    while let Ok(first) = rx.recv() {
        let deadline = Instant::now() + Duration::from_millis(250);
        line(&mut out, first)?;
        while let Some(wait) = deadline.checked_duration_since(Instant::now())
            && let Ok(record) = rx.recv_timeout(wait)
        {
            line(&mut out, record)?;
        }
        out.flush()?;
    }
    Ok(())
}

pub(crate) struct Session(Option<JoinHandle<io::Result<()>>>);

pub(crate) fn start() -> Option<Session> {
    let path = std::env::var_os("PLICO_FRAME_FILE")?;
    let result = File::create_new(path).and_then(|file| {
        let (tx, rx) = mpsc::sync_channel(4096);
        let worker = thread::Builder::new()
            .name("plico-frames".into())
            .spawn(move || write_stream(BufWriter::new(file), rx))?;
        ACTIVE.set(Some(Producer {
            epoch: Instant::now(),
            next: 0,
            dropped: 0,
            tx,
        }));
        Ok(Session(Some(worker)))
    });
    result
        .inspect_err(|err| eprintln!("cannot start Plico frame recorder: {err}"))
        .ok()
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(producer) = ACTIVE.take() {
            let _ = producer.tx.send(Record::End {
                dropped: producer.dropped,
            });
        }
        if let Some(worker) = self.0.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(err)) => eprintln!("Plico frame recording failed: {err}"),
                Err(_) => eprintln!("Plico frame writer panicked"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_queue_reports_loss_without_blocking() {
        let (tx, rx) = mpsc::sync_channel(1);
        ACTIVE.set(Some(Producer {
            epoch: Instant::now(),
            next: 0,
            dropped: 0,
            tx,
        }));
        assert_eq!(begin().unwrap().id, 1);
        assert_eq!(begin().unwrap().id, 2);
        emit(Record::End { dropped: 0 });
        emit(Record::End { dropped: 0 });
        let producer = ACTIVE.take().unwrap();
        assert_eq!(producer.dropped, 1);
        drop(producer);
        let mut bytes = Vec::new();
        write_stream(&mut bytes, rx).unwrap();
        let rows: Vec<serde_json::Value> = bytes
            .split(|&b| b == b'\n')
            .filter(|row| !row.is_empty())
            .map(|row| serde_json::from_slice(row).unwrap())
            .collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["version"], 1);
        assert_eq!(rows[1]["kind"], "end");
        assert!(begin().is_none());
    }
}
