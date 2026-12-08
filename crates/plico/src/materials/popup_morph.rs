//! Centered glass motion sampled using the host clock.
use std::time::Duration;

// The centered trajectory follow Liquid Glass UI's glass-popup.tsx (MIT).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PopupMorph {
    last: Option<Duration>,
    waiting: f32,
    open: bool,
    lead: crate::OpticalSpring,
    cross: crate::OpticalSpring,
    calm: crate::OpticalSpring,
    drop: crate::OpticalSpring,
    recoil: crate::OpticalSpring,
    content: f32,
}

fn smoothstep(start: f32, end: f32, value: f32) -> f32 {
    let t = ((value - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl PopupMorph {
    pub const EXIT_DURATION: Duration = Duration::from_millis(700);

    pub fn open_at_rest(now: Duration) -> Self {
        let settled = crate::OpticalSpring {
            x: 1.,
            velocity: 0.,
        };
        Self {
            last: Some(now),
            waiting: 0.2,
            open: true,
            lead: settled,
            cross: settled,
            calm: settled,
            drop: settled,
            content: 1.,
            ..Self::default()
        }
    }

    pub fn sample(&mut self, now: Duration, open: bool) -> bool {
        let dt = self
            .last
            .replace(now)
            .map_or(0., |last| now.saturating_sub(last).as_secs_f32());
        let was_open = self.open;
        self.open = open;
        // Advance the previous direction up to the input timestamp.
        let moving = if was_open {
            let before = self.waiting;
            self.waiting += dt;
            let grow_dt = (self.waiting - 0.1).max(0.) - (before - 0.1).max(0.);
            let drop_dt = (self.waiting - 0.2).max(0.) - (before - 0.2).max(0.);
            let mut moving = self.waiting < 0.2;
            if grow_dt > 0. {
                moving |= self.lead.step(1., 30., 1., grow_dt);
                moving |= self.cross.step(1., 16., 0.58, grow_dt);
                moving |= self.calm.step(1., 12., 1., grow_dt);
            }
            if drop_dt > 0. {
                moving |= self.drop.step(1., 9., 1., drop_dt);
            }
            moving |= self.recoil.step(0., 17.5 / 8_f32.sqrt(), 0.6, dt);
            self.content = smoothstep(0., 0.75, self.calm.x);
            moving
        } else {
            let mut moving = self.lead.step(0., 14., 1., dt);
            moving |= self.cross.step(0., 14., 1., dt);
            moving |= self.calm.step(0., 14., 1., dt);
            moving |= self.drop.step(0., 14., 1., dt);
            moving |= self.recoil.step(0., 14., 1., dt);
            self.content =
                (self.content - dt / 0.12)
                    .max(0.)
                    .min(smoothstep(0., 0.75, self.calm.x));
            moving
        };
        if open && !was_open {
            if self.lead.x > 0.02 {
                self.waiting = 0.2;
            } else {
                self.waiting = 0.;
                self.recoil.velocity += 1.;
            }
        }
        if !open
            && self.lead.x.max(self.cross.x).max(self.calm.x) < 0.004
            && self.recoil.x.abs() < 0.006
        {
            *self = Self {
                last: Some(now),
                ..Self::default()
            };
            return false;
        }
        moving || open != was_open
    }

    fn frame(&self, from_top: bool) -> [f32; 5] {
        let lead = self.lead.x.clamp(0., 1.);
        let direction = if from_top { 1. } else { -1. };
        let throw = direction * 80. * (self.recoil.x * 128.).round() / 128.;
        let carry = -direction * 60. * (lead - self.drop.x.clamp(0., lead));
        [
            lead,
            self.cross.x.clamp(0., 1.15),
            self.calm.x.clamp(0., 1.),
            throw,
            carry,
        ]
    }
}

pub struct PopupMorphPose {
    pub bounds: [f32; 4],
    pub radius: f32,
    pub frost: f32,
    pub expanded_face: bool,
    pub trigger_label_opacity: f32,
    pub trigger_shift: f32,
    pub content_opacity: f32,
    pub content_scale: f32,
    pub content_blur: f32,
}

impl PopupMorph {
    pub fn pose(
        &self,
        anchor: [f32; 4],
        panel: [f32; 4],
        radius: f32,
        menu: bool,
    ) -> PopupMorphPose {
        let [lead, cross, calm, throw, carry] = self.frame(menu);
        let size = |rect: [f32; 4]| [rect[2] - rect[0], rect[3] - rect[1]];
        let center = |rect: [f32; 4]| [(rect[0] + rect[2]) * 0.5, (rect[1] + rect[3]) * 0.5];
        let a_size = size(anchor);
        let p_size = size(panel);
        let a_center = center(anchor);
        let p_center = center(panel);
        let tall = (p_size[1] - a_size[1]).abs() >= (p_size[0] - a_size[0]).abs();
        let [fx, fy] = if tall { [cross, lead] } else { [lead, cross] };
        let lerp = |a, b, mix| a + (b - a) * mix;
        let w = lerp(a_size[0], p_size[0], fx).max(2.);
        let h = lerp(a_size[1], p_size[1], fy).max(2.);
        let x = lerp(a_center[0], p_center[0], fx);
        let y = lerp(a_center[1] + throw, p_center[1], fy) + carry;
        let round = w.min(h) * 0.5;
        PopupMorphPose {
            bounds: [x - w * 0.5, y - h * 0.5, x + w * 0.5, y + h * 0.5],
            radius: lerp(round, radius.min(round), smoothstep(0.3, 1., calm)),
            frost: smoothstep(0., 0.05, calm),
            expanded_face: lead > 0.,
            trigger_label_opacity: 1. - smoothstep(0., 0.02, lead),
            trigger_shift: throw,
            content_opacity: self.content,
            content_scale: ((w / p_size[0].max(1.)) * (h / p_size[1].max(1.)))
                .sqrt()
                .clamp(0.1, 1.5),
            content_blur: 5.5 * (1. - smoothstep(0., 1., calm)),
        }
    }
}
