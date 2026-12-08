use super::*;

pub(super) fn password(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (secret, visibility) = &mut state.password;
    let mut visible = *visibility;
    let phase = frame.phase(3.1, 6.);
    let sample = phase.map(|p| typed("Studio!2026", (p - 0.1) / 0.51));
    let revealed = phase.is_some_and(|p| (0.69..0.86).contains(&p));
    let strength = |s: &str| {
        let long = s.chars().count() >= 8;
        usize::from(!s.is_empty())
            + usize::from(long)
            + usize::from(long && s.chars().any(|c| c.is_ascii_digit()))
            + usize::from(long && s.chars().any(|c| c.is_ascii_punctuation()))
    };
    if let Some(example) = sample {
        column()
            .height(37.)
            .padding_x(10.)
            .radius(8.)
            .justify(Justify::Center)
            .background(frame.look.soft)
            .show(cx, |cx| {
                let dots = "•".repeat(example.len());
                text(if example.is_empty() {
                    "Create a password"
                } else if revealed {
                    example
                } else {
                    &dots
                })
                .font_size(15.)
                .color(frame.look.ink)
                .show(cx);
            });
    } else {
        let _ = password_input("Password", secret)
            .password_visible(visible)
            .width_full()
            .placeholder("Create a password")
            .show(cx);
        if checkbox("Show password", &mut visible).show(cx).changed() {
            update_state(cx, visibility, visible);
        }
    }
    let current = sample.map_or_else(|| secret.with_value(strength), strength);
    row().width_full().gap(4.).show(cx, |cx| {
        for i in 0usize..4 {
            column()
                .key(i)
                .width(0.)
                .grow(1.)
                .height(4.)
                .radius(2.)
                .background(if i < current {
                    frame.look.accent
                } else {
                    frame.look.soft
                })
                .show(cx, |_| {});
        }
    });
    text(
        [
            "8+ characters, a number, a symbol",
            "Weak",
            "Fair",
            "Good",
            "Strong",
        ][current],
    )
    .font_size(13.)
    .color(if current == 4 {
        frame.look.accent
    } else {
        frame.look.muted
    })
    .show(cx);
}

pub(super) fn search(cx: &mut Ui<'_>, frame: Frame, _: f32, state: &mut MotionState) {
    let (query, selection) = &mut state.search;
    let mut value = query.clone();
    let phase = frame.phase(2.3, 6.);
    if let Some(p) = phase {
        value = typed("pro", (p - 0.12) * 4.).into();
        column()
            .height(35.)
            .padding_x(10.)
            .radius(8.)
            .background(frame.look.soft)
            .justify(Justify::Center)
            .show(cx, |cx| {
                text_fmt(format_args!(
                    "⌕  {}",
                    if value.is_empty() { "Search" } else { &value }
                ))
                .font_size(14.)
                .color(frame.look.ink)
                .show(cx);
            });
    } else {
        let _ = text_input("Search projects", &mut value)
            .width_full()
            .placeholder("Search…")
            .show(cx);
        if value != query.clone() {
            update_state(cx, selection, None);
        }
        update_state(cx, query, value.clone());
    }
    let lower = value.to_lowercase();
    let entries = ["New project", "Profile settings", "Projects"];
    let wanted = if let Some(p) = phase {
        Some((((p - 0.35).max(0.) * 6.) as usize).min(2))
    } else {
        *selection
    };
    let row_height = 31.;
    column().height(3. * row_height).show(cx, |cx| {
        let chosen = cx.animate_to(wanted.unwrap_or(0) as f32, Animation::SNAPPY);
        let mut count = 0usize;
        for (i, label) in entries.into_iter().enumerate() {
            if !lower.is_empty() && label.to_lowercase().contains(&lower) {
                let row = count;
                count += 1;
                let strength = (1. - (chosen - row as f32).abs()).clamp(0., 1.);
                if button_base(label)
                    .key(i)
                    .height(row_height)
                    .absolute(0., row as f32 * row_height)
                    .width_full()
                    .padding_x(9.)
                    .radius(6.)
                    .align(Align::Center)
                    .background(cx.theme().with_alpha(
                        frame.look.soft,
                        if wanted.is_some() { strength } else { 0. },
                    ))
                    .show_children(cx, |cx| {
                        text(label).font_size(13.).color(frame.look.ink).show(cx);
                    })
                    .response
                    .clicked()
                {
                    update_state(cx, selection, Some(row));
                }
            }
        }
        if count == 0 && !lower.is_empty() {
            text("No results")
                .font_size(13.)
                .color(frame.look.muted)
                .show(cx);
        }
    });
}
