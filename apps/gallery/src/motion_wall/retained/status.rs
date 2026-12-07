use super::*;

pub(super) fn release(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let (started, released) = &mut state.release;
    let progress = frame
        .phase(0.2, 6.)
        .map(|p| smooth((p - 0.26) * 5.) * smooth((0.82 - p) * 8.));
    let complete = progress.is_some_and(|p| p >= 0.999);
    let width = cx
        .animate_to(
            width.min(if complete { 40. } else { 258. }),
            Animation::SNAPPY,
        )
        .max(1.);
    button_base("Hold to publish")
        .track_press()
        .width(width)
        .height(40.)
        .radius(20.)
        .clip(true)
        .background(frame.look.soft)
        .align(Align::Center)
        .justify(Justify::Center)
        .show_children(cx, |cx| {
            let now = cx.now();
            let p = if let Some(progress) = progress {
                progress
            } else if *released {
                1.
            } else if cx.current_pressed() {
                let start = (*started).unwrap_or(now);
                update_state(cx, started, Some(start));
                let deadline = start + Duration::from_millis(800);
                if now >= deadline {
                    update_state(cx, released, true);
                    1.
                } else if cx.display_preferences().reduce_motion {
                    cx.request_rebuild_at(deadline);
                    0.
                } else {
                    cx.request_animation_frame();
                    now.saturating_sub(start).as_secs_f32() / 0.8
                }
            } else {
                update_state(cx, started, None);
                0.
            };
            let label = if complete {
                "✓"
            } else if p >= 1. {
                "Published ✓"
            } else {
                "Hold to publish"
            };
            text(label)
                .font_size(14.)
                .weight(650)
                .color(frame.look.ink)
                .show(cx);
            let hidden = width * (1. - p);
            if p > 0. {
                // Slide a fixed-size clip across the fill while keeping its
                // copy of the label aligned with the base label.
                column()
                    .absolute(0., 0.)
                    .width(width)
                    .height(40.)
                    .translate(-hidden, 0.)
                    .clip(true)
                    .background(if complete {
                        frame.look.accent
                    } else {
                        frame.look.ink
                    })
                    .show(cx, |cx| {
                        column()
                            .absolute(0., 0.)
                            .width(width)
                            .height(40.)
                            .translate(hidden, 0.)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .show(cx, |cx| {
                                text(label)
                                    .font_size(14.)
                                    .weight(650)
                                    .color(frame.look.card)
                                    .show(cx);
                            });
                    });
            }
        });
}

pub(super) fn status_island(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let (stage, started) = &mut state.status_island;
    let now = cx.now();
    let phase = frame.phase(1.7, 6.);
    let selected = phase.map_or(*stage, |p| (p * 4.) as usize);
    let within = phase.map_or_else(
        || {
            (*started).map_or(0., |start| {
                (now.saturating_sub(start).as_secs_f32() * 0.5).min(1.)
            })
        },
        |p| (p * 4.).fract(),
    );
    if phase.is_none() && selected != 0 && within < 1. {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = *started {
                cx.request_rebuild_at(start + Duration::from_secs(2));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    let w = cx
        .animate_to(
            width.min([68., 225., 170., 222.][selected]),
            Animation::SNAPPY,
        )
        .max(1.);
    let entry = if phase.is_some() {
        smooth(within * 8.)
    } else {
        1.
    };
    let labels = ["Next status", "Uploading", "Focus timer", "Incoming call"];
    if button_base(labels[selected])
        .width(w)
        .height(37.)
        .radius(18.5)
        .clip(true)
        .background(frame.look.soft)
        .align(Align::Center)
        .justify(Justify::Center)
        .show_children(cx, |cx| {
            row()
                .gap(7.)
                .align(Align::Center)
                .opacity(entry)
                .translate(0., 5. * (1. - entry))
                .show(cx, |cx| match selected {
                    1 => {
                        progress_ring_sized(
                            cx,
                            within,
                            21.,
                            2.,
                            frame.look.accent,
                            frame.look.card,
                        );
                        text("Uploading")
                            .font_size(12.)
                            .color(frame.look.ink)
                            .show(cx);
                        text_fmt(format_args!("{:.0}%", within * 100.))
                            .font_size(12.)
                            .color(frame.look.accent)
                            .show(cx);
                    }
                    2 => {
                        text("◷  Focus")
                            .font_size(12.)
                            .color(frame.look.ink)
                            .show(cx);
                        text_fmt(format_args!("04:{:02}", 59 - (within * 10.) as u32))
                            .font_size(12.)
                            .color(frame.look.accent)
                            .show(cx);
                    }
                    3 => {
                        initials(cx, "M", frame.look.accent, 23.);
                        text("Mira is calling")
                            .font_size(12.)
                            .color(frame.look.ink)
                            .show(cx);
                        text("↗").font_size(16.).color(frame.look.accent).show(cx);
                    }
                    _ => {
                        text("•••").font_size(13.).color(frame.look.muted).show(cx);
                    }
                });
        })
        .response
        .clicked()
        && phase.is_none()
    {
        update_state(cx, stage, (selected + 1) % labels.len());
        update_state(cx, started, Some(now));
    }
}

pub(super) fn preview(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let ready = &mut state.preview;
    let on = frame.time.map_or(*ready, |_| frame.show(1.4, 4.));
    let p = cx
        .animate_to(f32::from(on), Animation::SNAPPY)
        .clamp(0., 1.);
    if button_base(if on {
        "Preview ready"
    } else {
        "Prepare preview"
    })
    .width(165. + 18. * p)
    .height(42.)
    .radius(21.)
    .background(if on {
        frame.look.accent
    } else {
        frame.look.ink
    })
    .hover_background(frame.look.accent)
    .align(Align::Center)
    .justify(Justify::Center)
    .gap(9.)
    .show_children(cx, |cx| {
        text(if on {
            "Preview ready"
        } else {
            "Prepare preview"
        })
        .font_size(14.)
        .weight(650)
        .color(frame.look.card)
        .show(cx);
        column().translate(6. * p, 0.).show(cx, |cx| {
            text(if on { "✓" } else { "→" })
                .color(frame.look.card)
                .font_size(17.)
                .show(cx);
        });
    })
    .response
    .clicked()
    {
        update_state(cx, ready, !on);
    }
}
