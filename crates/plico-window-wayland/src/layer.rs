//! Non-activating, pointer-transparent layer-shell windows.
use super::*;
use plico_renderer::{WindowInputMode, WindowLevel};
use sctk::{
    compositor::Region,
    shell::wlr_layer::{
        Anchor, KeyboardInteractivity, Layer, LayerShellHandler, LayerSurface,
        LayerSurfaceConfigure, SurfaceKind,
    },
};
use wayland_client::{Proxy, QueueHandle, protocol::wl_output::WlOutput};

pub(super) fn uses_overlay(options: &WindowOptions) -> bool {
    layer_for_level(options.window_level).is_some()
        && options.input_mode == WindowInputMode::Passthrough
        && !options.decorations
        && !options.activate_on_show
        && !options.maximized
        && !options.fullscreen
}

fn layer_for_level(level: WindowLevel) -> Option<Layer> {
    match level {
        WindowLevel::AlwaysOnTop => Some(Layer::Overlay),
        WindowLevel::AlwaysOnBottom => Some(Layer::Bottom),
        WindowLevel::Normal => None,
    }
}

impl Toplevel {
    pub(super) fn set_layer_level(&mut self, level: WindowLevel) {
        if level == self.options.window_level {
            return;
        }
        let surface::Role::Layer(layer) = &self.surface.role else {
            return;
        };
        if let (SurfaceKind::Wlr(proxy), Some(target)) = (layer.kind(), layer_for_level(level))
            && proxy.version() >= 2
        {
            layer.set_layer(target);
            layer.wl_surface().commit();
            self.options.window_level = level;
        }
    }
}

fn output_at(state: &OutputState, (x, y): (i32, i32)) -> Option<(WlOutput, (i32, i32))> {
    state.outputs().find_map(|output| {
        let info = state.info(&output)?;
        let (left, top) = info.logical_position?;
        let (width, height) = info.logical_size?;
        let offset = (x.saturating_sub(left), y.saturating_sub(top));
        ((0..width).contains(&offset.0) && (0..height).contains(&offset.1))
            .then_some((output, offset))
    })
}

impl WaylandLoop {
    pub(super) fn anchor_top_right(&mut self, key: Key, margin: u32) -> bool {
        let Some(window) = self.state.windows.get(&key) else {
            return false;
        };
        let surface::Role::Layer(layer) = &window.surface.role else {
            return false;
        };
        let margin = margin.min(i32::MAX as u32) as i32;
        layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
        layer.set_margin(margin, margin, 0, 0);
        layer.wl_surface().commit();
        true
    }

    pub(super) fn open_overlay(
        &mut self,
        key: Key,
        options: WindowOptions,
    ) -> Result<(), Whatever> {
        let placement =
            if let Some(position) = options.initial_position.filter(|_| !options.centered) {
                // Read output geometry for an explicitly placed overlay before
                // choosing the display. Centered overlays need no synchronization.
                if output_at(&self.state.output, position).is_none() {
                    self.sync_outputs()?;
                }
                output_at(&self.state.output, position)
            } else {
                None
            };
        let shell = self.layer_shell.as_ref().expect("overlay shell bound");
        let compositor = &self.state.compositor;
        let wl = compositor.create_surface(&self.qh);
        let layer = shell.create_layer_surface(
            &self.qh,
            wl,
            layer_for_level(options.window_level).expect("overlay requires a stacking level"),
            Some(driver::app_id(&options).unwrap_or_else(|| "plico".into())),
            placement.as_ref().map(|(output, _)| output),
        );
        if let Some((_, (x, y))) = placement {
            layer.set_anchor(Anchor::TOP | Anchor::LEFT);
            layer.set_margin(y, 0, 0, x);
        }
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.set_exclusive_zone(-1);
        let (width, height) = options.initial_inner_size;
        layer.set_size(width, height);
        let region =
            Region::new(compositor.as_ref()).whatever_context("Create overlay input region")?;
        layer
            .wl_surface()
            .set_input_region(Some(region.wl_region()));
        let surface = Surface::new(
            self.conn.clone(),
            surface::Role::Layer(layer),
            compositor.clone(),
            &self.globals,
            &self.qh,
        );
        self.mount(key, Arc::new(surface), options, None);
        Ok(())
    }
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if let Some(w) = self.window(layer.wl_surface()) {
            w.close = true;
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        if let Some(w) = self.window(layer.wl_surface()) {
            let (width, height) = configure.new_size;
            let choose = |suggested, requested| if suggested == 0 { requested } else { suggested };
            w.metrics.logical_width = choose(width, w.floating_size.0);
            w.metrics.logical_height = choose(height, w.floating_size.1);
            w.configured = true;
            w.dirty = true;
        }
    }
}
