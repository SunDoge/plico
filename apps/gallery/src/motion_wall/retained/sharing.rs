use super::*;

pub(super) fn initials(cx: &mut Ui<'_>, label: &str, fill: Color, size: f32) {
    column()
        .width(size)
        .height(size)
        .radius(size * 0.5)
        .background(fill)
        .align(Align::Center)
        .justify(Justify::Center)
        .show(cx, |cx| {
            text(label)
                .font_size(12.)
                .weight(700)
                .color(Color::Literal(0xffffff))
                .show(cx);
        });
}

pub(super) fn share(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (guests, entry) = &mut state.share;
    let mut names = guests.clone();

    let phase = frame.phase(1.5, 6.);
    let count = phase.map_or(names.len(), |p| {
        if p > 0.69 {
            4
        } else if p > 0.37 {
            3
        } else {
            2
        }
    });
    let colors = [0xa44062, 0x335ac5, 0x8557ab, 0xa85530];
    row()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .show(cx, |cx| {
            row().height(42.).align(Align::Center).show(cx, |cx| {
                for (i, color) in colors.into_iter().enumerate() {
                    let initial = if phase.is_some() {
                        ['M', 'R', 'I', 'J'][i]
                    } else {
                        names
                            .get(i)
                            .and_then(|name| name.chars().next())
                            .unwrap_or(' ')
                    };
                    let shown = cx
                        .animate_to_keyed(i, f32::from(i < count), Animation::SNAPPY)
                        .clamp(0., 1.);
                    if shown > 0.001 {
                        column()
                            .key(i)
                            .width(29. * shown)
                            .height(34.)
                            .opacity(shown)
                            .translate(0., 8. * (1. - shown))
                            .show(cx, |cx| {
                                let mut label = [0; 4];
                                initials(
                                    cx,
                                    initial.encode_utf8(&mut label),
                                    Color::Literal(color),
                                    34.,
                                );
                            });
                    }
                }
            });
            text_fmt(format_args!("{count} people"))
                .font_size(13.)
                .color(frame.look.muted)
                .show(cx);
        });
    let mut value = entry.clone();
    if let Some(p) = phase {
        value = if p < 0.37 {
            typed("Inez", (p - 0.08) / 0.27)
        } else if p < 0.69 {
            typed("Jules", (p - 0.40) / 0.27)
        } else {
            ""
        }
        .into();
    }
    if phase.is_some() {
        column()
            .height(35.)
            .padding_x(10.)
            .radius(8.)
            .background(frame.look.soft)
            .justify(Justify::Center)
            .show(cx, |cx| {
                text(if value.is_empty() {
                    "Invite someone"
                } else {
                    &value
                })
                .font_size(14.)
                .color(frame.look.ink)
                .show(cx);
            });
    } else {
        let _ = text_input("Invite someone", &mut value)
            .placeholder("Name")
            .width_full()
            .show(cx);
    }
    if button(if count == 4 {
        "Team complete"
    } else {
        "Invite"
    })
    .height(34.)
    .radius(17.)
    .disabled(count == 4 || value.trim().is_empty())
    .show(cx)
    .clicked()
        && phase.is_none()
    {
        names.push(value.trim().to_owned());
        update_state(cx, guests, names);
        value.clear();
    }
    if phase.is_none() {
        update_state(cx, entry, value);
    }
}

pub(super) fn post(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (draft, posted) = &mut state.post;
    const LIMIT: usize = 56;

    let now = cx.now();
    let phase = frame.phase(0.8, 6.);
    let mut value = draft.clone();
    let elapsed = phase
        .map(|p| (p - 0.76) * 6.)
        .or_else(|| posted.map(|start| now.saturating_sub(start).as_secs_f32()))
        .unwrap_or(-1.);
    let burst = (elapsed / 0.48).clamp(0., 1.);
    let flying = (0. ..0.48).contains(&elapsed);
    if flying && phase.is_none() && !cx.display_preferences().reduce_motion {
        cx.request_animation_frame();
    }
    if let Some(p) = phase {
        value = typed(
            "The new preview is ready. Can you check the timing?",
            (p - 0.10) / 0.56,
        )
        .into();
        let message = if elapsed >= 0.48 {
            "Update posted"
        } else {
            &value
        };
        text(message).font_size(15.).color(frame.look.ink).show(cx);
    } else {
        let _ = text_input("Update text", &mut value)
            .width_full()
            .placeholder("Write an update…")
            .show(cx);
        if (*posted).is_some() {
            text("Update posted")
                .font_size(13.)
                .color(frame.look.accent)
                .show(cx);
        }
    }
    let used = value.chars().count();
    let valid = used <= LIMIT && !value.trim().is_empty();
    row().align(Align::Center).gap(7.).show(cx, |cx| {
        let color = if used + 10 >= LIMIT {
            frame.look.coral
        } else {
            frame.look.accent
        };
        progress_ring_sized(
            cx,
            used.min(LIMIT) as f32 / LIMIT as f32,
            23.,
            2.,
            color,
            frame.look.soft,
        );
        text_fmt(format_args!("{}", LIMIT as i32 - used as i32))
            .font_size(12.)
            .color(frame.look.muted)
            .grow(1.)
            .show(cx);
        if button(if elapsed >= 0. && (value.is_empty() || phase.is_some()) {
            "Posted"
        } else {
            "Post"
        })
        .height(32.)
        .radius(16.)
        .disabled(!valid || flying)
        .show(cx)
        .clicked()
            && phase.is_none()
        {
            update_state(cx, posted, Some(now));
            value.clear();
        }
    });
    column().height(48.).show(cx, |cx| {
        if flying && !cx.display_preferences().reduce_motion {
            for (i, symbol) in ["✦", "•", "a", "✧", "·", "✓", "•"].into_iter().enumerate()
            {
                let spread = smooth(burst);
                let dx = (i as f32 - 3.) * 15. * spread;
                let dy = 90. * burst
                    - (42. + (i % 3) as f32 * 16.) * (burst * std::f32::consts::PI).sin();
                column()
                    .key(i)
                    .absolute(125., 8.)
                    .translate(dx, dy)
                    .show(cx, |cx| {
                        text(symbol)
                            .color(if i % 2 == 0 {
                                frame.look.accent
                            } else {
                                frame.look.coral
                            })
                            .font_size(12.)
                            .opacity(1. - burst)
                            .show(cx);
                    });
            }
        }
    });
    if phase.is_none() {
        update_state(cx, draft, value);
    }
}
