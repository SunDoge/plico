use super::*;

use plico::SvgAsset;

#[rustfmt::skip]
pub(super) fn controls(
    ui: &mut Ui<'_>,
    title: &str,
    demo: &mut Showcase,
    panels: &mut Panels,
    preview: Option<u64>,
    width: f32,
    compact: bool,
) {
    match title {
        "Action Button" => deployment(ui, demo),
        "Tabs" => {
            let tab = demo.tab.min(3);
            column().gap(32.).align(Align::Center).show(ui, |ui| {
                column().gap(8.).align(Align::Center).show(ui, |ui| {
                    distance(ui, &mut panels.distance, tab);
                    text_fmt(format_args!(
                        "Distance this {}",
                        ["day", "week", "month", "year"][tab]
                    )).wrap(false).font_size(14.).color(Color::Muted).show(ui);
                });
                liquid::tabs(ui, &mut demo.tab, &["Day", "Week", "Month", "Year"],
                    ((width - 52.) / 4.).clamp(32., 68.));
            });
        }
        "Badge" => show_badge_demo(ui, demo, width),
        "Slide to Confirm" => alarm(ui, demo, width, compact),
        "Slider" => brightness(ui, demo, width),
        "Switch" => liquid::glass_switch_with_description(ui, "Notifications", "Banners and sounds",
            &mut demo.notifications),
        "Checkbox" => checks(ui, demo),
        "Switch & Checkbox" => {
            liquid::glass_switch_with_description(ui, "Notifications", "Banners and sounds", &mut demo.notifications);
            checks(ui, demo);
        }
        "Select" => delivery(ui, demo, preview, width),
        "Button Group" => message_group(ui, demo, &mut panels.more, preview, width),
        "Dropdown Menu" => command_menus(ui, demo, panels, preview),
        "Popover" => reminder(ui, demo, &mut panels.reminder, preview),
        _ => unreachable!("unregistered glass specimen"),
    }
}

#[rustfmt::skip]
fn deployment(ui: &mut Ui<'_>, demo: &mut Showcase) {
    let now = ui.now();
    if demo.deployment_due.is_some_and(|deadline| now >= deadline) {
        demo.deployment_due = None;
        demo.deployed = true;
    }
    let (label, phase) = if let Some(deadline) = demo.deployment_due {
        ui.request_rebuild_at(deadline);
        ("Deploying", liquid::ActionState::Pending)
    } else if demo.deployed {
        ("Deployed", liquid::ActionState::Success)
    } else {
        ("Deploy to production", liquid::ActionState::Idle)
    };
    if liquid::action_button_with_label(ui, label, phase) {
        demo.deployment_due = Some(now + Duration::from_millis(1400));
        ui.request_rebuild();
    }
    if button("Start over").icon(&crate::icons::ROTATE_CCW).ghost().show(ui).clicked() {
        demo.deployment_due = None;
        demo.deployed = false;
        ui.request_rebuild();
    }
}

#[rustfmt::skip]
fn show_badge_demo(ui: &mut Ui<'_>, demo: &Showcase, width: f32) {
    const MONTHS: [&str; 12] = [
        "Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim",
        "Kasım", "Aralık",
    ];
    let width = (width - 56.).clamp(120., 320.);
    column().width(width).gap(8.).padding(24.).radius(28.).border(1., Color::Border).show(ui, |ui| {
        let month = demo.clock_readout.map_or(10, |(_, _, month)| month as usize);
        text(MONTHS[month]).font_size(24.).weight(600).show(ui);
        text("Sliders, switches and checkboxes, now in liquid glass.").font_size(14.).color(Color::Muted).show(ui);
        row().absolute_right(-10., -10.).show(ui, |ui| {
            liquid::badge_with_material(
                "New",
                64.,
                LiquidGlass {
                    tint: Color::Literal(0xea580c),
                    tint_opacity: 0.68,
                    fallback: Color::Literal(0xea580c),
                    ..LiquidGlass::regular()
                },
            ).show(ui);
        });
    });
}

