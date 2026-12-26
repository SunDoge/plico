use super::*;
use peniko::{Color, kurbo::Rect};
use plico_renderer::Scene;
use raw_window_handle::*;
use std::{num::NonZeroIsize, sync::Arc};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Host(NonZeroIsize);
impl Host {
    fn hwnd(&self) -> HWND {
        HWND(self.0.get() as *mut _)
    }
}
impl HasDisplayHandle for Host {
    fn display_handle(&self) -> std::result::Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}
impl HasWindowHandle for Host {
    fn window_handle(&self) -> std::result::Result<WindowHandle<'_>, HandleError> {
        // SAFETY: this fixture retains the HWND until the renderer is dropped.
        Ok(unsafe { WindowHandle::borrow_raw(Win32WindowHandle::new(self.0).into()) })
    }
}
impl SurfaceHost for Host {
    fn surface_size(&self) -> dpi::PhysicalSize<u32> {
        let mut rect = RECT::default();
        unsafe { GetClientRect(self.hwnd(), &mut rect) }.unwrap();
        dpi::PhysicalSize::new(rect.right as u32, rect.bottom as u32)
    }
    fn scale_factor(&self) -> f64 {
        1.
    }
    fn show(&self) {
        let _ = unsafe { ShowWindow(self.hwnd(), SW_SHOW) };
    }
    fn pre_present_notify(&self) {}
}

#[test]
#[ignore = "requires a Windows desktop with D3D12"]
fn dxgi_buffer_age() {
    for transparent in [false, true] {
        let style = if transparent {
            WS_EX_NOREDIRECTIONBITMAP
        } else {
            WINDOW_EX_STYLE::default()
        };
        let hwnd = unsafe {
            CreateWindowExW(
                style,
                windows::core::w!("STATIC"),
                windows::core::w!("DXGI"),
                WS_OVERLAPPEDWINDOW,
                50,
                50,
                480,
                320,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        let host = Arc::new(Host(NonZeroIsize::new(hwnd.0 as isize).unwrap()));
        let mut gpu = WgpuWindow::from_host(host.clone(), transparent).unwrap();
        println!(
            "transparent={transparent} adapter={:?}",
            gpu.renderer.adapter_info()
        );
        assert!(gpu.swap.is_some());
        assert!(gpu.gpu_context().is_none());
        let background = if transparent {
            Color::TRANSPARENT
        } else {
            Color::BLACK
        };
        gpu.set_damage_tracking(true);
        assert!(gpu.present_initial(&Scene::new(), background).unwrap());
        for width in [480, 620] {
            if width != 480 {
                unsafe {
                    let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    SetWindowPos(hwnd, None, 0, 0, width, 360, SWP_NOMOVE | SWP_NOZORDER).unwrap();
                }
                gpu.invalidate_presentation();
            }
            let size = host.surface_size();
            let layout = crate::readback::Layout::rgba([size.width, size.height]);
            let buffer = layout.allocate(&gpu.device.device, "DXGI pixels");
            gpu.swap.as_mut().unwrap().images.capture = Some((layout, buffer.clone()));
            let mut partial = 0;
            for i in 0..10 {
                let mut scene = Scene::new();
                let x = 20 + i * 26;
                scene.fill_shape(
                    Color::WHITE,
                    &Rect::new(x as f64, 10., (x + 12) as f64, 22.),
                );
                assert!(gpu.present(&scene, background).unwrap());
                if !gpu.swap.as_ref().unwrap().dirty.is_empty() {
                    partial += 1;
                }
                let rx = layout.map(&buffer);
                gpu.device
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .unwrap();
                rx.recv().unwrap().unwrap();
                let pixels = layout.pixels(&buffer).unwrap();
                for (j, p) in pixels.chunks_exact(4).enumerate() {
                    let col = j as u32 % size.width;
                    let row = j as u32 / size.width;
                    let v = if (x..x + 12).contains(&col) && (10..22).contains(&row) {
                        255
                    } else {
                        0
                    };
                    assert_eq!(
                        p,
                        [v, v, v, if transparent { v } else { 255 }],
                        "frame={i} x={col} y={row}"
                    );
                }
            }
            println!("size={size:?} partial={partial}/10");
            assert!(partial >= 7);
        }
        gpu.fallback_dxgi().unwrap();
        assert!(gpu.swap.is_none());
        assert!(gpu.present(&Scene::new(), background).unwrap());
        drop(gpu);
        let mut external =
            crate::with_external_gpu_queue(|| WgpuWindow::from_host(host.clone(), transparent))
                .unwrap();
        assert!(external.swap.is_none());
        assert!(external.gpu_context().is_some());
        assert!(external.present_initial(&Scene::new(), background).unwrap());
        drop(external);
        unsafe { DestroyWindow(hwnd) }.unwrap();
    }
}
