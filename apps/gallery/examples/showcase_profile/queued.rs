use super::{FrameSample, percentiles};
use std::{
    error::Error,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

type Completion = (u32, Instant);

struct PendingFrame {
    id: u32,
    started: Instant,
    scheduled: Instant,
    sample: Option<FrameSample>,
}

pub(super) struct QueueProfile {
    epoch: Instant,
    period: Duration,
    paced: bool,
    depth: usize,
    pending: Vec<PendingFrame>,
    peak: usize,
    finished: Vec<FrameSample>,
    sender: Sender<Completion>,
    receiver: Receiver<Completion>,
}

impl QueueProfile {
    pub(super) fn new(fps: u32, depth: usize, paced: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            epoch: Instant::now(),
            period: Duration::from_secs_f64(1. / f64::from(fps)),
            paced,
            depth,
            pending: Vec::new(),
            peak: 0,
            finished: Vec::new(),
            sender,
            receiver,
        }
    }

    pub(super) fn begin(
        &mut self,
        device: &wgpu::Device,
        frame: u32,
    ) -> Result<Instant, Box<dyn Error>> {
        let scheduled = if self.paced {
            self.epoch + self.period * frame
        } else {
            Instant::now()
        };
        let timeout = Instant::now() + Duration::from_secs(5);
        loop {
            self.poll(device)?;
            let now = Instant::now();
            if self.pending.len() < self.depth && now >= scheduled {
                return Ok(scheduled);
            }
            if now >= timeout {
                return Err("offscreen GPU queue did not advance".into());
            }
            thread::sleep(Duration::from_micros(100));
        }
    }

    pub(super) fn submitted(
        &mut self,
        queue: &wgpu::Queue,
        id: u32,
        started: Instant,
        scheduled: Instant,
        sample: Option<FrameSample>,
    ) {
        self.pending.push(PendingFrame {
            id,
            started,
            scheduled,
            sample,
        });
        self.peak = self.peak.max(self.pending.len());
        let sender = self.sender.clone();
        queue.on_submitted_work_done(move || {
            let _ = sender.send((id, Instant::now()));
        });
    }

    fn poll(&mut self, device: &wgpu::Device) -> Result<(), Box<dyn Error>> {
        device.poll(wgpu::PollType::Poll)?;
        for (id, completed) in self.receiver.try_iter() {
            let index = self
                .pending
                .iter()
                .position(|pending| pending.id == id)
                .ok_or("unmatched offscreen GPU completion")?;
            let pending = self.pending.swap_remove(index);
            if let Some(mut sample) = pending.sample {
                sample.completion_ms = (completed - pending.started).as_secs_f64() * 1_000.;
                sample.completion_offset_ms = Some((completed - self.epoch).as_secs_f64() * 1_000.);
                if self.paced {
                    sample.deadline_latency_ms =
                        Some((completed - pending.scheduled).as_secs_f64() * 1_000.);
                }
                self.finished.push(sample);
            }
        }
        Ok(())
    }

    pub(super) fn finish(
        mut self,
        device: &wgpu::Device,
    ) -> Result<(Vec<FrameSample>, usize), Box<dyn Error>> {
        device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(5)),
        })?;
        self.poll(device)?;
        if !self.pending.is_empty() {
            return Err("missing offscreen GPU completions".into());
        }
        self.finished
            .sort_by(|a, b| a.clock_ms.total_cmp(&b.clock_ms));
        Ok((self.finished, self.peak))
    }
}

pub(super) fn print_summary(samples: &[FrameSample], budget_ms: f64) {
    let mut completions: Vec<_> = samples
        .iter()
        .filter_map(|sample| sample.completion_offset_ms)
        .collect();
    completions.sort_by(f64::total_cmp);
    let gaps: Vec<_> = completions
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect();
    let elapsed = gaps.iter().sum::<f64>();
    if elapsed > 0. {
        println!(
            "observed GPU completions per second {:.2}",
            gaps.len() as f64 * 1_000. / elapsed
        );
        println!("completion gap ms P50/P95/P99 {:.3?}", percentiles(gaps));
    }
    let mut deadlines = Vec::new();
    let mut start_delays = Vec::new();
    let (mut before_start, mut during_cpu, mut after_submit, mut cpu_over_budget) = (0, 0, 0, 0);
    for sample in samples {
        let Some(completed) = sample.deadline_latency_ms else {
            continue;
        };
        let started = completed - sample.completion_ms;
        let submitted = started + sample.cpu_to_submit_ms;
        deadlines.push(completed);
        start_delays.push(started);
        cpu_over_budget += usize::from(sample.cpu_to_submit_ms > budget_ms);
        if completed > budget_ms {
            if started > budget_ms {
                before_start += 1;
            } else if submitted > budget_ms {
                during_cpu += 1;
            } else {
                after_submit += 1;
            }
        }
    }
    if !deadlines.is_empty() {
        let misses = before_start + during_cpu + after_submit;
        println!("scheduled deadline misses {misses}/{}", deadlines.len());
        println!(
            "deadline first exceeded before CPU start / during CPU / after submit: {before_start} / {during_cpu} / {after_submit}"
        );
        println!(
            "CPU duration alone over budget {cpu_over_budget}/{}",
            deadlines.len()
        );
        println!(
            "scheduled start to CPU start ms P50/P95/P99 {:.3?}",
            percentiles(start_delays),
        );
        println!(
            "scheduled start to completion ms P50/P95/P99 {:.3?}",
            percentiles(deadlines)
        );
    }
}
