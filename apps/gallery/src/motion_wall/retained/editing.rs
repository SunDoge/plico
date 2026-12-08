use super::*;

pub(super) fn review(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (draft, posted) = &mut state.review;
    let mut value = draft.clone();
    let phase = frame.phase(0.4, 6.);
    let auto_sent = phase.is_some_and(|p| p >= 0.83);
    let mut suggestion = false;
    if let Some(p) = phase {
        let typing = if p < 0.43 {
            typed("Hey @mi", (p - 0.07) / 0.19)
        } else {
            typed("Hey @Mira, the cut is ready.", 0.33 + (p - 0.43) / 0.28)
        };
        suggestion = (0.25..0.43).contains(&p);
        value = typing.into();
    }
    if phase.is_some() {
        let content = if auto_sent {
            "Note sent to Mira"
        } else if value.is_empty() {
            "Write a note…"
        } else {
            &value
        };
        column()
            .height(58.)
            .padding(10.)
            .radius(9.)
            .background(frame.look.soft)
            .show(cx, |cx| {
                text(content)
                    .font_size(15.)
                    .color(if auto_sent {
                        frame.look.accent
                    } else {
                        frame.look.ink
                    })
                    .show(cx);
            });
    } else {
        let sent = posted.clone();
        if !sent.is_empty() {
            text(sent)
                .color(frame.look.ink)
                .font_size(14.)
                .ellipsis(true)
                .show(cx);
        }
        let _ = text_input("Review note", &mut value)
            .placeholder("Mention someone with @")
            .width_full()
            .show(cx);
        suggestion = value.rsplit_once('@').is_some_and(|(_, name)| {
            name.len() < 4 && "mira".starts_with(&name.to_ascii_lowercase())
        });
    }
    let reveal = cx
        .animate_to(f32::from(suggestion), Animation::SNAPPY)
        .clamp(0., 1.);
    column().height(48.).show(cx, |cx| {
        if reveal > 0. {
            let response = button_base("Mention Mira")
                .absolute(0., 6. * (1. - reveal))
                .width_full()
                .height(42.)
                .background(frame.look.soft)
                .radius(8.)
                .padding_x(8.)
                .gap(8.)
                .align(Align::Center)
                .opacity(reveal)
                .disabled(!suggestion)
                .show_children(cx, |cx| {
                    initials(cx, "M", frame.look.accent, 24.);
                    column().show(cx, |cx| {
                        text("Mira Chen")
                            .font_size(13.)
                            .weight(650)
                            .color(frame.look.ink)
                            .show(cx);
                        text("Design team")
                            .font_size(11.)
                            .color(frame.look.muted)
                            .show(cx);
                    });
                })
                .response;
            if response.clicked()
                && let Some((prefix, _)) = value.rsplit_once('@')
            {
                value = format!("{prefix}@Mira ");
            }
        }
    });
    if button(if auto_sent { "Sent ✓" } else { "Send note" })
        .height(34.)
        .radius(17.)
        .disabled(value.trim().is_empty() || auto_sent)
        .show(cx)
        .clicked()
        && phase.is_none()
    {
        update_state(cx, posted, value.trim().to_owned());
        value.clear();
    }
    if phase.is_none() {
        update_state(cx, draft, value);
    }
}

pub(super) fn typed(sample: &str, progress: f32) -> &str {
    let visible = (progress.clamp(0., 1.) * sample.len() as f32) as usize;
    &sample[..visible]
}

