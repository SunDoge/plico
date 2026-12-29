//! Keep the native players' one-shot, loop, reversal and toggle semantics.

use kubai_icons::{duotone, layered, line};
use plico::Color;
use plico_renderer::{SvgDocument, svg::usvg};

use crate::Style;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    pub style: Style,
    pub hover: bool,
    pub reduced: bool,
    pub color: [u8; 3],
    pub badge: Option<[u8; 3]>,
}

impl Pose {
    // Kubai mixes the secondary slots into white. Keep its ink percentages
    // but let SVG composite against the actual surface, including on-accent
    // buttons where both opaque slots would otherwise resolve to white.
    fn paint(&self, light_percent: u16) -> kubai_icons::Paint {
        let [r, g, b] = self.color;
        let ink = format!("#{r:02X}{g:02X}{b:02X}");
        let tone = |percent: u16| {
            let alpha = (percent * 255 + 50) / 100;
            format!("{ink}{alpha:02X}")
        };
        kubai_icons::Paint {
            light: tone(light_percent),
            fill: tone(20),
            badge: match self.badge {
                Some([r, g, b]) => format!("#{r:02X}{g:02X}{b:02X}"),
                None => ink.clone(),
            },
            ink,
            ids: String::new(),
        }
    }
}

pub(crate) trait Artwork: 'static {
    type Player: Default;
    const COLOR: Color;
    const OUTSET: f32 = 0.;

    fn document(tree: usvg::Tree) -> SvgDocument {
        SvgDocument::unfiltered(tree.into())
    }

    fn frame(
        &self,
        player: &mut Self::Player,
        pose: Pose,
        now: f64,
        initial: bool,
    ) -> (String, bool);
}

impl Artwork for line::Icon {
    type Player = line::Player;
    const COLOR: Color = Color::Foreground;

    fn frame(&self, player: &mut Self::Player, pose: Pose, now: f64, _: bool) -> (String, bool) {
        let look = self.look(pose.style.line, pose.style.stroke);
        if pose.reduced {
            player.reset();
        } else {
            player.hover(look, pose.hover, now);
        }
        player.frame(look, now, &pose.paint(42))
    }
}

impl Artwork for duotone::Icon {
    type Player = duotone::Player;
    const COLOR: Color = Color::Literal(0x5a76f2);

    fn frame(&self, player: &mut Self::Player, pose: Pose, now: f64, _: bool) -> (String, bool) {
        if pose.reduced {
            player.jump(pose.hover);
        } else {
            player.hover(self, pose.hover, now);
        }
        player.frame(self, now, &pose.paint(40))
    }
}

impl Artwork for layered::Icon {
    type Player = layered::Player;
    const COLOR: Color = Color::Literal(0x5393ff);
    // The 36-unit SVG pads its 31-unit canvas for the shadow. Match MyGO's
    // layout and hit box, reserving the extra 2.5 units only while painting.
    const OUTSET: f32 = 2.5 / 31.;

    fn document(tree: usvg::Tree) -> SvgDocument {
        SvgDocument::new(tree.into())
    }

    fn frame(
        &self,
        player: &mut Self::Player,
        pose: Pose,
        now: f64,
        initial: bool,
    ) -> (String, bool) {
        let mut paint = layered::paint(pose.color);
        paint.badge = pose.badge;
        paint.variant = pose.style.layered;
        player.select(self, pose.style.selected, now);
        if initial {
            // An already-saved item must not animate from the unsaved artwork on mount.
            player.jump(false);
        }
        if pose.reduced {
            player.jump(pose.hover);
        } else {
            player.hover(self, pose.hover, now);
        }
        player.frame(self, now, &paint)
    }
}
