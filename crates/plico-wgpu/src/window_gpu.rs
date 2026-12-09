//! Share the device across compatible windows on one event-loop thread.
//! Lifecycle adapted from MyGO's D3D11 window device pool at 7c453ff0.

use crate::{Error, Renderer, Result, renderer::DevicePipelines};
use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    sync::{
        Arc, Mutex, Weak as SharedWeak,
        atomic::{AtomicBool, Ordering},
    },
};

thread_local! {
    static WINDOW_GPU: RefCell<Weak<WindowGpuPool>> = const { RefCell::new(Weak::new()) };
}

pub(super) struct WindowGpuPool {
    pub(super) instance: wgpu::Instance,
    devices: RefCell<Vec<Weak<WindowDevice>>>,
    #[cfg(test)]
    rebuild_pipelines: std::cell::Cell<bool>,
}

impl WindowGpuPool {
    pub(super) fn new() -> Self {
        let _span =
            tracing::trace_span!(target: "plico::perf::startup", "startup.wgpu_instance").entered();
        Self {
            instance: wgpu::Instance::new(crate::instance_descriptor()),
            devices: RefCell::new(Vec::new()),
            #[cfg(test)]
            rebuild_pipelines: std::cell::Cell::new(false),
        }
    }

    pub(super) fn current() -> Rc<Self> {
        WINDOW_GPU.with(|slot| {
            let mut entry = slot.borrow_mut();
            if let Some(pool) = entry.upgrade() {
                return pool;
            }
            let pool = Rc::new(Self::new());
            *entry = Rc::downgrade(&pool);
            pool
        })
    }

    pub(super) fn renderer_for(
        &self,
        surface: &wgpu::Surface<'_>,
    ) -> Result<(Rc<WindowDevice>, Renderer)> {
        let (device, compiled_defaults) = self.device_for(surface)?;
        #[cfg(test)]
        if !compiled_defaults && self.rebuild_pipelines.get() {
            let renderer = pollster::block_on(Renderer::from_device(
                device.adapter.clone(),
                device.device.clone(),
                device.queue.clone(),
            ))?;
            return Ok((device, renderer));
        }
        let renderer = Renderer::with_pipelines(
            device.adapter.clone(),
            device.device.clone(),
            device.queue.clone(),
            device.pipelines.clone(),
            compiled_defaults,
        );
        Ok((device, renderer))
    }

    fn device_for(&self, surface: &wgpu::Surface<'_>) -> Result<(Rc<WindowDevice>, bool)> {
        // Drain completed device-loss notifications before testing the weak
        // entries. Polling the instance never waits on another window's frame.
        self.instance.poll_all(false);
        let mut devices = self.devices.borrow_mut();
        let mut compatible = None;
        devices.retain(|entry| {
            let Some(entry) = entry.upgrade().filter(|entry| entry.is_available()) else {
                return false;
            };
            if compatible.is_none() && entry.device.is_surface_supported(surface) {
                compatible = Some(entry);
            }
            true
        });
        if let Some(device) = compatible {
            return Ok((device, false));
        }

        let (adapter, device, queue) = {
            let _span = tracing::trace_span!(target: "plico::perf::startup", "startup.gpu_device")
                .entered();
            pollster::block_on(Renderer::request_gpu(&self.instance, Some(surface), false))?
        };
        let loss = Arc::new(DeviceLoss::default());
        let callback = loss.clone();
        device.set_device_lost_callback(move |_, _| callback.report());
        let pipelines = {
            let _span =
                tracing::trace_span!(target: "plico::perf::startup", "startup.pipelines").entered();
            Rc::new(pollster::block_on(DevicePipelines::new(&device))?)
        };
        let device = Rc::new(WindowDevice {
            pipelines,
            adapter,
            device,
            queue,
            loss,
        });
        devices.push(Rc::downgrade(&device));
        Ok((device, true))
    }
}

pub(super) struct WindowDevice {
    pipelines: Rc<DevicePipelines>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    loss: Arc<DeviceLoss>,
}

impl WindowDevice {
    pub(super) fn is_available(&self) -> bool {
        !self.loss.lost.load(Ordering::Acquire)
    }

    pub(super) fn watch_loss(&self, watch: &Arc<LossWatch>) {
        let mut watches = self.loss.watches.lock().unwrap();
        if self.is_available() {
            watches.retain(|watch| watch.strong_count() != 0);
            watches.push(Arc::downgrade(watch));
        } else {
            drop(watches);
            watch.notify();
        }
    }

    pub(super) fn ensure_available(&self) -> Result<()> {
        if self.is_available() {
            Ok(())
        } else {
            Err(Error::Surface {
                message: "window GPU device was lost".into(),
            })
        }
    }
}

#[derive(Default)]
struct DeviceLoss {
    lost: AtomicBool,
    watches: Mutex<Vec<SharedWeak<LossWatch>>>,
}

impl DeviceLoss {
    fn report(&self) {
        self.lost.store(true, Ordering::Release);
        let watches = std::mem::take(&mut *self.watches.lock().unwrap());
        for watch in watches.into_iter().filter_map(|watch| watch.upgrade()) {
            watch.notify();
        }
    }
}

pub(super) struct LossWatch {
    pending: AtomicBool,
    wake: plico_renderer::WakeCallback,
}

impl LossWatch {
    pub(super) fn new(wake: plico_renderer::WakeCallback) -> Self {
        Self {
            pending: AtomicBool::new(false),
            wake,
        }
    }

    fn notify(&self) {
        if !self.pending.swap(true, Ordering::AcqRel) {
            (self.wake)();
        }
    }

    pub(super) fn take_signal(&self) -> bool {
        self.pending.swap(false, Ordering::AcqRel)
    }
}

#[cfg(all(test, target_os = "linux", feature = "window"))]
#[path = "window_gpu/tests.rs"]
mod tests;
