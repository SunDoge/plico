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
    fn tint(&self, mut paint: kubai_icons::Paint) -> kubai_icons::Paint {
        if let Some([r, g, b]) = self.badge {
            paint.badge = format!("#{r:02X}{g:02X}{b:02X}");
        }
        paint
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
        player.frame(look, now, &pose.tint(line::paint(pose.color)))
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
        player.frame(self, now, &pose.tint(duotone::paint(pose.color)))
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
