//! MyGO ui/mobile/controls.go (MIT, 2b2ff53d).
use super::Look;
use crate::{BoxShadow, prelude::*};
use std::time::Duration;

/// A platform-sized switch. Returns true on the frame input changes the value.
#[component]
pub fn mobile_switch(cx: &mut UiContext, label: &str, on: &mut bool, look: Look) -> bool {
    let apple = look.resolve(cx) == Look::Cupertino;
    let (width, height) = if apple { (51., 31.) } else { (52., 32.) };
    switch_base(cx, label, on)
        .width(width)
        .height(height)
        .radius(height / 2.)
        .children(|cx, state| {
            if state.changed() {
                cx.haptic(crate::HapticFeedback::Light);
            }
            let progress = cx.animate(
                "knob",
                f32::from(state.checked()),
                Duration::from_millis(180),
            );
            let active = if apple {
                Color::Literal(0x34c759)
            } else {
                Color::Accent
            };
            let background = cx.theme().blend(Color::Border, active, progress);
            let diameter = if apple {
                height - 4.
            } else {
                16. + 8. * progress
            };
            let inset = (height - diameter) / 2.;
            let x = inset + progress * (width - height);
            column(cx)
                .absolute(0., 0.)
                .width(width)
                .height(height)
                .radius(height / 2.)
                .background(background)
                .children(|cx| {
                    column(cx)
                        .absolute(0., 0.)
                        .translate(x, inset)
                        .width(diameter)
                        .height(diameter)
                        .radius(diameter / 2.)
                        .background(Color::Literal(0xffffff))
                        .shadow(BoxShadow {
                            offset_x: 0.,
                            offset_y: 1.,
                            blur: 3.,
                            spread: 0.,
                            opacity: 0.25,
                            color: Color::Literal(0),
                        })
                        .children(|_| {});
                });
            state.changed()
        })
}
