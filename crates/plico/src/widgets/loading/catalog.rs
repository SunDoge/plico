use super::{draw::Frame, patterns, radial, shapes};
use std::time::Duration;

macro_rules! catalog {
    ($($kind:ident => ($name:literal, $millis:literal, $aspect:literal, $family:ident)),+ $(,)?) => {
        /// Loading.dev indicators, in the upstream Gallery order.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum LoadingKind { $($kind),+ }
        impl LoadingKind {
            pub const ALL: [Self;29] = [$(Self::$kind),+];
            pub const fn name(self) -> &'static str {
                match self { $(Self::$kind => $name),+ }
            }
            pub const fn cycle(self) -> Duration {
                Duration::from_millis(match self { $(Self::$kind => $millis),+ })
            }
            pub const fn aspect(self) -> f64 {
                match self { $(Self::$kind => $aspect),+ }
            }
            pub(super) fn render(self, frame: &mut Frame) {
                match self { $(Self::$kind => $family::render(self, frame)),+ }
            }
        }
    }
}

catalog! {
    Arc => ("Arc", 800, 1.0, radial),
    Atom => ("Atom", 1000, 1.0, radial),
    Blocks => ("Blocks", 1300, 1.0, patterns),
    BouncingDots => ("Bouncing dots", 500, 1.15, patterns),
    Cascade => ("Cascade", 1500, 1.0, radial),
    CircularDots => ("Circular dots", 800, 1.0, patterns),
    Classic => ("Classic", 1200, 1.0, patterns),
    ClassicV2 => ("Classic v2", 800, 1.0, patterns),
    Clock => ("Clock", 1200, 1.0, radial),
    Comet => ("Comet", 700, 1.0, radial),
    Compass => ("Compass", 500, 1.0, shapes),
    Dual => ("Dual", 1000, 1.0, radial),
    Eclipse => ("Eclipse", 1200, 1.0, shapes),
    Flip => ("Flip", 1200, 1.0, shapes),
    Gather => ("Gather", 1600, 1.0, patterns),
    Leap => ("Leap", 1800, 1.0, patterns),
    LinearDots => ("Linear dots", 900, 0.9375, patterns),
    Loading => ("Loading", 1000, 1.0, patterns),
    Morph => ("Morph", 1200, 1.0, shapes),
    Orbit => ("Orbit", 750, 1.0, radial),
    Pulse => ("Pulse", 1200, 1.0, patterns),
    Radar => ("Radar", 1500, 1.0, radial),
    Ring => ("Ring", 800, 1.0, radial),
    Ripple => ("Ripple", 1200, 1.0, patterns),
    Slide => ("Slide", 2400, 1.0, shapes),
    Snake => ("Snake", 1400, 1.0, radial),
    Swirl => ("Swirl", 1200, 1.0, patterns),
    Trace => ("Trace", 1200, 1.0, radial),
    Wave => ("Wave", 900, 1.0, patterns),
}