#[rustfmt::skip]
fn alarm(ui: &mut Ui<'_>, demo: &mut Showcase, width: f32, compact: bool) {
    let now = ui.now();
    if let Some(deadline) = demo.alarm_reset {
        if now >= deadline {
            demo.confirmed = false;
            demo.alarm_reset = None;
        } else {
            ui.request_rebuild_at(deadline);
        }
    }
    let wide = width >= 560.;
    let layout = if wide { row() } else { column() };
    layout.align(Align::Center).gap(if compact { 8. } else { 24. }).show(ui, |ui| {
        column().align(if wide { Align::Start } else { Align::Center }).gap(4.).show(ui, |ui| {
            row().gap(8.).align(Align::Center).show(ui, |ui| {
                svg(&crate::icons::ALARM_CLOCK).size(20., 20.).color(Color::Muted).show(ui);
                text("Time to wake up").font_size(if compact { 15. } else { 18. }).color(Color::Muted).show(ui);
            });
            let (hour, minute, _) = demo.clock_readout.unwrap_or((7, 0, 10));
            text_fmt(format_args!("{hour:02}:{minute:02}")).font_size(if compact { 32. } else { 60. })
                .weight(600).show(ui);
        });
        let track = (width - 48.).clamp(132., 288.);
        let height = if compact { 48. } else { 96. };
        column().gap(if compact { 8. } else { 12. }).show(ui, |ui| {
            button("Snooze").width(track).height(height).radius(height * 0.5).background(Color::Literal(0xf97316))
                .text_color(Color::Literal(0xffffff)).pressed_background(Color::Literal(0xea580c)).show(ui);
            let state = if demo.confirmed { liquid::ActionState::Success } else { liquid::ActionState::Idle };
            if liquid::slide_to_confirm_xl(ui, "Slide to stop", state, track) {
                demo.confirmed = true;
                demo.alarm_reset = Some(now + Duration::from_millis(2600));
                ui.request_rebuild();
            }
        });
    });
}

#[rustfmt::skip]
fn brightness(ui: &mut Ui<'_>, demo: &mut Showcase, width: f32) {
    let width = (width - 48.).clamp(132., 384.);
    column().width(width).gap(8.).show(ui, |ui| {
        row().width_full().padding_x(4.).justify(Justify::SpaceBetween).show(ui, |ui| {
            text("Brightness").font_size(13.).weight(500).show(ui);
            text_fmt(format_args!("{:.0}", demo.brightness)).font_size(13.).color(Color::Muted).show(ui);
        });
        row().gap(16.).align(Align::Center).show(ui, |ui| {
            svg(&crate::icons::MOON).size(16., 16.).color(Color::Muted).show(ui);
            liquid::glass_slider(ui, "Brightness", &mut demo.brightness, 0.0..=100., 1., width - 64.);
            svg(&crate::icons::SUN).size(16., 16.).color(Color::Muted).show(ui);
        });
    });
}

#[rustfmt::skip]
fn checks(ui: &mut Ui<'_>, demo: &mut Showcase) {
    column().gap(16.).show(ui, |ui| {
        liquid::glass_checkbox(ui, "Remember this device", &mut demo.remember);
        liquid::glass_checkbox_circle(ui, "Circle", &mut demo.remember_circle);
    });
}

#[rustfmt::skip]
fn delivery(ui: &mut Ui<'_>, demo: &mut Showcase, preview: Option<u64>, width: f32) {
    let width = (width - 32.).clamp(80., 256.);
    let options = [
        SelectOption::new("standard", 0, "Standard"),
        SelectOption::new("express", 1, "Express"),
        SelectOption::new("same-day", 2, "Same day"),
        SelectOption::new("pickup", 3, "Pickup (closed today)").disabled(true),
    ];
    column().width(width).gap(8.).show(ui, |ui| {
        text("Delivery").font_size(14.).weight(500).show(ui);
        select("Delivery", &mut demo.delivery, &options).width(width).placeholder("Choose a speed").glass()
            .preview(preview).show(ui);
    });
}