pub(super) fn level(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let level = &mut state.level;
    let phase = frame.phase(0.6, 4.);
    let automatic = phase.map(|p| 28. + 58. * f64::from(swell(p)));
    let mut value = automatic.map_or(*level, f64::round);
    column().width(width).height(69.).show(cx, |cx| {
        let response = slider("Output level", &mut value, 0.0..=100.0)
            .unstyled()
            .channel_inset(6.)
            .step(1.)
            .absolute(0., 24.)
            .width(width)
            .height(32.)
            .show(cx);
        if response.changed() {
            update_state(cx, level, value);
        }
        let thumb = if let Some(value) = automatic {
            value as f32 / 100.
        } else {
            cx.animate_to(
                value as f32 / 100.,
                Animation::tween(Duration::from_millis(100), Easing::EaseOut),
            )
        }
        .clamp(0., 1.);
        let marker = 6. + (width - 12.).max(0.) * thumb;
        let bubble = phase.is_some_and(|p| (0.22..0.70).contains(&p)) || response.pressed();
        let lift = cx
            .animate_to(f32::from(bubble), Animation::SNAPPY)
            .clamp(0., 1.);
        column()
            .absolute(0., 38.)
            .width(width)
            .height(4.)
            .radius(2.)
            .background(frame.look.soft)
            .show(cx, |_| {});
        // The fill changes width. Keep its fractional edge in a drawing
        // and move the fixed-size thumb with a presentation transform.
        canvas((marker, frame.look.ink), |&(marker, ink), _, drawing| {
            drawing.fill_rounded_rect(
                Rect::new(0., 38., f64::from(marker), 42.).to_rounded_rect(2.),
                ink,
            );
            false
        })
        .absolute(0., 0.)
        .width(width)
        .height(52.)
        .show(cx);
        column()
            .absolute(0., 34.)
            .translate(marker - 6., 0.)
            .width(12.)
            .height(12.)
            .radius(6.)
            .background(frame.look.ink)
            .show(cx, |_| {});
        if lift > 0. || bubble {
            column()
                .absolute(0., 0.)
                .translate(
                    (marker - 17.).clamp(0., (width - 34.).max(0.)),
                    10. * (1. - lift),
                )
                .width(34.)
                .height(25.)
                .radius(12.5)
                .background(frame.look.ink)
                .opacity(lift)
                .align(Align::Center)
                .justify(Justify::Center)
                .show(cx, |cx| {
                    text_fmt(format_args!("{value:.0}"))
                        .font_size(12.)
                        .weight(650)
                        .color(frame.look.card)
                        .show(cx);
                });
        }
        row()
            .absolute(0., 52.)
            .width(width)
            .justify(Justify::SpaceBetween)
            .show(cx, |cx| {
                for label in ["0", "25", "50", "75", "100"] {
                    text(label)
                        .key(label)
                        .font_size(10.)
                        .color(frame.look.muted)
                        .show(cx);
                }
            });
    });
}

pub(super) fn access(cx: &mut Ui<'_>, frame: Frame, width: f32, state: &mut MotionState) {
    let input = &mut state.access;
    const CODE: &str = "641827";

    let mut value = input.clone();
    let phase = frame.phase(1.6, 6.);
    if let Some(p) = phase {
        value = typed(CODE, (p - 0.04) * 2.3).into();
    }
    if phase.is_none() {
        let _ = text_input("Six-digit access code", &mut value)
            .width(width)
            .placeholder("Demo code · 641827")
            .show(cx);
        value.retain(|character| character.is_ascii_digit());
        value.truncate(6);
        update_state(cx, input, value.clone());
    }
    let correct = value == CODE;
    let merge = cx
        .animate_to(f32::from(correct), Animation::SNAPPY)
        .clamp(0., 1.);
    let w = width.min(222.);
    column().width(w).height(36.).show(cx, |cx| {
        if phase.is_some() && merge < 0.99 {
            row()
                .width(w)
                .height(36.)
                .gap(4.)
                .opacity(1. - merge)
                .show(cx, |cx| {
                    let mut digits = value.chars();
                    for i in 0usize..6 {
                        let digit = digits.next();
                        let show = cx
                            .animate_to_keyed(i, f32::from(digit.is_some()), Animation::SNAPPY)
                            .clamp(0., 1.);
                        column()
                            .key(i)
                            .width(0.)
                            .grow(1.)
                            .height(36.)
                            .radius(7.)
                            .background(if i == value.len() {
                                frame.look.soft
                            } else {
                                frame.look.card
                            })
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .show(cx, |cx| {
                                let marker =
                                    digit.unwrap_or(if i == value.len() { '│' } else { '·' });
                                column().translate(0., -4. * (1. - show)).show(cx, |cx| {
                                    text_fmt(format_args!("{marker}"))
                                        .font_family(MONO.clone())
                                        .font_size(17.)
                                        .weight(650)
                                        .color(frame.look.ink)
                                        .show(cx);
                                });
                            });
                    }
                });
        }
        if merge > 0. || correct {
            let badge_width = w * (0.58 + 0.42 * merge);
            column()
                .absolute((w - badge_width) * 0.5, 0.)
                .width(badge_width)
                .height(36.)
                .radius(10.)
                .background(frame.look.accent)
                .opacity(merge)
                .align(Align::Center)
                .justify(Justify::Center)
                .show(cx, |cx| {
                    text("Access verified")
                        .font_size(13.)
                        .weight(650)
                        .color(frame.look.card)
                        .show(cx);
                });
        } else if phase.is_none() {
            text("Enter the six-digit demo code")
                .font_size(11.)
                .color(frame.look.muted)
                .show(cx);
        }
    });
}
