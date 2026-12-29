//! Timeline composition follows MyGO examples/timeline at 2b2ff53d (MIT).

use plico::TimelinePass;
use plico_tree::prelude::*;

#[derive(Default)]
pub(super) struct Intro {
    run: u64,
    paused: bool,
    reverse: bool,
    seek: Option<f32>,
}

impl Intro {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        ui.timeline(
            TimelineOptions {
                run: self.run,
                paused: self.paused,
                reverse: self.reverse,
                progress: self.seek,
                ..Default::default()
            },
            |ui, timeline| self.compose(ui, timeline),
        );
    }

    #[rustfmt::skip]
    fn compose(&mut self, ui: &mut Ui<'_>, timeline: &mut TimelinePass<'_>) {
        let ms = Duration::from_millis;
        let slide = timeline.tween(Tween::new(-420., 0., ms(450)));
        let grow = timeline.tween_at(Tween::new(0.9, 1., ms(450)), with_previous(Duration::ZERO));
        let fade = timeline.tween_at(Tween::new(0., 1., ms(300)).easing(Easing::Linear), at_time(ms(150)));
        timeline.label("rows");
        let names = ["Plan", "Build", "Ship"];
        let rows: [f32; 3] = std::array::from_fn(|index| {
            timeline.tween_at(Tween::new(0., 1., ms(240)).easing(Easing::Linear),
                at_label("rows", ms(90 * index as u64)))
        });
        let bounce = timeline.tween_at(Tween::new(10., 0., ms(360)).easing(Easing::Bounce(&Easing::EaseOut)),
            at_time(ms(450)));

        column().width_full().align(Align::Center).gap(18.).clip(true).show(ui, |ui| {
            column().width_full().max_width(300.).padding(22.).gap(10.).radius(16.).background(Color::Surface)
                .translate(slide, bounce).scale(grow).show(ui, |ui| {
                    row().opacity(fade).translate(0., (1. - fade) * 12.)
                        .child(text("A timeline").font_size(20.).weight(700)).show(ui);
                    for (name, amount) in names.into_iter().zip(rows) {
                        row().key(name).gap(8.).opacity(amount).translate(0., (1. - amount) * 14.)
                            .child(text(name).color(Color::Muted)).show(ui);
                    }
                });
            self.controls(ui);
            control_row(10.).width_full().max_width(400.).show(ui, |ui| {
                let mut value = f64::from(timeline.progress());
                let scrubber = slider("Playback position", &mut value, 0. ..=1.).width(1.).grow(1.).show(ui);
                let seek =
                    (scrubber.pressed() || scrubber.changed()).then_some(value as f32);
                ui.set_if_changed(&mut self.seek, seek);
                fmt!(
                    "{} / {} ms",
                    timeline.time().as_millis(),
                    timeline.duration().as_millis()
                ).font_size(12.).color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn controls(&mut self, ui: &mut Ui<'_>) {
        row().gap(8.).wrap(true).show(ui, |ui| {
            let before = (self.run, self.paused, self.reverse);
            button("Restart").primary().on_click(|| self.run = self.run.wrapping_add(1)).show(ui);
            button("Pause").disabled(self.paused).on_click(|| self.paused = true).show(ui);
            button("Play").disabled(!self.paused).on_click(|| self.paused = false).show(ui);
            button("Reverse").toggle_on_click(&mut self.reverse).show(ui);
            ui.request_rebuild_if((self.run, self.paused, self.reverse) != before);
        });
    }
}
