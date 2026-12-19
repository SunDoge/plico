//! D: theme; 1/2/3/4: 100/125/150/200% UI scale; wheel: scroll;
//! Space: animate scrolling; C: toggle continuous versus pixel-snapped text.
#[cfg(all(target_os = "linux", feature = "system-text"))]
mod support {
    pub mod text_page;
}
#[cfg(all(target_os = "linux", feature = "system-text"))]
use plico_wgpu::SurfaceHost;
#[cfg(all(target_os = "linux", feature = "system-text"))]
#[path = "surface-lifecycle/x11.rs"]
pub mod x11;
#[cfg(all(target_os = "linux", feature = "system-text"))]
mod app {
    use super::support::text_page::Page;
    use super::{SurfaceHost, x11::Drawable};
    use plico_wgpu::Renderer;
    use std::{sync::Arc, time::Instant};
    use x11rb::{
        connection::Connection,
        protocol::{Event, xproto::*},
        wrapper::ConnectionExt as _,
    };
    struct State {
        window: Arc<Drawable>,
        renderer: Renderer,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
        page: Page,
        scale: f64,
        dark: bool,
        scroll: f64,
        continuous: bool,
        animate: bool,
        start: Instant,
        frames: usize,
    }
    impl State {
        fn new() -> Result<Self, Box<dyn std::error::Error>> {
            let window = Drawable::open(840, 660);
            let instance = wgpu::Instance::new(
                wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
            );
            let surface = instance.create_surface(window.clone())?;
            let mut renderer = pollster::block_on(Renderer::new_for_surface(&instance, &surface))?;
            let caps = renderer.surface_capabilities(&surface);
            let format = caps
                .formats
                .iter()
                .copied()
                .find(|f| {
                    matches!(
                        f,
                        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                    )
                })
                .unwrap_or(caps.formats[0]);
            let size = window.surface_size();
            let config = wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                color_space: wgpu::SurfaceColorSpace::Srgb,
                width: size.width.max(1),
                height: size.height.max(1),
                present_mode: wgpu::PresentMode::Fifo,
                desired_maximum_frame_latency: 2,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
            };
            renderer.configure_surface(&surface, &config);
            let scale = window.scale_factor();
            let page = Page::new(&mut renderer, scale, false)?;
            println!(
                "window adapter={:?} format={format:?} scale={scale}",
                renderer.adapter_info()
            );
            Ok(Self {
                window,
                renderer,
                surface,
                config,
                page,
                scale,
                dark: false,
                scroll: 0.,
                continuous: false,
                animate: false,
                start: Instant::now(),
                frames: 0,
            })
        }
        fn rebuild(&mut self) -> Result<(), Box<dyn std::error::Error>> {
            self.page = Page::new(&mut self.renderer, self.scale, self.dark)?;
            println!(
                "rebuilt text: scale={} dark={} continuous={}",
                self.scale, self.dark, self.continuous
            );

            Ok(())
        }
        fn draw(&mut self) -> Result<(), Box<dyn std::error::Error>> {
            let size = self.window.surface_size();
            if size.width == 0 || size.height == 0 {
                return Ok(());
            }
            if self.config.width != size.width || self.config.height != size.height {
                self.config.width = size.width;
                self.config.height = size.height;
                self.renderer.configure_surface(&self.surface, &self.config);
            }
            let frame = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame)
                | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Outdated => {
                    self.renderer.configure_surface(&self.surface, &self.config);

                    return Ok(());
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(());
                }
                other => return Err(format!("surface acquisition failed: {other:?}").into()),
            };
            let offset = -self.scroll * self.scale
                + if self.animate {
                    (self.start.elapsed().as_secs_f64() * 1.3).sin() * 30. * self.scale
                } else {
                    0.
                };
            let mut quads = self.page.quads.clone();
            for q in &mut quads {
                q.rect[1] += offset as f32;
            }
            let draws = self.page.draws(&quads, offset, self.continuous);
            self.renderer.render_to_view(
                &draws,
                [size.width, size.height],
                self.page.background,
                self.start.elapsed().as_secs_f32(),
                &frame.texture.create_view(&Default::default()),
                self.config.format,
            )?;
            self.window.pre_present_notify();
            self.renderer.present(frame);
            self.frames += 1;
            if self.frames == 1 {
                println!(
                    "presented first frame; text stats={:?}",
                    self.renderer.text_stats()
                );
            }

            Ok(())
        }
    }

    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut state = State::new()?;
        let window = state.window.clone();
        let c = &window.conn;
        let id = window.id.get();
        let protocols = c.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
        let close = c.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
        c.change_property32(PropMode::REPLACE, id, protocols, AtomEnum::ATOM, &[close])?;
        c.change_property8(
            PropMode::REPLACE,
            id,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"Plico wgpu - system text",
        )?;
        let mut hints = x11rb::properties::WmSizeHints::new();
        hints.min_size = Some((500, 400));
        hints.set_normal_hints(c, id)?;
        c.change_window_attributes(
            id,
            &ChangeWindowAttributesAux::new().event_mask(
                EventMask::EXPOSURE
                    | EventMask::STRUCTURE_NOTIFY
                    | EventMask::KEY_PRESS
                    | EventMask::BUTTON_PRESS,
            ),
        )?;
        window.show();
        loop {
            let next = if state.animate {
                c.poll_for_event()?
            } else {
                Some(c.wait_for_event()?)
            };
            match next {
                Some(Event::ClientMessage(e))
                    if e.type_ == protocols && e.data.as_data32()[0] == close =>
                {
                    break;
                }
                Some(Event::DestroyNotify(_)) => break,
                Some(Event::KeyPress(e)) => {
                    let key = c.get_keyboard_mapping(e.detail, 1)?.reply()?.keysyms[0];
                    if key == 0xff1b {
                        break;
                    }
                    match char::from_u32(key) {
                        Some(' ') => state.animate = !state.animate,
                        Some('d') => state.dark = !state.dark,
                        Some('c') => state.continuous = !state.continuous,
                        Some('1'..='4') => {
                            state.scale =
                                window.scale_factor() * [1., 1.25, 1.5, 2.][key as usize - 49]
                        }
                        _ => continue,
                    }
                    state.rebuild()?;
                }
                Some(Event::ButtonPress(e)) => {
                    state.scroll += match e.detail {
                        4 => -24.,
                        5 => 24.,
                        _ => continue,
                    }
                }
                Some(Event::Expose(_) | Event::ConfigureNotify(_)) | None => {}
                _ => continue,
            }
            state.draw()?;
        }
        Ok(())
    }
}
#[cfg(all(target_os = "linux", feature = "system-text"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    app::run()
}
#[cfg(not(all(target_os = "linux", feature = "system-text")))]
fn main() {
    eprintln!("The system-text window currently requires Linux and system-text.");
}
