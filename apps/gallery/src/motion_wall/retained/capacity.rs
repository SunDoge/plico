use super::*;

pub(super) fn storage(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let (expanded, started) = &mut state.storage;
    let now = cx.now();
    let phase = frame.phase(0.9, 6.);
    let current = started.map(|start| now.saturating_sub(start).as_secs_f32() / 1.4);
    let wants_detail = phase.map_or(*expanded, |p| (0.18..0.88).contains(&p));
    let detail = cx
        .animate_to(f32::from(wants_detail), Animation::SNAPPY)
        .clamp(0., 1.);
    let progress = phase.map(|p| (p - 0.31) / 0.31).or(current).unwrap_or(-1.);
    let recovered = smooth((progress - 0.8) * 5.) * 3.8;
    let amount = 74.2 - recovered;
    if phase.is_none() && current.is_some_and(|p| p < 1.) {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = *started {
                cx.request_rebuild_at(start + Duration::from_millis(1400));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    row().align(Align::Baseline).gap(6.).show(cx, |cx| {
        text_fmt(format_args!("{amount:.1}"))
            .font_family(MONO.clone())
            .font_size(36.)
            .weight(650)
            .color(frame.look.ink)
            .show(cx);
        text("GB of 128")
            .font_size(13.)
            .color(frame.look.muted)
            .show(cx);
    });
    let portions = [
        ("Images", 31.4, frame.look.accent),
        ("Builds", 22.6 - recovered, frame.look.coral),
        ("Other", 20.2, Color::Literal(0x8dabb9)),
    ];
    row()
        .width_full()
        .height(8.)
        .gap(3.)
        .radius(4.)
        .background(frame.look.soft)
        .show(cx, |cx| {
            for (label, value, color) in portions {
                column()
                    .key(label)
                    .height(8.)
                    .width((width - 9.).max(0.) * value / 128.)
                    .radius(4.)
                    .background(color)
                    .show(cx, |_| {});
            }
        });
    column().gap(2.).show(cx, |cx| {
        for (label, value, color) in portions {
            column().key(label).gap(2.).width_full().show(cx, |cx| {
                if button_base(label)
                    .width_full()
                    .height(21.)
                    .padding(0.)
                    .align(Align::Center)
                    .gap(7.)
                    .disabled(label != "Builds")
                    .show_children(cx, |cx| {
                        column()
                            .width(7.)
                            .height(7.)
                            .radius(3.5)
                            .background(color)
                            .show(cx, |_| {});
                        text(label)
                            .font_size(13.)
                            .grow(1.)
                            .color(frame.look.ink)
                            .show(cx);
                        text_fmt(format_args!("{value:.1} GB"))
                            .font_size(12.)
                            .color(frame.look.muted)
                            .show(cx);
                    })
                    .response
                    .clicked()
                {
                    update_state(cx, expanded, !wants_detail);
                }
                if label == "Builds" && detail > 0. {
                    row()
                        .height(34. * detail)
                        .clip(true)
                        .opacity(detail)
                        .align(Align::Center)
                        .justify(Justify::SpaceBetween)
                        .padding_x(6.)
                        .radius(7.)
                        .background(frame.look.soft)
                        .show(cx, |cx| {
                            text("Build cache")
                                .font_size(12.)
                                .color(frame.look.muted)
                                .show(cx);
                            if (0. ..1.).contains(&progress) {
                                progress_ring_sized(
                                    cx,
                                    progress,
                                    18.,
                                    2.,
                                    frame.look.accent,
                                    frame.look.card,
                                );
                            } else if button(if progress >= 1. {
                                "3.8 GB freed"
                            } else {
                                "Free 3.8 GB"
                            })
                            .ghost()
                            .height(25.)
                            .disabled(progress >= 1.)
                            .show(cx)
                            .clicked()
                            {
                                update_state(cx, started, Some(now));
                            }
                        });
                }
            });
        }
    });
}

pub(super) fn plan(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (choice, started) = &mut state.plan;
    let now = cx.now();
    let phase = frame
        .phase(1.0, 6.)
        .map(|p| (p - 0.43) * 6.)
        .or_else(|| started.map(|start| now.saturating_sub(start).as_secs_f32()))
        .unwrap_or(-1.);
    let busy = (0. ..0.9).contains(&phase);
    let confirmed = phase >= 0.9 && (phase < 1.8 || frame.time.is_none());
    if busy && frame.time.is_none() {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = *started {
                cx.request_rebuild_at(start + Duration::from_millis(900));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    let mut selected = frame
        .time
        .map_or(*choice, |_| usize::from(frame.show(1.2, 6.)));
    if segmented(&mut selected, &["Monthly", "Yearly"]).show(cx) {
        update_state(cx, choice, selected);
    }
    let mix = cx
        .animate_to(selected as f32, Animation::SNAPPY)
        .clamp(0., 1.);
    row().align(Align::Baseline).gap(4.).show(cx, |cx| {
        column().shrink(0.).clip(true).show(cx, |cx| {
            // Keep the first price in flow so Taffy can measure its width and baseline.
            column().translate(0., -43. * mix).show(cx, |cx| {
                text("$24")
                    .opacity(1. - mix)
                    .font_size(35.)
                    .weight(700)
                    .color(frame.look.ink)
                    .show(cx);
            });
            column()
                .absolute(0., 0.)
                .translate(0., 43. * (1. - mix))
                .show(cx, |cx| {
                    text("$18")
                        .opacity(mix)
                        .font_size(35.)
                        .weight(700)
                        .color(frame.look.ink)
                        .show(cx);
                });
        });
        text("/ month")
            .font_size(14.)
            .color(frame.look.muted)
            .show(cx);
    });
    column().gap(5.).show(cx, |cx| {
        text("✓  Shared workspaces")
            .font_size(13.)
            .color(frame.look.muted)
            .show(cx);
        text("✓  Private builds")
            .font_size(13.)
            .color(frame.look.muted)
            .show(cx);
    });
    let size = cx
        .animate_to(if busy { 36. } else { 150. }, Animation::SNAPPY)
        .max(36.);
    let name = if confirmed {
        "Studio selected"
    } else {
        "Select Studio"
    };
    if button_base(name)
        .width(size)
        .height(36.)
        .radius(18.)
        .clip(true)
        .background(if confirmed {
            frame.look.accent
        } else {
            frame.look.ink
        })
        .align(Align::Center)
        .justify(Justify::Center)
        .disabled(busy || confirmed)
        .show_children(cx, |cx| {
            if busy {
                progress_ring_sized(cx, phase / 0.9, 17., 2., frame.look.card, frame.look.muted);
            } else {
                text(name)
                    .font_size(13.)
                    .weight(650)
                    .color(frame.look.card)
                    .show(cx);
            }
        })
        .response
        .clicked()
    {
        update_state(cx, started, Some(now));
    }
}

pub(super) fn activity(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let quiet = &mut state.activity;
    let mut enabled = frame.time.map_or(*quiet, |_| frame.show(0.8, 6.));
    let focus = cx
        .animate_to(f32::from(enabled), Animation::SMOOTH)
        .clamp(0., 1.);
    let phase = frame.phase(0.4, 4.).unwrap_or(0.);
    let cycle = frame
        .time
        .map_or(0, |time| ((time + 0.4) / 4.) as usize % 3);
    let entries = [
        ("M", "Mira", "Added a review"),
        ("J", "Jules", "Merged the preview"),
        ("R", "Ren", "Shared three frames"),
    ];
    column().height(124.).clip(true).show(cx, |cx| {
        for i in 0..4 {
            let (initial, name, action) = entries[(i + cycle) % entries.len()];
            let step = smooth((phase - 0.78) / 0.22);
            let offset = -40. * step + focus * (68. + 12. * i as f32);
            row()
                .key(i)
                .absolute(0., 40. * i as f32)
                .translate(0., offset)
                .opacity(1. - focus)
                .width_full()
                .height(37.)
                .gap(9.)
                .align(Align::Center)
                .show(cx, |cx| {
                    let color = [
                        frame.look.accent,
                        frame.look.coral,
                        Color::Literal(0x587492),
                    ][(i + cycle) % 3];
                    column()
                        .width(27.)
                        .height(27.)
                        .radius(13.5)
                        .background(color)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .show(cx, |cx| {
                            text(initial)
                                .font_size(12.)
                                .weight(700)
                                .color(Color::Literal(0xffffff))
                                .show(cx);
                        });
                    column().show(cx, |cx| {
                        text(name)
                            .font_size(13.)
                            .weight(650)
                            .color(frame.look.ink)
                            .show(cx);
                        text(action).font_size(12.).color(frame.look.muted).show(cx);
                    });
                });
        }
        if focus > 0. {
            column()
                .absolute(0., 47.)
                .translate(0., 8. * (1. - focus))
                .show(cx, |cx| {
                    text("Notifications silenced")
                        .font_size(13.)
                        .opacity(focus)
                        .color(frame.look.muted)
                        .show(cx);
                });
        }
    });
    if switch("Focus mode", &mut enabled).show(cx).changed() {
        update_state(cx, quiet, enabled);
    }
}

pub(super) fn scenes(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let selected = &mut state.scenes;
    let phase = frame
        .phase(1.0, PERIOD)
        .map(|phase| phase * 3.)
        .unwrap_or_else(|| {
            cx.animate_to(
                (*selected) as f32,
                Animation::tween(Duration::from_millis(460), Easing::EaseInOut),
            )
        });
    let index = phase as usize % PHOTOS.len();
    let next = (index + 1) % PHOTOS.len();
    let travel = if frame.time.is_some() {
        smooth((phase.fract() - 0.78) / 0.22)
    } else {
        phase.fract()
    };
    let height = 168.;
    column()
        .height(height)
        .width_full()
        .radius(11.)
        .clip(true)
        .background(frame.look.soft)
        .show(cx, |cx| {
            for (photo_index, offset) in [(index, -travel), (next, 1. - travel)] {
                if offset < 1. {
                    photo(cx, photo_index, width, height, width * offset);
                }
            }
        });
    let active = if travel < 0.5 { index } else { next };
    row()
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .show(cx, |cx| {
            text(["Canyon", "Alpine", "Dunes"][active])
                .font_size(14.)
                .weight(600)
                .color(frame.look.ink)
                .show(cx);
            if button("Next photo ›")
                .ghost()
                .height(28.)
                .show(cx)
                .clicked()
            {
                let next = *selected + 1;
                update_state(cx, selected, next);
            }
        });
}

pub(super) fn photo(cx: &mut Ui<'_>, index: usize, width: f32, height: f32, offset: f32) {
    let ratio = [1050. / 1575., 1050. / 701., 1050. / 700.][index];
    let w = width.max(height * ratio);
    let h = w / ratio;
    column()
        .key(index)
        .absolute(0., 0.)
        .translate(offset, 0.)
        .width(width)
        .height(height)
        .clip(true)
        .show(cx, |cx| {
            column()
                .absolute((width - w) * 0.5, (height - h) * 0.5)
                .width(w)
                .height(h)
                .show(cx, |cx| {
                    image(&PHOTOS[index]).size(w, h).show(cx);
                });
        });
}
