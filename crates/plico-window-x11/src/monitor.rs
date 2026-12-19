//! Cache RandR outputs across frames. Any CRTC change invalidates the snapshot.
use super::*;
use x11rb::protocol::randr::{self, ModeFlag, NotifyMask};
pub(super) struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub rate: Option<u32>,
}
pub(super) fn query(c: &XCBConnection, index: usize) -> Vec<Monitor> {
    let screen = &c.setup().roots[index];
    let mut monitors = vec![];
    if randr::query_version(c, 1, 3)
        .ok()
        .and_then(|r| r.reply().ok())
        .is_some()
    {
        let _ = randr::select_input(
            c,
            screen.root,
            NotifyMask::SCREEN_CHANGE | NotifyMask::CRTC_CHANGE | NotifyMask::OUTPUT_CHANGE,
        );
        if let Some(resources) = randr::get_screen_resources_current(c, screen.root)
            .ok()
            .and_then(|r| r.reply().ok())
        {
            for id in resources.crtcs {
                let Some(crtc) = randr::get_crtc_info(c, id, resources.config_timestamp)
                    .ok()
                    .and_then(|r| r.reply().ok())
                else {
                    continue;
                };
                if crtc.width == 0 || crtc.height == 0 {
                    continue;
                }
                let rate = resources
                    .modes
                    .iter()
                    .find(|m| m.id == crtc.mode)
                    .and_then(|m| {
                        let mut total = u64::from(m.htotal) * u64::from(m.vtotal);
                        let mut clock = u64::from(m.dot_clock) * 1000;
                        if m.mode_flags.contains(ModeFlag::DOUBLE_SCAN) {
                            total *= 2;
                        }
                        if m.mode_flags.contains(ModeFlag::INTERLACE) {
                            clock *= 2;
                        }
                        u32::try_from((clock + total / 2).checked_div(total)?)
                            .ok()
                            .filter(|hz| *hz > 0)
                    });
                monitors.push(Monitor {
                    x: crtc.x.into(),
                    y: crtc.y.into(),
                    width: crtc.width.into(),
                    height: crtc.height.into(),
                    rate,
                });
            }
        }
    }
    if monitors.is_empty() {
        monitors.push(Monitor {
            x: 0,
            y: 0,
            width: screen.width_in_pixels.into(),
            height: screen.height_in_pixels.into(),
            rate: None,
        });
    }
    monitors
}
impl X11Loop {
    pub(super) fn monitor(&self, w: &Client) -> &Monitor {
        let m = w.metrics;
        let x = m.outer_x.unwrap_or(0);
        let y = m.outer_y.unwrap_or(0);
        self.monitors
            .iter()
            .max_by_key(|o| {
                let overlap = |x: i32, w: u32, left: i32, width: u32| {
                    ((x + w as i32).min(left + width as i32) - x.max(left)).max(0) as u32
                };
                overlap(x, m.physical_width, o.x, o.width)
                    * overlap(y, m.physical_height, o.y, o.height)
            })
            .unwrap()
    }
}