#[rustfmt::skip]
fn message_group(
    ui: &mut Ui<'_>,
    demo: &mut Showcase,
    popup: &mut Popup,
    preview: Option<u64>,
    width: f32,
) {
    let white = LiquidGlass {
        tint: Color::Literal(0xffffff),
        tint_opacity: 1.,
        fallback: Color::Literal(0xffffff),
        ..LiquidGlass::clear()
    };
    let black = LiquidGlass {
        tint: Color::Literal(0x171717),
        tint_opacity: 1.,
        fallback: Color::Literal(0x171717),
        ..LiquidGlass::clear()
    };
    let labels = width > 440.;
    row().gap(8.).align(Align::Center).show(ui, |ui| {
        liquid::button_group(false).gap(0.).material(black).show(ui, |ui| {
            message_button(ui, "Back", &crate::icons::ARROW_LEFT, false, Color::Literal(0xffffff));
        });
        liquid::button_group(false).gap(0.).material(white).show(ui, |ui| {
            if message_button(ui, "Archive", &crate::icons::ARCHIVE, labels, Color::Literal(0x171717)) {
                demo.action = "Archive".into();
            }
            if message_button(ui, "Report", &crate::icons::FLAG, labels, Color::Literal(0x171717)) {
                demo.action = "Report".into();
            }
        });
        liquid::button_group(false).material(LiquidGlass::clear()).show(ui, |ui| {
            if message_button(ui, "Snooze", &crate::icons::CLOCK, labels, Color::Foreground) {
                demo.action = "Snooze".into();
            }
        });
        let preview = popup.preview(preview);
        let items = [
            MenuItem::new("Mark as read", "Mark as read").icon(&crate::icons::MAIL_OPEN),
            MenuItem::new("Add label", "Add label").icon(&crate::icons::TAG),
            MenuItem::new("Mute thread", "Mute thread").icon(&crate::icons::BELL_OFF),
            MenuItem::separator(),
            MenuItem::new("Delete", "Delete").icon(&crate::icons::TRASH).destructive(true),
        ];
        row().width(36.).height(36.).show(ui, |ui| {
            if let Some(action) = menu("More", &mut popup.open).glass().icon_trigger(&crate::icons::ELLIPSIS)
                .over_anchor(true).preview(preview).material(white).show(ui, &items)
            {
                demo.action = action.into();
            }
        });
    });
}

#[rustfmt::skip]
fn message_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: &SvgAsset,
    visible: bool,
    color: Color,
) -> bool {
    button_base(label).height(32.).min_width(32.).radius(16.).gap(8.).align(Align::Center).justify(Justify::Center)
        .padding_x(if visible { 14. } else { 0. }).show_children(ui, |ui| {
            svg(icon).size(16., 16.).color(color).show(ui);
            if visible {
                text(label).font_size(14.).weight(600).color(color).semantic_hidden().show(ui);
            }
        }).clicked()
}

#[rustfmt::skip]
fn command_menus(ui: &mut Ui<'_>, demo: &mut Showcase, panels: &mut Panels, preview: Option<u64>) {
    row().gap(12.).show(ui, |ui| {
        let items = [
            MenuItem::new("Rename", "Rename").icon(&crate::icons::PENCIL),
            MenuItem::new("Duplicate", "Duplicate").icon(&crate::icons::COPY),
            MenuItem::new("Share", "Share").icon(&crate::icons::SHARE_2),
            MenuItem::separator(),
            MenuItem::new("Delete", "Delete").icon(&crate::icons::TRASH).destructive(true),
        ];
        for (label, popup, centered) in [
            ("Options", &mut panels.options, true),
            ("Actions", &mut panels.actions, false),
        ] {
            let preview = popup.preview(if centered { preview } else { None });
            row().key(label).width(84.).height(36.).show(ui, |ui| {
                if let Some(action) = menu(label, &mut popup.open).glass().over_anchor(centered).preview(preview)
                    .show(ui, &items)
                {
                    demo.action = action.into();
                }
            });
        }
    });
}

#[rustfmt::skip]
fn reminder(ui: &mut Ui<'_>, demo: &mut Showcase, popup: &mut Popup, preview: Option<u64>) {
    let times = [
        ("In an hour", &crate::icons::ALARM_CLOCK),
        ("Tonight at 8", &crate::icons::MOON),
        ("Tomorrow morning", &crate::icons::SUNRISE),
    ];
    let label = demo.reminder_choice.and_then(|index| times.get(index)).map_or("Remind me", |(label, _)| *label);
    let preview = popup.preview(preview);
    let choice = anchored_popover(label, &mut popup.open).width(288.).glass_centered().preview(preview)
        .trigger(button(label).icon(&crate::icons::ALARM_CLOCK)).show(ui, |ui| {
            text("Remind me").font_size(16.).weight(600).show(ui);
            text("We will send one notification, then leave you alone.").font_size(14.).color(Color::Muted).show(ui);
            let mut choice = None;
            column().gap(6.).padding_top(4.).show(ui, |ui| {
                for (index, (label, icon)) in times.into_iter().enumerate() {
                    if button(label).key(index).icon(icon).width_full().height(40.).radius(20.).show(ui).clicked() {
                        choice = Some(index);
                    }
                }
            });
            choice
        }).flatten();
    if let Some(choice) = choice {
        demo.reminder_choice = Some(choice);
        popup.open = false;
        ui.request_rebuild();
    }
}

