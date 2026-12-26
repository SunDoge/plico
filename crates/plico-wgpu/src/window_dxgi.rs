//! DX12 counterpart to MyGO's D3D11 FLIP_SEQUENTIAL + Present1.
//! DXGI preserves each buffer, not necessarily the last displayed frame.
//! Keep one wgpu tracker per actual resource until ResizeBuffers.
use super::presentation::{Images, SwapImage};
use super::{Composition, SurfaceHost, WgpuWindow, WindowDevice};
use crate::{Error, Result, scene::SceneFramePlan};
use wgpu::hal::api::Dx12;
use windows::{
    Win32::{
        Foundation::{DXGI_STATUS_OCCLUDED, HWND, RECT},
        Graphics::{
            Direct3D12::ID3D12Resource,
            Dxgi::{Common::*, *},
        },
    },
    core::Interface,
};

fn surface(error: windows::core::Error) -> Error {
    Error::Surface {
        message: format!("DXGI presentation: {error}"),
    }
}
pub(super) struct Swap {
    pub(super) images: Images,
    chain: IDXGISwapChain3,
    device: wgpu::Device,
    dirty: Vec<RECT>,
}
const BUFFERS: u32 = 2;

impl Swap {
    pub(super) fn new(
        gpu: &WindowDevice,
        host: &dyn SurfaceHost,
        composition: Option<&Composition>,
        config: &wgpu::SurfaceConfiguration,
    ) -> Option<Self> {
        let raw_window_handle::RawWindowHandle::Win32(handle) = host.window_handle().ok()?.as_raw()
        else {
            return None;
        };
        let hwnd = HWND(handle.hwnd.get() as *mut _);
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: config.width,
            Height: config.height,
            Format: match config.format {
                wgpu::TextureFormat::Rgba8Unorm => DXGI_FORMAT_R8G8B8A8_UNORM,
                wgpu::TextureFormat::Bgra8Unorm => DXGI_FORMAT_B8G8R8A8_UNORM,
                _ => return None,
            },
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: BUFFERS,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: if composition.is_some() {
                DXGI_ALPHA_MODE_PREMULTIPLIED
            } else {
                DXGI_ALPHA_MODE_IGNORE
            },
            ..Default::default()
        };
        // SAFETY: host owns the HWND throughout the swapchain lifetime. Present
        // must be ordered on the exact queue receiving wgpu's submissions.
        let chain = unsafe {
            let queue = gpu.queue.as_hal::<Dx12>()?;
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).ok()?;
            let swap = if composition.is_some() {
                factory.CreateSwapChainForComposition(queue.as_raw(), &desc, None::<&IDXGIOutput>)
            } else {
                factory.CreateSwapChainForHwnd(
                    queue.as_raw(),
                    hwnd,
                    &desc,
                    None,
                    None::<&IDXGIOutput>,
                )
            }
            .ok()?;
            let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
            swap.cast().ok()?
        };
        let mut swap = Self {
            chain,
            device: gpu.device.clone(),
            images: Images::new(Vec::new()),
            dirty: Vec::new(),
        };
        swap.import(config).ok()?;
        if let Some(c) = composition {
            // SAFETY: visual and swapchain are live on this window thread.
            unsafe { c.swapchain.SetContent(&swap.chain) }.ok()?;
        }
        Some(swap)
    }
    fn import(&mut self, config: &wgpu::SurfaceConfiguration) -> Result<()> {
        let size = crate::texture::extent_2d([config.width, config.height]);
        let desc = wgpu::TextureDescriptor {
            label: Some("DXGI preserved buffer"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | if cfg!(test) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        for i in 0..BUFFERS {
            // SAFETY: these are distinct back buffers of this device matching
            // desc, initially in PRESENT. A cold history forces full redraw.
            let texture = unsafe {
                let resource: ID3D12Resource = self.chain.GetBuffer(i).map_err(surface)?;
                let raw = wgpu::hal::dx12::Device::texture_from_raw(
                    resource,
                    desc.format,
                    desc.dimension,
                    size,
                    1,
                    1,
                    None,
                );
                self.device.create_texture_from_hal::<Dx12>(
                    raw,
                    &desc,
                    wgpu::TextureUses::PRESENT,
                    false,
                )
            };
            self.images.buffers.push(SwapImage {
                view: None,
                texture,
            });
        }
        Ok(())
    }
    fn release(&mut self) {
        self.images.buffers.clear();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
    pub(super) fn resize(&mut self, config: &wgpu::SurfaceConfiguration) -> Result<()> {
        self.images.history.reset();
        self.release();
        // SAFETY: the private images and all submitted uses have retired.
        unsafe {
            self.chain.ResizeBuffers(
                0,
                config.width,
                config.height,
                DXGI_FORMAT_UNKNOWN,
                DXGI_SWAP_CHAIN_FLAG(0),
            )
        }
        .map_err(surface)?;
        self.import(config)
    }
}
impl Drop for Swap {
    fn drop(&mut self) {
        self.release();
    }
}

impl WgpuWindow {
    pub(super) fn fallback_dxgi(&mut self) -> Result<()> {
        self.swap = None;
        self.invalidate_presentation();
        self.configure_window_surface()
    }
    pub(super) fn present_preserved(
        &mut self,
        mut plan: SceneFramePlan,
        initial: bool,
    ) -> Result<bool> {
        let primed = self.prime_preserved(&plan, initial)?;
        let swap = self.swap.as_mut().unwrap();
        // SAFETY: no other presenter can rotate this chain.
        let slot = unsafe { swap.chain.GetCurrentBackBufferIndex() } as usize;
        let (encoder, direct) = swap.images.encode(
            &mut self.renderer,
            slot,
            &mut plan,
            self.direct_frame.is_some(),
            primed,
            &mut |regions| {
                swap.dirty.clear();
                swap.dirty.extend(regions.iter().map(|&[x, y, w, h]| RECT {
                    left: x as i32,
                    top: y as i32,
                    right: (x + w) as i32,
                    bottom: (y + h) as i32,
                }));
            },
        )?;
        self.renderer
            .submit_present_commands(encoder, std::time::Instant::now())?;
        self.window.pre_present_notify();
        #[cfg(feature = "profiling")]
        let started = self.probe.map(|_| std::time::Instant::now());
        // SAFETY: all writes and the PRESENT barrier precede this call on
        // the same queue. The rectangle storage lives until Present1 returns.
        let status = unsafe {
            if swap.dirty.is_empty() {
                swap.chain.Present(1, DXGI_PRESENT(0))
            } else {
                swap.chain.Present1(
                    1,
                    DXGI_PRESENT(0),
                    &DXGI_PRESENT_PARAMETERS {
                        DirtyRectsCount: swap.dirty.len() as u32,
                        pDirtyRects: swap.dirty.as_mut_ptr(),
                        ..Default::default()
                    },
                )
            }
        };
        #[cfg(feature = "profiling")]
        if let Some(started) = started {
            self.timings.queue_present_ms = Some(started.elapsed().as_secs_f64() * 1e3);
        }
        status.ok().map_err(surface)?;
        if status == DXGI_STATUS_OCCLUDED {
            swap.images.history.reset();
            self.invalidate_presentation();
            return Ok(false);
        }
        self.finish_preserved(slot, plan, direct);
        Ok(true)
    }
}

#[cfg(all(test, not(feature = "recording")))]
#[path = "window_dxgi_tests.rs"]
mod tests;
