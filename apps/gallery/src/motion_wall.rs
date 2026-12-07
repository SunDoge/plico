//! Interactive specimens driven by a common clock and independent phases.
mod retained;
use crate::{LOGO, icons};
use plico::{
    Easing, ImageAsset,
    drawing::{Drawing, Rect},
    prelude::*,
};
use std::time::Duration;

const PERIOD: f32 = 12.;
const GAP: f32 = 10.;
static PHOTOS: [ImageAsset; 3] = [
    ImageAsset::new(include_bytes!("../../framebank/assets/coast.jpg")),
    ImageAsset::new(include_bytes!("../../framebank/assets/alpine.jpg")),
    ImageAsset::new(include_bytes!("../../framebank/assets/desert.jpg")),
];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct MotionWall {
    pub presentation: bool,
    autoplay: bool,
}

impl Default for MotionWall {
    fn default() -> Self {
        Self {
            presentation: false,
            autoplay: true,
        }
    }
}

#[derive(Clone, Copy)]
struct Look {
    canvas: Color,
    card: Color,
    ink: Color,
    muted: Color,
    soft: Color,
    accent: Color,
    coral: Color,
}

impl Look {
    fn new(dark: bool) -> Self {
        let rgb = Color::Literal;
        if dark {
            Self {
                canvas: rgb(0x131b21),
                card: rgb(0x1d2830),
                ink: rgb(0xecf5f4),
                muted: rgb(0xa3b6ba),
                soft: rgb(0x2b3b43),
                accent: rgb(0x9caeff),
                coral: rgb(0xff91a6),
            }
        } else {
            Self {
                canvas: rgb(0xedede9),
                card: rgb(0xffffff),
                ink: rgb(0x191b22),
                muted: rgb(0x535767),
                soft: rgb(0xf0f0f3),
                accent: rgb(0x3152da),
                coral: rgb(0xcb3956),
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Frame {
    time: Option<f32>,
    look: Look,
}

impl Frame {
    fn phase(self, offset: f32, period: f32) -> Option<f32> {
        self.time
            .map(|time| (time + offset).rem_euclid(period) / period)
    }

    fn show(self, offset: f32, period: f32) -> bool {
        self.phase(offset, period)
            .is_some_and(|p| p > 0.35 && p < 0.80)
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn swell(phase: f32) -> f32 {
    smooth(phase * 4.) * smooth((1. - phase) * 4.)
}

#[component]
pub fn page(cx: &mut UiContext, state: &mut MotionWall, dark: bool, sidebar_collapsed: bool) {
    let look = Look::new(dark);
    let playing = state.autoplay && !cx.display_preferences().reduce_motion;
    let time = playing.then(|| {
        cx.loop_progress(
            "motion wall",
            Duration::from_secs_f32(PERIOD),
            Easing::Linear,
        ) * PERIOD
    });
    let width = if state.presentation {
        cx.viewport_width()
    } else {
        cx.viewport_width() - if sidebar_collapsed { 64. } else { 224. } - 24.
    };
    let padding = if width >= 850. { 20. } else { 12. };
    let columns = if width >= 1190. {
        5
    } else if width >= 884. {
        3
    } else if width >= 515. {
        2
    } else {
        1
    };
    let tile_width =
        ((width - 2. * padding - (columns - 1) as f32 * GAP - 1.) / columns as f32).max(1.);
    let frame = Frame { time, look };
    column(cx)
        .width_percent(100.)
        .height(0.)
        .grow(1.)
        .min_height(0.)
        .scroll_y(true)
        .background(look.canvas)
        .padding(padding as u16)
        .gap(GAP as u16)
        .children(|cx| {
            row(cx)
                .width_percent(100.)
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .wrap(true)
                .gap(8)
                .children(|cx| {
                    row(cx).align(Align::Center).gap(8).children(|cx| {
                        svg(cx, &LOGO).size(20., 20.);
                        text(cx, "Motion Wall")
                            .font_size(22)
                            .weight(700)
                            .color(look.ink);
                    });
                    if !state.presentation {
                        checkbox(cx, "Play animations", &mut state.autoplay);
                    } else {
                        text(cx, "Plico Gallery")
                            .font_size(13)
                            .weight(600)
                            .color(look.muted);
                    }
                });
            for (band, tiles) in BANDS.iter().enumerate() {
                cx.keyed(band, |cx| {
                    for (row_index, row_tiles) in tiles.chunks(columns).enumerate() {
                        cx.keyed(row_index, |cx| {
                            row(cx)
                                .width_percent(100.)
                                .gap(GAP as u16)
                                .shrink(0.)
                                .children(|cx| {
                                    for tile in row_tiles {
                                        cx.keyed(tile.title, |cx| {
                                            specimen(
                                                cx,
                                                frame,
                                                tile_width,
                                                BAND_HEIGHTS[band],
                                                tile,
                                            );
                                        });
                                    }
                                });
                        });
                    }
                });
            }
        });
}

struct Tile {
    title: &'static str,
    show: fn(&mut UiContext, Frame, f32),
}

const BAND_HEIGHTS: [f32; 4] = [281., 111., 278., 111.];
const BANDS: [[Tile; 5]; 4] = [
    [
        Tile {
            title: "Storage",
            show: storage,
        },
        Tile {
            title: "Studio plan",
            show: plan,
        },
        Tile {
            title: "Activity",
            show: activity,
        },
        Tile {
            title: "Review",
            show: review,
        },
        Tile {
            title: "Share project",
            show: share,
        },
    ],
    [
        Tile {
            title: "Command",
            show: command,
        },
        Tile {
            title: "Export",
            show: export,
        },
        Tile {
            title: "Reactions",
            show: reaction,
        },
        Tile {
            title: "Seats",
            show: seats,
        },
        Tile {
            title: "Access code",
            show: access,
        },
    ],
    [
        Tile {
            title: "Post",
            show: post,
        },
        Tile {
            title: "Checklist",
            show: checklist,
        },
        Tile {
            title: "Search",
            show: search,
        },
        Tile {
            title: "Password strength",
            show: password,
        },
        Tile {
            title: "Field notes",
            show: scenes,
        },
    ],
    [
        Tile {
            title: "View",
            show: view,
        },
        Tile {
            title: "Preview",
            show: preview,
        },
        Tile {
            title: "Release",
            show: release,
        },
        Tile {
            title: "Output level",
            show: level,
        },
        Tile {
            title: "Status",
            show: status_island,
        },
    ],
];

#[component]
fn specimen(cx: &mut UiContext, frame: Frame, width: f32, height: f32, tile: &Tile) {
    let compact = height < 120.;
    column(cx)
        .width(width)
        .height(height)
        .shrink(0.)
        .padding(16)
        .gap(12)
        .justify(Justify::Center)
        .align(if compact {
            Align::Center
        } else {
            Align::Stretch
        })
        .radius(15.)
        .background(frame.look.card)
        .clip(true)
        .children(|cx| {
            if !compact {
                text(cx, tile.title)
                    .font_size(13)
                    .weight(650)
                    .color(frame.look.muted);
            }
            (tile.show)(cx, frame, (width - 32.).max(1.));
        });
}

#[component]
fn storage(cx: &mut UiContext, frame: Frame, width: f32) {
    let expanded = cx.state(|| false);
    let started = cx.state(|| None::<Duration>);
    let now = cx.now();
    let phase = frame.phase(0.9, 6.);
    let current = started
        .get()
        .map(|start| now.saturating_sub(start).as_secs_f32() / 1.4);
    let wants_detail = phase.map_or(expanded.get(), |p| (0.18..0.88).contains(&p));
    let detail = cx
        .animate_to("cache detail", f32::from(wants_detail), Animation::SNAPPY)
        .clamp(0., 1.);
    let progress = phase.map(|p| (p - 0.31) / 0.31).or(current).unwrap_or(-1.);
    let recovered = smooth((progress - 0.8) * 5.) * 3.8;
    let amount = 74.2 - recovered;
    if phase.is_none() && current.is_some_and(|p| p < 1.) {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = started.get() {
                cx.request_rebuild_at(start + Duration::from_millis(1400));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    row(cx).align(Align::Baseline).gap(6).children(|cx| {
        text!(cx, "{amount:.1}")
            .font_family(FontFamily::Monospace)
            .font_size(36)
            .weight(650)
            .color(frame.look.ink);
        text(cx, "GB of 128").font_size(13).color(frame.look.muted);
    });
    let portions = [
        ("Images", 31.4, frame.look.accent),
        ("Builds", 22.6 - recovered, frame.look.coral),
        ("Other", 20.2, Color::Literal(0x8dabb9)),
    ];
    row(cx)
        .width_percent(100.)
        .height(8.)
        .gap(3)
        .radius(4.)
        .background(frame.look.soft)
        .children(|cx| {
            for (label, value, color) in portions {
                cx.keyed(label, |cx| {
                    column(cx)
                        .height(8.)
                        .width((width - 9.).max(0.) * value / 128.)
                        .radius(4.)
                        .background(color)
                        .end();
                });
            }
        });
    column(cx).gap(2).children(|cx| {
        for (label, value, color) in portions {
            cx.keyed(label, |cx| {
                if button_base(cx, label)
                    .width_percent(100.)
                    .height(21.)
                    .padding(0)
                    .align(Align::Center)
                    .gap(7)
                    .disabled(label != "Builds")
                    .children(|cx| {
                        column(cx)
                            .width(7.)
                            .height(7.)
                            .radius(3.5)
                            .background(color)
                            .end();
                        text(cx, label).font_size(13).grow(1.).color(frame.look.ink);
                        text!(cx, "{value:.1} GB")
                            .font_size(12)
                            .color(frame.look.muted);
                    })
                    .response
                    .clicked()
                {
                    expanded.set(!wants_detail);
                }
                if label == "Builds" && detail > 0. {
                    row(cx)
                        .height(34. * detail)
                        .clip(true)
                        .opacity(detail)
                        .align(Align::Center)
                        .justify(Justify::SpaceBetween)
                        .padding_x(6)
                        .radius(7.)
                        .background(frame.look.soft)
                        .children(|cx| {
                            text(cx, "Build cache")
                                .font_size(12)
                                .color(frame.look.muted);
                            if (0. ..1.).contains(&progress) {
                                plico::widgets::progress_ring_sized(
                                    cx,
                                    progress,
                                    18.,
                                    2.,
                                    frame.look.accent,
                                    frame.look.card,
                                );
                            } else if button(cx)
                                .text(if progress >= 1. {
                                    "3.8 GB freed"
                                } else {
                                    "Free 3.8 GB"
                                })
                                .ghost()
                                .height(25.)
                                .disabled(progress >= 1.)
                                .clicked()
                            {
                                started.set(Some(now));
                            }
                        });
                }
            });
        }
    });
}

#[component]
fn plan(cx: &mut UiContext, frame: Frame, _: f32) {
    let choice = cx.state(|| 0usize);
    let started = cx.state(|| None::<Duration>);
    let now = cx.now();
    let phase = frame
        .phase(1.0, 6.)
        .map(|p| (p - 0.43) * 6.)
        .or_else(|| {
            started
                .get()
                .map(|start| now.saturating_sub(start).as_secs_f32())
        })
        .unwrap_or(-1.);
    let busy = (0. ..0.9).contains(&phase);
    let confirmed = phase >= 0.9 && (phase < 1.8 || frame.time.is_none());
    if busy && frame.time.is_none() {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = started.get() {
                cx.request_rebuild_at(start + Duration::from_millis(900));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    let mut selected = frame
        .time
        .map_or(choice.get(), |_| usize::from(frame.show(1.2, 6.)));
    if segmented(cx, &mut selected, &["Monthly", "Yearly"]) {
        choice.set(selected);
    }
    let mix = cx
        .animate_to("billing", selected as f32, Animation::SNAPPY)
        .clamp(0., 1.);
    row(cx).align(Align::Baseline).gap(4).children(|cx| {
        column(cx)
            .shrink(0.)
            .position(Position::Relative)
            .clip(true)
            .children(|cx| {
                // Keep the first price in flow so Taffy can measure its width and baseline.
                text(cx, "$24")
                    .translate(0., -43. * mix)
                    .opacity(1. - mix)
                    .font_size(35)
                    .weight(700)
                    .color(frame.look.ink);
                text(cx, "$18")
                    .absolute(0., 0.)
                    .translate(0., 43. * (1. - mix))
                    .opacity(mix)
                    .font_size(35)
                    .weight(700)
                    .color(frame.look.ink);
            });
        text(cx, "/ month").font_size(14).color(frame.look.muted);
    });
    column(cx).gap(5).children(|cx| {
        text(cx, "✓  Shared workspaces")
            .font_size(13)
            .color(frame.look.muted);
        text(cx, "✓  Private builds")
            .font_size(13)
            .color(frame.look.muted);
    });
    let size = cx
        .animate_to(
            "plan action width",
            if busy { 36. } else { 150. },
            Animation::SNAPPY,
        )
        .max(36.);
    let name = if confirmed {
        "Studio selected"
    } else {
        "Select Studio"
    };
    if button_base(cx, name)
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
        .children(|cx| {
            if busy {
                plico::widgets::progress_ring_sized(
                    cx,
                    phase / 0.9,
                    17.,
                    2.,
                    frame.look.card,
                    frame.look.muted,
                );
            } else {
                text(cx, name)
                    .font_size(13)
                    .weight(650)
                    .color(frame.look.card);
            }
        })
        .response
        .clicked()
    {
        started.set(Some(now));
    }
}

#[component]
fn activity(cx: &mut UiContext, frame: Frame, _: f32) {
    let quiet = cx.state(|| false);
    let mut enabled = frame.time.map_or(quiet.get(), |_| frame.show(0.8, 6.));
    let focus = cx
        .animate_to("silence", f32::from(enabled), Animation::SMOOTH)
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
    column(cx)
        .height(124.)
        .clip(true)
        .position(Position::Relative)
        .children(|cx| {
            for i in 0..4 {
                let (initial, name, action) = entries[(i + cycle) % entries.len()];
                cx.keyed(i, |cx| {
                    let step = smooth((phase - 0.78) / 0.22);
                    let offset = -40. * step + focus * (68. + 12. * i as f32);
                    row(cx)
                        .absolute(0., 40. * i as f32)
                        .translate(0., offset)
                        .opacity(1. - focus)
                        .width_percent(100.)
                        .height(37.)
                        .gap(9)
                        .align(Align::Center)
                        .children(|cx| {
                            let color = [
                                frame.look.accent,
                                frame.look.coral,
                                Color::Literal(0x587492),
                            ][(i + cycle) % 3];
                            column(cx)
                                .width(27.)
                                .height(27.)
                                .radius(13.5)
                                .background(color)
                                .align(Align::Center)
                                .justify(Justify::Center)
                                .children(|cx| {
                                    text(cx, initial)
                                        .font_size(12)
                                        .weight(700)
                                        .color(Color::Literal(0xffffff));
                                });
                            column(cx).children(|cx| {
                                text(cx, name)
                                    .font_size(13)
                                    .weight(650)
                                    .color(frame.look.ink);
                                text(cx, action).font_size(12).color(frame.look.muted);
                            });
                        });
                });
            }
            if focus > 0. {
                text(cx, "Notifications silenced")
                    .absolute(0., 47.)
                    .font_size(13)
                    .translate(0., 8. * (1. - focus))
                    .opacity(focus)
                    .color(frame.look.muted);
            }
        });
    if switch(cx, "Focus mode", &mut enabled).response().changed() {
        quiet.set(enabled);
    }
}

#[component]
fn scenes(cx: &mut UiContext, frame: Frame, width: f32) {
    let selected = cx.state(|| 0usize);
    let phase = frame
        .phase(1.0, PERIOD)
        .map(|phase| phase * 3.)
        .unwrap_or_else(|| {
            cx.animate_to(
                "photo offset",
                selected.get() as f32,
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
    column(cx)
        .height(height)
        .width_percent(100.)
        .radius(11.)
        .clip(true)
        .position(Position::Relative)
        .background(frame.look.soft)
        .children(|cx| {
            for (photo_index, offset) in [(index, -travel), (next, 1. - travel)] {
                if offset < 1. {
                    cx.keyed(photo_index, |cx| {
                        photo(cx, photo_index, width, height, width * offset)
                    });
                }
            }
        });
    let active = if travel < 0.5 { index } else { next };
    row(cx)
        .justify(Justify::SpaceBetween)
        .align(Align::Center)
        .children(|cx| {
            text(cx, ["Canyon", "Alpine", "Dunes"][active])
                .font_size(14)
                .weight(600)
                .color(frame.look.ink);
            if button(cx)
                .text("Next photo ›")
                .ghost()
                .height(28.)
                .clicked()
            {
                selected.set(selected.get() + 1);
            }
        });
}

#[component]
fn photo(cx: &mut UiContext, index: usize, width: f32, height: f32, offset: f32) {
    let ratio = [1050. / 1575., 1050. / 701., 1050. / 700.][index];
    let w = width.max(height * ratio);
    let h = w / ratio;
    column(cx)
        .absolute(0., 0.)
        .translate(offset, 0.)
        .width(width)
        .height(height)
        .clip(true)
        .children(|cx| {
            column(cx)
                .absolute((width - w) * 0.5, (height - h) * 0.5)
                .width(w)
                .height(h)
                .children(|cx| {
                    image(cx, &PHOTOS[index]).size(w, h);
                });
        });
}

#[component]
fn command(cx: &mut UiContext, frame: Frame, _: f32) {
    let full = cx.state(|| false);
    let selected = frame.time.map_or(full.get(), |_| frame.show(2.0, 4.));
    let lift = cx
        .animate_to("command line", f32::from(selected), Animation::SNAPPY)
        .clamp(0., 1.);
    row(cx)
        .height(32.)
        .gap(4)
        .align(Align::Center)
        .children(|cx| {
            column(cx)
                .height(24.)
                .width(139.)
                .position(Position::Relative)
                .clip(true)
                .children(|cx| {
                    for (i, label) in ["plico run", "plico run --release"].into_iter().enumerate() {
                        cx.keyed(i, |cx| {
                            let offset = (i as f32 - lift) * 24.;
                            text(cx, label)
                                .absolute(0., 3.)
                                .translate(0., offset)
                                .font_size(11)
                                .font_family(FontFamily::Monospace)
                                .color(frame.look.ink);
                        });
                    }
                });
            if button(cx)
                .text(if selected { "Release" } else { "Debug" })
                .height(30.)
                .radius(15.)
                .clicked()
            {
                full.set(!selected);
            }
        });
}

#[component]
fn export(cx: &mut UiContext, frame: Frame, _: f32) {
    let started = cx.state(|| None::<Duration>);
    let now = cx.now();
    let elapsed = started
        .get()
        .map(|start| now.saturating_sub(start).as_secs_f32());
    let phase = frame
        .phase(0.2, 4.)
        .map(|p| p * 4.)
        .or(elapsed)
        .unwrap_or(0.);
    let start_pending = if frame.time.is_some() { 1.1 } else { 0.2 };
    let pending = (start_pending..2.2).contains(&phase);
    let complete = (2.2..3.4).contains(&phase);
    let width = cx.animate_to(
        "export width",
        if pending { 42. } else { 148. },
        Animation::SNAPPY,
    );
    if frame.time.is_none()
        && let Some(start) = started.get()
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
    if button_base(cx, "Export frames")
        .width(width.max(42.))
        .height(42.)
        .radius(21.)
        .clip(true)
        .background(frame.look.ink)
        .align(Align::Center)
        .justify(Justify::Center)
        .disabled(pending || complete)
        .children(|cx| {
            let foreground = frame.look.card;
            if pending {
                plico::widgets::progress_ring_sized(
                    cx,
                    (phase - start_pending) / (2.2 - start_pending),
                    19.,
                    2.,
                    foreground,
                    frame.look.muted,
                );
            } else {
                text(
                    cx,
                    if complete {
                        "Exported ✓"
                    } else {
                        "Export frames"
                    },
                )
                .font_size(14)
                .weight(650)
                .color(foreground);
            }
        })
        .response
        .clicked()
    {
        started.set(Some(now));
    }
}

#[component]
fn reaction(cx: &mut UiContext, frame: Frame, _: f32) {
    let liked = cx.state(|| false);
    let on = frame.time.map_or(liked.get(), |_| frame.show(1.2, 3.));
    let scale = cx.animate_to("reaction", if on { 1.16 } else { 1. }, Animation::BOUNCY);
    let color = if on {
        frame.look.coral
    } else {
        frame.look.muted
    };
    if button_base(cx, "Like preview")
        .height(36.)
        .padding_x(12)
        .radius(18.)
        .background(frame.look.soft)
        .gap(8)
        .align(Align::Center)
        .children(|cx| {
            text(cx, if on { "♥" } else { "♡" })
                .font_size(22)
                .color(color)
                .scale(scale, scale);
            text!(cx, "{}", if on { "1,285" } else { "1,284" })
                .font_size(17)
                .weight(600)
                .color(frame.look.ink);
        })
        .response
        .clicked()
    {
        liked.set(!on);
    }
}

#[component]
fn seats(cx: &mut UiContext, frame: Frame, _: f32) {
    let count = cx.state(|| 3i32);
    let value = frame
        .phase(0.8, 4.)
        .map_or(count.get(), |p| 3 + (swell(p) * 3.).round() as i32);
    row(cx).align(Align::Center).gap(10).children(|cx| {
        if seat_button(cx, "Remove seat", "−", value == 1, frame.look) {
            count.set(value - 1);
        }
        text!(cx, "{value}")
            .font_size(20)
            .weight(700)
            .width(18.)
            .color(frame.look.ink);
        if seat_button(cx, "Add seat", "+", value == 8, frame.look) {
            count.set(value + 1);
        }
        text(cx, "of 8").font_size(13).color(frame.look.muted);
    });
}

#[component]
fn seat_button(cx: &mut UiContext, label: &str, symbol: &str, disabled: bool, look: Look) -> bool {
    button_base(cx, label)
        .width(34.)
        .height(34.)
        .radius(17.)
        .background(look.soft)
        .disabled(disabled)
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            text(cx, symbol)
                .font_size(19)
                .color(if disabled { look.muted } else { look.ink });
        })
        .response
        .clicked()
}

#[component]
fn checklist(cx: &mut UiContext, frame: Frame, _: f32) {
    let levels = cx.state(|| [true, false, false, false]);
    let mut checks = levels.get();
    let labels = [
        "Review layout",
        "Check contrast",
        "Tune springs",
        "Share the preview",
    ];
    let phase = frame.phase(2.2, 6.).map(swell);
    for (i, label) in labels.into_iter().enumerate() {
        cx.keyed(i, |cx| {
            let mut checked = phase.map_or(checks[i], |p| p * 4. > i as f32 + 0.3);
            if checkbox(cx, label, &mut checked).response().changed() {
                checks[i] = checked;
            }
        });
    }
    levels.set(checks);
}

#[component]
fn review(cx: &mut UiContext, frame: Frame, _: f32) {
    let draft = cx.state(String::new);
    let posted = cx.state(String::new);
    let mut value = draft.get();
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
        column(cx)
            .height(58.)
            .padding(10)
            .radius(9.)
            .background(frame.look.soft)
            .children(|cx| {
                text(cx, content).font_size(15).color(if auto_sent {
                    frame.look.accent
                } else {
                    frame.look.ink
                });
            });
    } else {
        let sent = posted.get();
        if !sent.is_empty() {
            text(cx, sent)
                .color(frame.look.ink)
                .font_size(14)
                .ellipsis(true);
        }
        let _ = text_input_string(cx, "Review note", &mut value)
            .placeholder("Mention someone with @")
            .width_percent(100.)
            .response();
        suggestion = value.rsplit_once('@').is_some_and(|(_, name)| {
            name.len() < 4 && "mira".starts_with(&name.to_ascii_lowercase())
        });
    }
    let reveal = cx
        .animate_to("mention entry", f32::from(suggestion), Animation::SNAPPY)
        .clamp(0., 1.);
    column(cx)
        .height(48.)
        .position(Position::Relative)
        .children(|cx| {
            if reveal > 0. {
                let response = button_base(cx, "Mention Mira")
                    .absolute(0., 0.)
                    .width_percent(100.)
                    .height(42.)
                    .background(frame.look.soft)
                    .radius(8.)
                    .padding_x(8)
                    .gap(8)
                    .align(Align::Center)
                    .opacity(reveal)
                    .translate(0., 6. * (1. - reveal))
                    .disabled(!suggestion)
                    .children(|cx| {
                        initials(cx, "M", frame.look.accent, 24.);
                        column(cx).children(|cx| {
                            text(cx, "Mira Chen")
                                .font_size(13)
                                .weight(650)
                                .color(frame.look.ink);
                            text(cx, "Design team")
                                .font_size(11)
                                .color(frame.look.muted);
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
    if button(cx)
        .text(if auto_sent { "Sent ✓" } else { "Send note" })
        .height(34.)
        .radius(17.)
        .disabled(value.trim().is_empty() || auto_sent)
        .clicked()
        && phase.is_none()
    {
        posted.set(value.trim().to_owned());
        value.clear();
    }
    if phase.is_none() {
        draft.set(value);
    }
}

// Demo strings are ASCII so typing can reveal one character per step.
fn typed(sample: &str, progress: f32) -> &str {
    let visible = (progress.clamp(0., 1.) * sample.len() as f32) as usize;
    &sample[..visible]
}

#[component]
fn level(cx: &mut UiContext, frame: Frame, width: f32) {
    let level = cx.state(|| 42.);
    let phase = frame.phase(0.6, 4.);
    let automatic = phase.map(|p| 28. + 58. * f64::from(swell(p)));
    let mut value = automatic.map_or(level.get(), f64::round);
    column(cx)
        .width(width)
        .height(69.)
        .position(Position::Relative)
        .children(|cx| {
            let response = slider(cx, "Output level", &mut value, 0.0..=100.0)
                .step(1.)
                .unstyled()
                .absolute(0., 24.)
                .width(width)
                .height(32.)
                .response();
            if response.changed() {
                level.set(value);
            }
            let thumb = if let Some(value) = automatic {
                cx.jump("level marker", value as f32 / 100.)
            } else {
                cx.animate_to(
                    "level marker",
                    value as f32 / 100.,
                    Animation::tween(Duration::from_millis(100), Easing::EaseOut),
                )
            }
            .clamp(0., 1.);
            let marker = 6. + (width - 12.).max(0.) * thumb;
            let bubble = phase.is_some_and(|p| (0.22..0.70).contains(&p)) || response.pressed();
            let lift = cx
                .animate_to("level bubble", f32::from(bubble), Animation::SNAPPY)
                .clamp(0., 1.);
            column(cx)
                .absolute(0., 38.)
                .width(width)
                .height(4.)
                .radius(2.)
                .background(frame.look.soft)
                .end();
            // The fill changes width. Keep its fractional edge in a drawing
            // and move the fixed-size thumb with a presentation transform.
            column(cx)
                .absolute(0., 0.)
                .width(width)
                .height(52.)
                .children(|cx| {
                    let mut drawing = Drawing::default();
                    let x = f64::from(marker);
                    drawing.fill_rounded_rect(
                        Rect::new(0., 38., x, 42.).to_rounded_rect(2.),
                        frame.look.ink,
                    );
                    cx.draw(drawing);
                });
            column(cx)
                .absolute(0., 34.)
                .translate(marker - 6., 0.)
                .width(12.)
                .height(12.)
                .radius(6.)
                .background(frame.look.ink)
                .end();
            if lift > 0. || bubble {
                column(cx)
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
                    .children(|cx| {
                        text!(cx, "{value:.0}")
                            .font_size(12)
                            .weight(650)
                            .color(frame.look.card);
                    });
            }
            row(cx)
                .absolute(0., 52.)
                .width(width)
                .justify(Justify::SpaceBetween)
                .children(|cx| {
                    for label in ["0", "25", "50", "75", "100"] {
                        cx.keyed(label, |cx| {
                            text(cx, label).font_size(10).color(frame.look.muted);
                        });
                    }
                });
        });
}

#[component]
fn access(cx: &mut UiContext, frame: Frame, width: f32) {
    const CODE: &str = "641827";
    let input = cx.state(String::new);
    let mut value = input.get();
    let phase = frame.phase(1.6, 6.);
    if let Some(p) = phase {
        value = typed(CODE, (p - 0.04) * 2.3).into();
    }
    if phase.is_none() {
        let _ = text_input_string(cx, "Six-digit access code", &mut value)
            .width(width)
            .placeholder("Demo code · 641827")
            .response();
        value.retain(|character| character.is_ascii_digit());
        value.truncate(6);
        input.set(value.clone());
    }
    let correct = value == CODE;
    let merge = cx
        .animate_to("verification", f32::from(correct), Animation::SNAPPY)
        .clamp(0., 1.);
    let w = width.min(222.);
    column(cx)
        .width(w)
        .height(36.)
        .position(Position::Relative)
        .children(|cx| {
            if phase.is_some() && merge < 0.99 {
                row(cx)
                    .width(w)
                    .height(36.)
                    .gap(4)
                    .opacity(1. - merge)
                    .children(|cx| {
                        let mut digits = value.chars();
                        for i in 0usize..6 {
                            cx.keyed(i, |cx| {
                                let digit = digits.next();
                                let show = cx
                                    .animate_to(
                                        "entered digit",
                                        f32::from(digit.is_some()),
                                        Animation::SNAPPY,
                                    )
                                    .clamp(0., 1.);
                                column(cx)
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
                                    .children(|cx| {
                                        let marker = digit.unwrap_or(if i == value.len() {
                                            '│'
                                        } else {
                                            '·'
                                        });
                                        text!(cx, "{marker}")
                                            .font_family(FontFamily::Monospace)
                                            .font_size(17)
                                            .weight(650)
                                            .translate(0., -4. * (1. - show))
                                            .color(frame.look.ink);
                                    });
                            });
                        }
                    });
            }
            if merge > 0. || correct {
                let badge_width = w * (0.58 + 0.42 * merge);
                column(cx)
                    .absolute((w - badge_width) * 0.5, 0.)
                    .width(badge_width)
                    .height(36.)
                    .radius(10.)
                    .background(frame.look.accent)
                    .opacity(merge)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .children(|cx| {
                        text(cx, "Access verified")
                            .font_size(13)
                            .weight(650)
                            .color(frame.look.card);
                    });
            } else if phase.is_none() {
                text(cx, "Enter the six-digit demo code")
                    .font_size(11)
                    .color(frame.look.muted);
            }
        });
}

#[component]
fn view(cx: &mut UiContext, frame: Frame, _: f32) {
    let saved = cx.state(|| 0usize);
    let selected = frame
        .phase(0.4, 6.)
        .map_or(saved.get(), |p| (p * 4.) as usize);
    let entries = [
        ("Files", &icons::FOLDER),
        ("Layers", &icons::LAYERS),
        ("Notes", &icons::MESSAGE_SQUARE),
        ("Tools", &icons::SLIDERS_HORIZONTAL),
    ];
    row(cx).align(Align::Center).gap(2).children(|cx| {
        for (i, (label, asset)) in entries.into_iter().enumerate() {
            cx.keyed(i, |cx| {
                let p = cx
                    .animate_to("nav caption", f32::from(i == selected), Animation::SNAPPY)
                    .clamp(0., 1.);
                if button_base(cx, label)
                    .width(29. + p * 47.)
                    .height(35.)
                    .radius(17.5)
                    .clip(true)
                    .padding_x(7)
                    .gap(5)
                    .align(Align::Center)
                    .background_alpha(p)
                    .background(frame.look.soft)
                    .children(|cx| {
                        svg(cx, asset).size(15., 15.);
                        if p > 0.01 {
                            text(cx, label)
                                .font_size(11)
                                .color(frame.look.ink)
                                .opacity(p)
                                .shrink(0.);
                        }
                    })
                    .response
                    .clicked()
                {
                    saved.set(i);
                }
            });
        }
    });
}

#[component]
fn release(cx: &mut UiContext, frame: Frame, width: f32) {
    let started = cx.state(|| None::<Duration>);
    let released = cx.state(|| false);
    let progress = frame
        .phase(0.2, 6.)
        .map(|p| smooth((p - 0.26) * 5.) * smooth((0.82 - p) * 8.));
    let complete = progress.is_some_and(|p| p >= 0.999);
    let width = cx
        .animate_to(
            "publish width",
            width.min(if complete { 40. } else { 258. }),
            Animation::SNAPPY,
        )
        .max(1.);
    button_base(cx, "Hold to publish")
        .width(width)
        .height(40.)
        .radius(20.)
        .clip(true)
        .background(frame.look.soft)
        .position(Position::Relative)
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            let now = cx.now();
            let p = if let Some(progress) = progress {
                progress
            } else if released.get() {
                1.
            } else if cx.pressed() {
                let start = started.get().unwrap_or(now);
                started.set(Some(start));
                let deadline = start + Duration::from_millis(800);
                if now >= deadline {
                    released.set(true);
                    1.
                } else if cx.display_preferences().reduce_motion {
                    cx.request_rebuild_at(deadline);
                    0.
                } else {
                    cx.request_animation_frame();
                    now.saturating_sub(start).as_secs_f32() / 0.8
                }
            } else {
                started.set(None);
                0.
            };
            let label = if complete {
                "✓"
            } else if p >= 1. {
                "Published ✓"
            } else {
                "Hold to publish"
            };
            text(cx, label)
                .font_size(14)
                .weight(650)
                .color(frame.look.ink);
            let hidden = width * (1. - p);
            if p > 0. {
                // Slide a fixed-size clip across the fill while keeping its
                // copy of the label aligned with the base label.
                column(cx)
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
                    .children(|cx| {
                        column(cx)
                            .absolute(0., 0.)
                            .width(width)
                            .height(40.)
                            .translate(hidden, 0.)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .children(|cx| {
                                text(cx, label)
                                    .font_size(14)
                                    .weight(650)
                                    .color(frame.look.card);
                            });
                    });
            }
        });
}

#[component]
fn status_island(cx: &mut UiContext, frame: Frame, width: f32) {
    let stage = cx.state(|| 0usize);
    let started = cx.state(|| None::<Duration>);
    let now = cx.now();
    let phase = frame.phase(1.7, 6.);
    let selected = phase.map_or(stage.get(), |p| (p * 4.) as usize);
    let within = phase.map_or_else(
        || {
            started.get().map_or(0., |start| {
                (now.saturating_sub(start).as_secs_f32() * 0.5).min(1.)
            })
        },
        |p| (p * 4.).fract(),
    );
    if phase.is_none() && selected != 0 && within < 1. {
        if cx.display_preferences().reduce_motion {
            if let Some(start) = started.get() {
                cx.request_rebuild_at(start + Duration::from_secs(2));
            }
        } else {
            cx.request_animation_frame();
        }
    }
    let w = cx
        .animate_to(
            "status width",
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
    if button_base(cx, labels[selected])
        .width(w)
        .height(37.)
        .radius(18.5)
        .clip(true)
        .background(frame.look.soft)
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            row(cx)
                .gap(7)
                .align(Align::Center)
                .opacity(entry)
                .translate(0., 5. * (1. - entry))
                .children(|cx| match selected {
                    1 => {
                        plico::widgets::progress_ring_sized(
                            cx,
                            within,
                            21.,
                            2.,
                            frame.look.accent,
                            frame.look.card,
                        );
                        text(cx, "Uploading").font_size(12).color(frame.look.ink);
                        text!(cx, "{:.0}%", within * 100.)
                            .font_size(12)
                            .color(frame.look.accent);
                    }
                    2 => {
                        text(cx, "◷  Focus").font_size(12).color(frame.look.ink);
                        text!(cx, "04:{:02}", 59 - (within * 10.) as u32)
                            .font_size(12)
                            .color(frame.look.accent);
                    }
                    3 => {
                        initials(cx, "M", frame.look.accent, 23.);
                        text(cx, "Mira is calling")
                            .font_size(12)
                            .color(frame.look.ink);
                        text(cx, "↗").font_size(16).color(frame.look.accent);
                    }
                    _ => {
                        text(cx, "•••").font_size(13).color(frame.look.muted);
                    }
                });
        })
        .response
        .clicked()
        && phase.is_none()
    {
        stage.set((selected + 1) % labels.len());
        started.set(Some(now));
    }
}

#[component]
fn preview(cx: &mut UiContext, frame: Frame, _: f32) {
    let ready = cx.state(|| false);
    let on = frame.time.map_or(ready.get(), |_| frame.show(1.4, 4.));
    let p = cx
        .animate_to("preview arrow", f32::from(on), Animation::SNAPPY)
        .clamp(0., 1.);
    if button_base(
        cx,
        if on {
            "Preview ready"
        } else {
            "Prepare preview"
        },
    )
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
    .gap(9)
    .children(|cx| {
        text(
            cx,
            if on {
                "Preview ready"
            } else {
                "Prepare preview"
            },
        )
        .font_size(14)
        .weight(650)
        .color(frame.look.card);
        text(cx, if on { "✓" } else { "→" })
            .translate(6. * p, 0.)
            .color(frame.look.card)
            .font_size(17);
    })
    .response
    .clicked()
    {
        ready.set(!on);
    }
}

#[component]
fn initials(cx: &mut UiContext, label: &str, fill: Color, size: f32) {
    column(cx)
        .width(size)
        .height(size)
        .radius(size * 0.5)
        .background(fill)
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            text(cx, label)
                .font_size(12)
                .weight(700)
                .color(Color::Literal(0xffffff));
        });
}

#[component]
fn share(cx: &mut UiContext, frame: Frame, _: f32) {
    let guests = cx.state(|| vec![String::from("Mira"), String::from("Ren")]);
    let mut names = guests.get();
    let entry = cx.state(String::new);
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
    row(cx)
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .children(|cx| {
            row(cx).height(42.).align(Align::Center).children(|cx| {
                for (i, color) in colors.into_iter().enumerate() {
                    let initial = if phase.is_some() {
                        ['M', 'R', 'I', 'J'][i]
                    } else {
                        names
                            .get(i)
                            .and_then(|name| name.chars().next())
                            .unwrap_or(' ')
                    };
                    cx.keyed(i, |cx| {
                        let shown = cx
                            .animate_to("guest", f32::from(i < count), Animation::SNAPPY)
                            .clamp(0., 1.);
                        if shown > 0.001 {
                            column(cx)
                                .width(29. * shown)
                                .height(34.)
                                .opacity(shown)
                                .translate(0., 8. * (1. - shown))
                                .children(|cx| {
                                    let mut label = [0; 4];
                                    initials(
                                        cx,
                                        initial.encode_utf8(&mut label),
                                        Color::Literal(color),
                                        34.,
                                    );
                                });
                        }
                    });
                }
            });
            text!(cx, "{count} people")
                .font_size(13)
                .color(frame.look.muted);
        });
    let mut value = entry.get();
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
        column(cx)
            .height(35.)
            .padding_x(10)
            .radius(8.)
            .background(frame.look.soft)
            .justify(Justify::Center)
            .children(|cx| {
                text(
                    cx,
                    if value.is_empty() {
                        "Invite someone"
                    } else {
                        &value
                    },
                )
                .font_size(14)
                .color(frame.look.ink);
            });
    } else {
        let _ = text_input_string(cx, "Invite someone", &mut value)
            .placeholder("Name")
            .width_percent(100.)
            .response();
    }
    if button(cx)
        .text(if count == 4 {
            "Team complete"
        } else {
            "Invite"
        })
        .height(34.)
        .radius(17.)
        .disabled(count == 4 || value.trim().is_empty())
        .clicked()
        && phase.is_none()
    {
        names.push(value.trim().to_owned());
        guests.set(names);
        value.clear();
    }
    if phase.is_none() {
        entry.set(value);
    }
}

#[component]
fn password(cx: &mut UiContext, frame: Frame, _: f32) {
    let secret = cx.state(TextBuffer::secret).get();
    let visibility = cx.state(|| false);
    let mut visible = visibility.get();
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
        column(cx)
            .height(37.)
            .padding_x(10)
            .radius(8.)
            .justify(Justify::Center)
            .background(frame.look.soft)
            .children(|cx| {
                let dots = "•".repeat(example.len());
                text(
                    cx,
                    if example.is_empty() {
                        "Create a password"
                    } else if revealed {
                        example
                    } else {
                        &dots
                    },
                )
                .font_size(15)
                .color(frame.look.ink);
            });
    } else {
        let _ = text_input(cx, "Password", &secret)
            .password_visible(visible)
            .width_percent(100.)
            .placeholder("Create a password")
            .response();
        if checkbox(cx, "Show password", &mut visible)
            .response()
            .changed()
        {
            visibility.set(visible);
        }
    }
    let current = sample.map_or_else(|| secret.with_value(strength), strength);
    row(cx).width_percent(100.).gap(4).children(|cx| {
        for i in 0usize..4 {
            cx.keyed(i, |cx| {
                column(cx)
                    .width(0.)
                    .grow(1.)
                    .height(4.)
                    .radius(2.)
                    .background(if i < current {
                        frame.look.accent
                    } else {
                        frame.look.soft
                    })
                    .end();
            });
        }
    });
    text(
        cx,
        [
            "8+ characters, a number, a symbol",
            "Weak",
            "Fair",
            "Good",
            "Strong",
        ][current],
    )
    .font_size(13)
    .color(if current == 4 {
        frame.look.accent
    } else {
        frame.look.muted
    });
}

#[component]
fn search(cx: &mut UiContext, frame: Frame, _: f32) {
    let query = cx.state(String::new);
    let selection = cx.state(|| None::<usize>);
    let mut value = query.get();
    let phase = frame.phase(2.3, 6.);
    if let Some(p) = phase {
        value = typed("pro", (p - 0.12) * 4.).into();
        column(cx)
            .height(35.)
            .padding_x(10)
            .radius(8.)
            .background(frame.look.soft)
            .justify(Justify::Center)
            .children(|cx| {
                text!(
                    cx,
                    "⌕  {}",
                    if value.is_empty() { "Search" } else { &value }
                )
                .font_size(14)
                .color(frame.look.ink);
            });
    } else {
        let _ = text_input_string(cx, "Search projects", &mut value)
            .width_percent(100.)
            .placeholder("Search…")
            .response();
        if value != query.get() {
            selection.set(None);
        }
        query.set(value.clone());
    }
    let lower = value.to_lowercase();
    let entries = ["New project", "Profile settings", "Projects"];
    let wanted = if let Some(p) = phase {
        Some((((p - 0.35).max(0.) * 6.) as usize).min(2))
    } else {
        selection.get()
    };
    let row_height = 31.;
    column(cx)
        .height(3. * row_height)
        .position(Position::Relative)
        .children(|cx| {
            let chosen = cx.animate_to(
                "search selection",
                wanted.unwrap_or(0) as f32,
                Animation::SNAPPY,
            );
            let mut count = 0usize;
            for (i, label) in entries.into_iter().enumerate() {
                if !lower.is_empty() && label.to_lowercase().contains(&lower) {
                    let row = count;
                    count += 1;
                    cx.keyed(i, |cx| {
                        let strength = (1. - (chosen - row as f32).abs()).clamp(0., 1.);
                        if button_base(cx, label)
                            .height(row_height)
                            .absolute(0., row as f32 * row_height)
                            .width_percent(100.)
                            .padding_x(9)
                            .radius(6.)
                            .align(Align::Center)
                            .background(frame.look.soft)
                            .background_alpha(if wanted.is_some() { strength } else { 0. })
                            .children(|cx| {
                                text(cx, label).font_size(13).color(frame.look.ink);
                            })
                            .response
                            .clicked()
                        {
                            selection.set(Some(row));
                        }
                    });
                }
            }
            if count == 0 && !lower.is_empty() {
                text(cx, "No results").font_size(13).color(frame.look.muted);
            }
        });
}

#[component]
fn post(cx: &mut UiContext, frame: Frame, _: f32) {
    const LIMIT: usize = 56;
    let draft = cx.state(String::new);
    let posted = cx.state(|| None::<Duration>);
    let now = cx.now();
    let phase = frame.phase(0.8, 6.);
    let mut value = draft.get();
    let elapsed = phase
        .map(|p| (p - 0.76) * 6.)
        .or_else(|| {
            posted
                .get()
                .map(|start| now.saturating_sub(start).as_secs_f32())
        })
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
        text(cx, message).font_size(15).color(frame.look.ink);
    } else {
        let _ = text_input_string(cx, "Update text", &mut value)
            .width_percent(100.)
            .placeholder("Write an update…")
            .response();
        if posted.get().is_some() {
            text(cx, "Update posted")
                .font_size(13)
                .color(frame.look.accent);
        }
    }
    let used = value.chars().count();
    let valid = used <= LIMIT && !value.trim().is_empty();
    row(cx).align(Align::Center).gap(7).children(|cx| {
        let color = if used + 10 >= LIMIT {
            frame.look.coral
        } else {
            frame.look.accent
        };
        plico::widgets::progress_ring_sized(
            cx,
            used.min(LIMIT) as f32 / LIMIT as f32,
            23.,
            2.,
            color,
            frame.look.soft,
        );
        text!(cx, "{}", LIMIT as i32 - used as i32)
            .font_size(12)
            .color(frame.look.muted)
            .grow(1.);
        if button(cx)
            .text(if elapsed >= 0. && (value.is_empty() || phase.is_some()) {
                "Posted"
            } else {
                "Post"
            })
            .height(32.)
            .radius(16.)
            .disabled(!valid || flying)
            .clicked()
            && phase.is_none()
        {
            posted.set(Some(now));
            value.clear();
        }
    });
    column(cx)
        .height(48.)
        .position(Position::Relative)
        .children(|cx| {
            if flying && !cx.display_preferences().reduce_motion {
                for (i, symbol) in ["✦", "•", "a", "✧", "·", "✓", "•"].into_iter().enumerate()
                {
                    cx.keyed(i, |cx| {
                        let spread = smooth(burst);
                        let dx = (i as f32 - 3.) * 15. * spread;
                        let dy = 90. * burst
                            - (42. + (i % 3) as f32 * 16.) * (burst * std::f32::consts::PI).sin();
                        text(cx, symbol)
                            .absolute(125., 8.)
                            .translate(dx, dy)
                            .color(if i % 2 == 0 {
                                frame.look.accent
                            } else {
                                frame.look.coral
                            })
                            .font_size(12)
                            .opacity(1. - burst);
                    });
                }
            }
        });
    if phase.is_none() {
        draft.set(value);
    }
}
