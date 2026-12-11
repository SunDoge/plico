#![cfg(feature = "wgpu")]

use std::time::Duration;

use plico::VirtualClock;
use plico_desktop::{CaptureOptions, CaptureSession};
use plico_tree::{TreeSource, prelude::*};

struct Card(usize);

impl TreeView for Card {
    fn show(&mut self, ui: &mut Ui<'_>) {
        let (size, color, opacity) = [
            ([96., 40.], 0x441077, 1.),
            ([224., 148.], 0x4491cc, 0.55),
            ([110., 180.], 0xec813f, 0.8),
        ][self.0];
        column().align(Align::Start).show(ui, |ui| {
            column()
                .size(size[0], size[1])
                .radius(14.)
                .background(Color::Literal(color))
                .opacity(opacity)
                .animate_style(Animation::SMOOTH)
                .show(ui, |ui| {
                    text("Motion").show(ui);
                });
        });
    }
}

#[test]
#[ignore = "requires a working wgpu adapter"]
fn interrupting_style_motion_matches_the_presented_pixels_and_exact_rest_pose() {
    let clock = VirtualClock::default();
    let mut card = TreeSource::with_clock(Card(0), clock.clone());
    let mut capture = CaptureSession::default();
    let options = CaptureOptions::new(320, 240);
    capture.render(&mut card, options).unwrap();
    card.update(|view| view.0 = 1);
    capture.render(&mut card, options).unwrap();
    clock.advance(Duration::from_millis(110)).unwrap();
    let before = capture.render(&mut card, options).unwrap();
    card.update(|view| view.0 = 2);
    let handoff = capture.render(&mut card, options).unwrap();
    assert_eq!(before.pixel_diff(&handoff, 0).different, 0);

    clock.advance(Duration::from_millis(48)).unwrap();
    let moving = capture.render(&mut card, options).unwrap();
    assert!(handoff.pixel_diff(&moving, 2).different > 100);

    clock.advance(Duration::from_secs(2)).unwrap();
    let settled = capture.render(&mut card, options).unwrap();
    let mut static_pose = TreeSource::with_clock(Card(2), clock);
    let expected = capture.render(&mut static_pose, options).unwrap();
    assert_eq!(settled.pixel_diff(&expected, 0).different, 0);
}
