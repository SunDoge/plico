use super::*;

pub(super) fn command(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let full = &mut state.command;
    let selected = frame.time.map_or(*full, |_| frame.show(2.0, 4.));
    let lift = cx
        .animate_to(f32::from(selected), Animation::SNAPPY)
        .clamp(0., 1.);
    row()
        .height(32.)
        .gap(4.)
        .align(Align::Center)
        .show(cx, |cx| {
            column().height(24.).width(139.).clip(true).show(cx, |cx| {
                for (i, label) in ["plico run", "plico run --release"].into_iter().enumerate() {
                    let offset = (i as f32 - lift) * 24.;
                    column()
                        .key(i)
                        .absolute(0., 3.)
                        .translate(0., offset)
                        .show(cx, |cx| {
                            text(label)
                                .font_size(11.)
                                .font_family(MONO.clone())
                                .color(frame.look.ink)
                                .show(cx);
                        });
                }
            });
            if button(if selected { "Release" } else { "Debug" })
                .height(30.)
                .radius(15.)
                .show(cx)
                .clicked()
            {
                update_state(cx, full, !selected);
            }
        });
}

pub(super) fn export(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let started = &mut state.export;
    let now = cx.now();
    let elapsed = started.map(|start| now.saturating_sub(start).as_secs_f32());
    let phase = frame
        .phase(0.2, 4.)
        .map(|p| p * 4.)
        .or(elapsed)
        .unwrap_or(0.);
    let start_pending = if frame.time.is_some() { 1.1 } else { 0.2 };
    let pending = (start_pending..2.2).contains(&phase);
    let complete = (2.2..3.4).contains(&phase);
    let width = cx.animate_to(if pending { 42. } else { 148. }, Animation::SNAPPY);
    if frame.time.is_none()
        && let Some(start) = *started
    {
        if pending && !cx.display_preferences().reduce_motion {
            cx.request_animation_frame();
        }
        for boundary in [200, 2200, 3400] {
            let deadline = start + Duration::from_millis(boundary);
            if deadline > now {
                cx.request_rebuild_at(deadline);
                break;
            }
        }
    }
    if button_base("Export frames")
        .width(width.max(42.))
        .height(42.)
        .radius(21.)
        .clip(true)
        .background(frame.look.ink)
        .align(Align::Center)
        .justify(Justify::Center)
        .disabled(pending || complete)
        .show_children(cx, |cx| {
            let foreground = frame.look.card;
            if pending {
                progress_ring_sized(
                    cx,
                    (phase - start_pending) / (2.2 - start_pending),
                    19.,
                    2.,
                    foreground,
                    frame.look.muted,
                );
            } else {
                text(if complete {
                    "Exported ✓"
                } else {
                    "Export frames"
                })
                .font_size(14.)
                .weight(650)
                .color(foreground)
                .show(cx);
            }
        })
        .response
        .clicked()
    {
        update_state(cx, started, Some(now));
    }
}

pub(super) fn reaction(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let liked = &mut state.reaction;
    let on = frame.time.map_or(*liked, |_| frame.show(1.2, 3.));
    let scale = cx.animate_to(if on { 1.16 } else { 1. }, Animation::BOUNCY);
    let color = if on {
        frame.look.coral
    } else {
        frame.look.muted
    };
    if button_base("Like preview")
        .height(36.)
        .padding_x(12.)
        .radius(18.)
        .background(frame.look.soft)
        .gap(8.)
        .align(Align::Center)
        .show_children(cx, |cx| {
            column().scale(scale).show(cx, |cx| {
                text(if on { "♥" } else { "♡" })
                    .font_size(22.)
                    .color(color)
                    .show(cx);
            });
            text_fmt(format_args!("{}", if on { "1,285" } else { "1,284" }))
                .font_size(17.)
                .weight(600)
                .color(frame.look.ink)
                .show(cx);
        })
        .response
        .clicked()
    {
        update_state(cx, liked, !on);
    }
}

#[component]
pub(super) fn seats(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let count = &mut state.seats;
    let value = frame
        .phase(0.8, 4.)
        .map_or(*count, |p| 3 + (swell(p) * 3.).round() as i32);
    row().align(Align::Center).gap(10.).show(cx, |cx| {
        if component_view(|cx| seat_button(cx, "Remove seat", "−", value == 1, frame.look)).show(cx)
        {
            update_state(cx, count, value - 1);
        }
        column().width(18.).show(cx, |cx| {
            text_fmt(format_args!("{value}"))
                .font_size(20.)
                .weight(700)
                .color(frame.look.ink)
                .show(cx);
        });
        if component_view(|cx| seat_button(cx, "Add seat", "+", value == 8, frame.look)).show(cx) {
            update_state(cx, count, value + 1);
        }
        text("of 8").font_size(13.).color(frame.look.muted).show(cx);
    });
}

pub(super) fn seat_button(
    cx: &mut Ui<'_>,
    label: &str,
    symbol: &str,
    disabled: bool,
    look: Look,
) -> bool {
    button_base(label)
        .width(34.)
        .height(34.)
        .radius(17.)
        .background(look.soft)
        .disabled(disabled)
        .align(Align::Center)
        .justify(Justify::Center)
        .show_children(cx, |cx| {
            text(symbol)
                .font_size(19.)
                .color(if disabled { look.muted } else { look.ink })
                .show(cx);
        })
        .response
        .clicked()
}

pub(super) fn checklist(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let levels = &mut state.checklist;
    let mut checks = *levels;
    let labels = [
        "Review layout",
        "Check contrast",
        "Tune springs",
        "Share the preview",
    ];
    let phase = frame.phase(2.2, 6.).map(swell);
    for (i, label) in labels.into_iter().enumerate() {
        let mut checked = phase.map_or(checks[i], |p| p * 4. > i as f32 + 0.3);
        if checkbox(label, &mut checked).key(i).show(cx).changed() {
            checks[i] = checked;
        }
    }
    update_state(cx, levels, checks);
}

pub(super) fn view(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let saved = &mut state.view;
    let selected = frame.phase(0.4, 6.).map_or(*saved, |p| (p * 4.) as usize);
    let entries = [
        ("Files", &icons::FOLDER),
        ("Layers", &icons::LAYERS),
        ("Notes", &icons::MESSAGE_SQUARE),
        ("Tools", &icons::SLIDERS_HORIZONTAL),
    ];
    row().align(Align::Center).gap(2.).show(cx, |cx| {
        for (i, (label, asset)) in entries.into_iter().enumerate() {
            let p = cx
                .animate_to_keyed(i, f32::from(i == selected), Animation::SNAPPY)
                .clamp(0., 1.);
            if button_base(label)
                .key(i)
                .width(29. + p * 47.)
                .height(35.)
                .radius(17.5)
                .clip(true)
                .padding_x(7.)
                .gap(5.)
                .align(Align::Center)
                .background(cx.theme().with_alpha(frame.look.soft, p))
                .show_children(cx, |cx| {
                    column().size(15., 15.).shrink(0.).show(cx, |cx| {
                        svg(asset).size(15., 15.).show(cx);
                    });
                    if p > 0.01 {
                        column().shrink(0.).show(cx, |cx| {
                            text(label)
                                .font_size(11.)
                                .color(frame.look.ink)
                                .opacity(p)
                                .show(cx);
                        });
                    }
                })
                .response
                .clicked()
            {
                update_state(cx, saved, i);
            }
        }
    });
}