const DISTANCE_SLOTS: [[u8; 7]; 4] = [*b"    8.4", *b"   52.1", *b"  214  ", *b"2,480  "];

#[rustfmt::skip]
fn distance(ui: &mut Ui<'_>, transition: &mut ContentTransition<usize>, tab: usize) {
    let timing = Animation::tween(Duration::from_millis(900), Easing::CriticallyDamped);
    let frame = transition.advance(ui.now(), ui.display_preferences().reduce_motion, tab, timing.duration);
    if frame.progress < 1. {
        ui.request_animation_frame();
    }
    let progress = timing.ease.sample(frame.progress) as f32;
    let fade = 1. - (1. - (frame.progress as f32 * 2.).min(1.)).powi(2);
    let old = DISTANCE_SLOTS[frame.from];
    let new = DISTANCE_SLOTS[frame.to];
    const DIGIT: f32 = 37.;
    const MARK: f32 = 15.;
    const MAX_WHOLE: f32 = 4. * DIGIT + MARK;
    let whole = new[..5].iter().filter(|c| c.is_ascii_digit()).count() as f32 * DIGIT
        + if new[1] == b',' { MARK } else { 0. };
    let fraction = if new[5] == b'.' { MARK + DIGIT } else { 0. };
    row().gap(6.).align(Align::Baseline).animate_layout(timing).show(ui, |ui| {
        row().size(whole + fraction, 72.).clip(true).animate_layout(timing).show(ui, |ui| {
            row().absolute(whole - MAX_WHOLE, 0.).size(MAX_WHOLE + MARK + DIGIT, 72.)
                .animate_layout(timing).show(ui, |ui| {
                    for (place, (a, b)) in old.into_iter().zip(new).enumerate() {
                        let width = if place == 1 || place == 5 { MARK } else { DIGIT };
                        let opacity = match (a, b) {
                            (b' ', b' ') => 0.,
                            (b' ', _) => fade,
                            (_, b' ') => 1. - fade,
                            _ => 1.,
                        };
                        column().key(place).size(width, 72.).clip(true).show(ui, |ui| {
                            if opacity > 0. {
                                distance_slot(ui, a, b, frame.to > frame.from, progress, opacity);
                            }
                        });
                    }
                });
        });
        ui.animate_positions(timing, |ui| {
            text("km").wrap(false).font_size(24.).weight(500).color(Color::Muted).show(ui);
        });
    });
}

#[rustfmt::skip]
fn distance_slot(ui: &mut Ui<'_>, a: u8, b: u8, forward: bool, progress: f32, opacity: f32) {
    if !a.is_ascii_digit() && !b.is_ascii_digit() {
        let glyph = [if b == b' ' { a } else { b }];
        text(std::str::from_utf8(&glyph).unwrap()).wrap(false).font_size(60.).weight(600).opacity(opacity).show(ui);
    } else {
        let first = if a.is_ascii_digit() { i32::from(a - b'0') } else { 0 };
        let last = if b.is_ascii_digit() { i32::from(b - b'0') } else { 0 };
        let delta = if forward { (last - first).rem_euclid(10) } else { -(first - last).rem_euclid(10) };
        let position = first as f32 + delta as f32 * progress;
        let index = position.floor() as i32;
        for step in 0..2 {
            let glyph = [b'0' + (index + step).rem_euclid(10) as u8];
            let y = (index as f32 + step as f32 - position) * 72.;
            column().key(step).absolute(0., 0.).width_full().translate(0., y).show(ui, |ui| {
                text(std::str::from_utf8(&glyph).unwrap()).wrap(false).font_size(60.).weight(600).opacity(opacity)
                    .show(ui);
            });
        }
    }
}
