//! Record logical paint batches. Windows consume scenes directly, while
//! offscreen consumers allocate their wgpu device on the first readback.
mod device;
mod draw;
mod resource;
mod text;

use crate::{
    abi::{Handles, next_id, output},
    error::{Error, Result, argument, boundary, host},
};
use peniko::Color;
use plico_renderer::Scene;
use resource::Resource;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

thread_local! {
    static GPUS: Handles<Gpu> = Handles::default();
}

pub(crate) fn context(id: u64) -> Result<Rc<RefCell<Gpu>>> {
    GPUS.with(|handles| handles.get(id))
}

fn with_gpu(id: u64, run: impl FnOnce(&mut Gpu) -> Result<()>) -> Result<()> {
    let handle = context(id)?;
    let mut gpu = handle.try_borrow_mut().map_err(|_| Error::Busy)?;
    run(&mut gpu)
}

pub(crate) struct Gpu {
    pub scene: Scene,
    pub clear: Color,
    scratch: Scene,
    resources: HashMap<u64, Resource>,
    text: Option<plico_text::TextSystem>,
    offscreen: Option<Box<plico_wgpu::Renderer>>,
    device: Option<Box<device::Device>>,
    window_active: bool,
    direct_scene: bool,
}

impl Gpu {
    fn new() -> Self {
        Self {
            scene: Scene::new(),
            clear: Color::TRANSPARENT,
            scratch: Scene::new(),
            resources: HashMap::new(),
            text: None,
            offscreen: None,
            device: None,
            window_active: false,
            direct_scene: false,
        }
    }

    fn insert(&mut self, resource: Resource) -> Result<u64> {
        let key = next_id()?;
        self.resources.insert(key, resource);
        Ok(key)
    }

    fn renderer(&mut self) -> Result<&mut plico_wgpu::Renderer> {
        if self.offscreen.is_none() {
            let renderer = pollster::block_on(plico_wgpu::Renderer::new()).map_err(host)?;
            self.offscreen = Some(Box::new(renderer));
        }
        Ok(self.offscreen.as_deref_mut().unwrap())
    }

    fn read(&mut self, size: [u32; 2]) -> Result<Vec<u8>> {
        if self.direct_scene && self.window_active {
            return Err(argument(
                "cannot read a window-owned texture on an offscreen device",
            ));
        }
        let scene = self.scene.clone();
        let clear = self.clear.components;
        self.renderer()?
            .render_scene(&scene, size, clear, false)
            .map_err(host)
    }

    pub fn attach(&mut self) -> Result<()> {
        if self.window_active
            || self.direct_scene
            || self.device.as_ref().is_some_and(|d| !d.is_empty())
        {
            return Err(argument(
                "use a context without live offscreen device resources for a window",
            ));
        }
        self.window_active = true;
        self.device = None;
        Ok(())
    }

    pub fn set_device(&mut self, gpu: Option<plico_wgpu::ExternalGpuContext>) {
        if self.direct_scene {
            self.scene.reset();
            self.direct_scene = false;
        }
        self.device = gpu.map(|gpu| Box::new(device::Device::new(gpu)));
    }

    pub fn detach(&mut self) {
        self.set_device(None);
        self.window_active = false;
    }
}

fn rgba_size(width: u32, height: u32) -> Result<usize> {
    if !(1..=16384).contains(&width) || !(1..=16384).contains(&height) {
        return Err(argument("invalid RGBA image dimensions"));
    }
    Ok(width as usize * height as usize * 4)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_gpu_create_v1(out: *mut u64) -> i32 {
    boundary(|| {
        let out = output(out)?;
        let id = GPUS.with(|handles| handles.insert(Gpu::new()))?;
        unsafe { out.write(id) };
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn plico_gpu_destroy_v1(id: u64) -> i32 {
    boundary(|| GPUS.with(|handles| handles.remove(id)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_gpu_read_rgba_v1(
    id: u64,
    width: u32,
    height: u32,
    out: *mut u8,
    capacity: usize,
) -> i32 {
    boundary(|| {
        let required = rgba_size(width, height)?;
        if capacity < required {
            return Err(Error::Capacity { required });
        }
        let out = output(out)?;
        with_gpu(id, |gpu| {
            let pixels = gpu.read([width, height])?;
            if pixels.len() != required {
                return Err(host("unexpected device readback size"));
            }
            unsafe {
                out.as_ptr()
                    .copy_from_nonoverlapping(pixels.as_ptr(), required)
            };
            Ok(())
        })
    })
}
