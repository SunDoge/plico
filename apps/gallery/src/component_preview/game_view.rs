//! Steer a ship with held keys and launch pulses with Space or a click.
//! @family Games

use plico::drawing::{Drawing, Rect, Shape};
use plico_game::{Game, Input, RATE};
use plico_tree::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

#[derive(Default)]
struct Flight {
    x: f64,
    previous: f64,
    pulses: Vec<(f64, f64)>,
    fired: u32,
}

impl Game for Flight {
    fn update(&mut self, input: &Input) {
        self.previous = self.x;
        let width = f64::from(input.size()[0]);
        if input.down("KeyA") || input.down("ArrowLeft") {
            self.x -= 3.;
        }
        if input.down("KeyD") || input.down("ArrowRight") {
            self.x += 3.;
        }
        let limit = (width / 2. - 12.).max(0.);
        self.x = self.x.clamp(-limit, limit);
        for (_, y) in &mut self.pulses {
            *y -= 4.;
        }
        self.pulses.retain(|(_, y)| *y >= 0.);
        if input.pressed("Space") || input.pointer_pressed(0) {
            self.pulses.push((self.x, f64::from(input.size()[1]) - 34.));
            self.fired += 1;
        }
    }

    fn draw(&mut self, out: &mut Drawing, r: Rect, a: f64) {
        out.fill(r.to_path(0.1), Color::Literal(0x17182b));
        for i in 0..48 {
            let x = (f64::from((i * 127 + 23) % 997) / 997. * r.width()).floor();
            let y = (f64::from((i * 137 + 71) % 911) / 911. * r.height()).floor();
            out.fill(
                Rect::new(x, y, x + 2., y + 2.).to_path(0.1),
                Color::Literal(0x76728e),
            );
        }
        let origin = r.center().x;
        for (x, y) in &self.pulses {
            let x = origin + x;
            out.fill(
                Rect::new(x - 1., *y, x + 2., y + 7.).to_path(0.1),
                Color::Literal(0xf9c568),
            );
        }
        let x = origin + self.previous + (self.x - self.previous) * a;
        let y = r.height() - 26.;
        for (row, extent) in [1., 3., 5., 7., 11.].into_iter().enumerate() {
            let top = y + row as f64 * 3.;
            out.fill(
                Rect::new(x - extent, top, x + extent, top + 3.).to_path(0.1),
                Color::Literal(0xefded2),
            );
        }
        out.fill(
            Rect::new(x - 2., y + 6., x + 2., y + 12.).to_path(0.1),
            Color::Literal(0xaa6ccc),
        );
    }
}

#[derive(Default)]
struct Timing {
    last: Option<Duration>,
    lag: Duration,
}

impl Timing {
    fn advance(&mut self, game: &mut impl Game, input: &mut Input, now: Duration) -> f64 {
        let rate = match game.rate() {
            0 => RATE,
            r => r,
        };
        let step = Duration::from_nanos((1_000_000_000 / u64::from(rate)).max(1));
        if let Some(last) = self.last {
            self.lag += now.saturating_sub(last).min(Duration::from_millis(250));
        }
        self.last = Some(now);
        while self.lag >= step {
            game.update(input);
            input.step();
            self.lag -= step;
        }
        self.lag.as_secs_f64() / step.as_secs_f64()
    }
}

struct GameSession {
    flight: Rc<RefCell<Flight>>,
    input: Rc<RefCell<Input>>,
    timing: Timing,
}

impl Default for GameSession {
    fn default() -> Self {
        let mut input = Input::default();
        input.set_size([320., 172.]);
        Self {
            flight: Rc::new(RefCell::new(Flight::default())),
            input: Rc::new(RefCell::new(input)),
            timing: Timing::default(),
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let now = ui.now();
    ui.local(GameSession::default, |session, ui| {
        ui.request_animation_frame();
        let alpha = {
            let mut flight = session.flight.borrow_mut();
            let mut input = session.input.borrow_mut();
            session.timing.advance(&mut *flight, &mut input, now)
        };
        text("Move with A/D or the arrow keys. Press Space or click to fire.").show(ui);
        let input_rc = Rc::clone(&session.input);
        let flight_rc = Rc::clone(&session.flight);
        game_surface(ui, "Flight deck", 320., 172., move |ev| input_rc.borrow_mut().handle(ev),
            move |drawing, viewport| flight_rc.borrow_mut().draw(drawing, viewport, alpha));
        let world = session.flight.borrow();
        text_fmt(format_args!(
            "Position {:+.0} · Shots {}",
            world.x, world.fired
        )).show(ui);
    });
}
