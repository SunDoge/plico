//! Stretched glass follows the Liquid Glass UI trajectory in glass-popup.tsx (MIT).
use std::time::Duration;

#[derive(Clone, Copy, Default)]
pub struct PopupList {
    last: Option<Duration>,
    open: bool,
    time: f32,
}

impl PopupList {
    const END: f32 = 0.82;
    const REVEAL_START: f32 = 0.307;
    pub const EXIT_DURATION: Duration = Duration::from_millis(348);

    pub fn open_at_rest(now: Duration) -> Self {
        Self {
            last: Some(now),
            open: true,
            time: Self::END,
        }
    }

    pub fn sample(&mut self, now: Duration, open: bool) -> bool {
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| now.saturating_sub(last).as_secs_f32());
        let pace = if self.open { 1. } else { -26. / 11. };
        self.time = (self.time + dt * pace).clamp(0., Self::END);
        self.open = open;
        if open {
            self.time < Self::END
        } else {
            self.time > 0.
        }
    }

    pub fn frame(&self) -> [f32; 3] {
        let time = self.time;
        let critical = |rate: f32, t: f32| {
            let phase = rate * t;
            1. - (1. + phase) * (-phase).exp()
        };
        let opening = if time == Self::END {
            1.
        } else {
            critical(11., time)
        };
        // Preserve the neck's upward velocity when switching from attachment
        // to the release spring. Otherwise it immediately flattens after the click.
        const DETACH: f32 = 0.048;
        let attach = critical(28., time.min(DETACH));
        let released = (time - DETACH).max(0.);
        let attach_velocity = 28_f32.powi(2) * DETACH * (-28. * DETACH).exp();
        let bridge =
            (attach + (attach_velocity + 5.6 * attach) * released) * (-5.6 * released).exp();
        let release_tail = 1. - ((time - 0.72) / (Self::END - 0.72)).clamp(0., 1.);
        let bridge = bridge * release_tail;
        let reveal = (time - Self::REVEAL_START).max(0.);
        [opening, bridge, reveal]
    }

    /// Shorten the interval for long menus so the last item can still settle.
    pub fn row_opacity(reveal: f32, index: usize, count: usize) -> f32 {
        if reveal >= Self::END - Self::REVEAL_START {
            return 1.;
        }
        const FADE: f32 = 0.22;
        let delay = (0.06_f32)
            .min((Self::END - Self::REVEAL_START - FADE) / count.saturating_sub(1).max(1) as f32);
        ((reveal - index as f32 * delay) / FADE).clamp(0., 1.)
    }
}

/// Shader bounds and the geometry of each half of the same glass silhouette.
#[doc(hidden)]
pub struct PopupListPose {
    pub panel: [f32; 4],
    pub radius: f32,
    pub halves: [[f32; 12]; 2],
}

impl PopupListPose {
    pub fn new(
        anchor: [f32; 4],
        panel: [f32; 4],
        flipped: bool,
        radius: f32,
        opening: f32,
        tension: f32,
    ) -> Self {
        let [left, top, right, bottom] = panel;
        let anchor_width = anchor[2] - anchor[0];
        let anchor_mid = (anchor[0] + anchor[2]) * 0.5;
        let anchor_height = anchor[3] - anchor[1];
        let direction = if flipped { -1. } else { 1. };
        let edge = if flipped { anchor[1] } else { anchor[3] };
        let near = if flipped { bottom } else { top };
        let far = if flipped { top } else { bottom };
        let near_progress = (opening / 0.3).clamp(0., 1.);
        let ease = near_progress * near_progress * (3. - 2. * near_progress);
        let near_start = edge - direction * 6.;
        let leading = near_start + (near - direction * 11. * tension - near_start) * ease;
        let far_start = edge - direction;
        let trailing = far_start + (far - far_start) * opening;
        let width = 0.6 * anchor_width + (right - left - 0.6 * anchor_width) * opening;
        let height = (trailing - leading).abs().max(1.);
        let x = anchor_mid + ((left + right) * 0.5 - anchor_mid) * opening;
        let y = leading.min(trailing);
        let trigger_center = [anchor_mid, (anchor[1] + anchor[3]) * 0.5];
        let panel_center = [x, y + height * 0.5];
        let reach = (direction * (if flipped { y } else { y + height } - edge) / 90.).clamp(0., 1.);
        let softness = 50. * tension * reach * reach * (3. - 2. * reach);
        let neck = anchor_width * (0.2 + 0.4 * tension);
        let radius = radius * (1. + 0.8 * tension);
        let joined_radius = radius.min(height * 0.5).min(width * 0.5);
        let geometry = |center: [f32; 2], half| {
            [
                trigger_center[0] - center[0],
                trigger_center[1] - center[1],
                anchor_width,
                anchor_height,
                panel_center[0] - center[0],
                panel_center[1] - center[1],
                width,
                height,
                joined_radius,
                softness,
                neck,
                half,
            ]
        };
        Self {
            panel: [x - width * 0.5, y, x + width * 0.5, y + height],
            radius,
            halves: [
                geometry(trigger_center, -direction),
                geometry(panel_center, direction),
            ],
        }
    }
}
