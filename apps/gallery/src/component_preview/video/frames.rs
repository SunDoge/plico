use plico::Bitmap;
use plico_tree::prelude::*;
use plico_video::{FramePlayer, VideoFrame, video};
use std::{f32::consts::TAU, time::Duration};

const FRAMES: usize = 48;
const FRAME_MS: u64 = 50;
const WIDTH: u32 = 128;
const HEIGHT: u32 = 72;

fn waves() -> FramePlayer<Bitmap> {
    let frames = (0..FRAMES)
        .map(|index| {
            let phase = TAU * index as f32 / FRAMES as f32;
            let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
            for y in 0..HEIGHT {
                let v = y as f32 / HEIGHT as f32;
                for x in 0..WIDTH {
                    let u = x as f32 / WIDTH as f32;
                    let ridge =
                        0.52 + 0.15 * (u * TAU + phase).sin() + 0.04 * (u * TAU * 2. - phase).cos();
                    let d = v - ridge;
                    let rgb = if d.abs() < 0.018 {
                        [254, 221, 170]
                    } else if d < 0. {
                        [
                            38 + (45. * v) as u8,
                            39 + (45. * v) as u8,
                            94 + (50. * v) as u8,
                        ]
                    } else {
                        let light = 0.5 + 0.5 * (d * 35. - phase * 2.).cos();
                        [
                            139 + (55. * light) as u8,
                            64 + (46. * light) as u8,
                            96 + (31. * light) as u8,
                        ]
                    };
                    pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
                }
            }
            VideoFrame {
                image: Bitmap::from_rgba(WIDTH, HEIGHT, pixels).expect("valid RGBA wave frame"),
                duration: Duration::from_millis(FRAME_MS),
            }
        })
        .collect();
    let mut player = FramePlayer::from_frames(frames).expect("nonempty wave clip");
    player.set_loop(true);
    player
}

#[rustfmt::skip]
pub(in crate::component_preview) fn preview(ui: &mut Ui<'_>) {
    let now = ui.now();
    ui.local(waves, |player, ui| {
        column().width_percent(100.).max_width(px(320.)).gap(8.).show(ui, |ui| {
            video(ui, player).size(320., 180.).radius(8.).aria_label("Moving waves").show(ui);
            let mut position = player.position(now).as_secs_f64();
            let duration = player.duration().expect("indexed clip duration").as_secs_f64();
            if slider("Playback position", &mut position, 0.0..=duration).width_percent(100.).step(0.05).show(ui)
                .changed()
            {
                player.seek(Duration::from_secs_f64(position));
                ui.request_rebuild();
            }
            row().align(Align::Center).gap(10.).show(ui, |ui| {
                if button(if player.playing() { "Pause" } else { "Play" }).show(ui).clicked() {
                    if player.playing() {
                        player.pause();
                    } else {
                        player.play();
                    }
                    ui.request_rebuild();
                }
                let mut looping = player.looping();
                if switch("Loop", &mut looping).show(ui).changed() {
                    player.set_loop(looping);
                }
                text_fmt(format_args!("{position:.2} / {duration:.2} s")).show(ui);
            });
        });
    });
}
