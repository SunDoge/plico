//! Loading.dev's 29 animated progress indicators.
//! @family Feedback
use plico::prelude::*;
use std::time::Duration;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let paused = cx.state(|| false);
    let uniform = cx.state(|| false);
    let mut hold = paused.get();
    let mut one_second = uniform.get();
    column(cx).width_percent(100.).gap(12.) + |cx| {
        row(cx).flex_wrap(FlexWrap::Wrap).gap(12.) + |cx| {
            switch(cx, "Pause animations", &mut hold);
            switch(cx, "One-second cycles", &mut one_second);
        };
        row(cx).width_percent(100.).flex_wrap(FlexWrap::Wrap).gap(8.) + |cx| {
            let options = LoadingOptions {
                size: 40.,
                paused: hold,
                duration: if one_second { Duration::from_secs(1) } else { Duration::ZERO },
                ..Default::default()
            };
            for kind in LoadingKind::ALL {
                cx.keyed(kind.name(), |cx| {
                    column(cx).width(94.).gap(4.).align(Align::Center) + |cx| {
                        loading_indicator(cx, kind, kind.name(), options);
                        text(cx, kind.name());
                    };
                });
            }
        };
    };
    paused.set(hold);
    uniform.set(one_second);
}
