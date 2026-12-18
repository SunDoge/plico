use super::{Toplevel, sctk};
use sctk::{
    compositor::SurfaceData,
    output::{OutputInfo, OutputState},
};
use wayland_client::{
    Proxy,
    protocol::wl_output::{Transform, WlOutput},
};

pub(super) struct MonitorMode {
    pub size: [u32; 2],
    pub refresh_millihertz: Option<u32>,
}

impl MonitorMode {
    fn from_output(output: &OutputInfo) -> Option<Self> {
        let mode = output.modes.iter().find(|mode| mode.current)?;
        let (width, height) = mode.dimensions;
        if width <= 0 || height <= 0 {
            return None;
        }
        let mut size = [width as u32, height as u32];
        if matches!(
            output.transform,
            Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
        ) {
            size.swap(0, 1);
        }
        Some(Self {
            size,
            refresh_millihertz: (mode.refresh_rate > 0).then_some(mode.refresh_rate as u32),
        })
    }
}

impl Toplevel {
    pub fn update_monitor(&mut self, outputs: &OutputState, removed: Option<&WlOutput>) {
        let surface = self.surface.role.wl_surface();
        let legacy_scale = !self.fractional_preferred && self.surface.uses_output_scale();
        self.monitor = None;
        let Some(data) = surface.data::<SurfaceData<()>>() else {
            return;
        };
        let mut scale = 0;
        for output in data
            .outputs()
            .filter(|output| removed != Some(output))
            .filter_map(|output| outputs.info(&output))
        {
            // As in Winit, use the first entered output with a current mode.
            if self.monitor.is_none() {
                self.monitor = MonitorMode::from_output(&output);
            }
            if legacy_scale {
                scale = scale.max(output.scale_factor);
            } else if self.monitor.is_some() {
                break;
            }
        }
        // With no live output, keep the last scale until the compositor moves the window.
        if scale > 0 {
            self.metrics.scale_factor = f64::from(scale);
        }
    }
}
