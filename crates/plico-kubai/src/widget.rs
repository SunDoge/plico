use std::cell::RefCell;

use kurbo::Affine;
use plico_renderer::{SemanticNode, SemanticRole, SvgDocument, svg::usvg};
use plico_tree::{
    AccessCx, BoxConstraints, BoxStyle, Component, DirtyFlags, FlexDirection, Key, LayoutCx,
    PaintCx, Scene, Size, Ui, Widget, WidgetSpec,
};

use crate::{
    Icon,
    player::{Artwork, Pose},
};

impl<I: Artwork> Component for Icon<I> {
    type Response = ();

    fn show(self, ui: &mut Ui<'_>) {
        ui.widget(Spec(self));
    }
}

struct Spec<I: Artwork>(Icon<I>);

struct Picture<I: Artwork> {
    spec: Icon<I>,
    playback: RefCell<Playback<I::Player>>,
}

impl<I: Artwork> WidgetSpec for Spec<I> {
    type Widget = Picture<I>;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.0.key
    }

    fn mount(self) -> (Picture<I>, ()) {
        (
            Picture {
                spec: self.0,
                playback: RefCell::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Picture<I>) -> (DirtyFlags, ()) {
        let old = &widget.spec;
        let mut dirty = DirtyFlags::empty();
        if !std::ptr::eq(self.0.source, old.source) {
            *widget.playback.get_mut() = Playback::default();
            dirty |= DirtyFlags::PAINT;
        }
        if self.0.size != old.size {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.0.style != old.style {
            dirty |= DirtyFlags::PAINT;
        }
        if self.0.label != old.label {
            dirty |= DirtyFlags::ACCESS;
        }
        widget.spec = self.0;
        (dirty, ())
    }
}

impl<I: Artwork> Widget for Picture<I> {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle::default()
            .square(self.spec.size)
            .shrink(0.)
            .to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.constrain(Size::new(self.spec.size, self.spec.size))
    }

    fn interactive(&self) -> bool {
        self.spec.style.hover.is_none()
    }

    fn paint_outset(&self) -> [f32; 2] {
        [self.spec.size * I::OUTSET; 2]
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(label) = self.spec.label.as_deref().filter(|label| !label.is_empty()) {
            node.set_role_and_label(SemanticRole::Image, label);
        }
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = self.spec.style;
        let [r, g, b, alpha] = cx
            .theme()
            .resolve_rgba(style.color.unwrap_or(I::COLOR))
            .to_be_bytes();
        if alpha == 0 {
            return;
        }
        let pose = Pose {
            style,
            color: [r, g, b],
            badge: style.badge.map(|color| {
                let [_, r, g, b] = cx.theme().resolve(color).to_be_bytes();
                [r, g, b]
            }),
            hover: style.hover.unwrap_or(cx.hovered()),
            reduced: cx.display_preferences().reduce_motion,
        };
        let mut state = self.playback.borrow_mut();
        if state.more || state.previous != Some(pose) {
            let now = cx.now().as_secs_f64() * 1000.;
            let initial = state.previous.is_none();
            let (markup, more) = self
                .spec
                .source
                .frame(&mut state.player, pose, now, initial);
            state.previous = Some(pose);
            state.more = more;
            state.frame.update(markup, I::document);
        }
        if state.more {
            cx.repaint_next_frame();
        }
        let rect = cx.rect();
        let pad = rect.width().min(rect.height()) * f64::from(I::OUTSET);
        state.frame.draw(rect.inflate(pad, pad), alpha, scene);
    }
}

#[derive(Default)]
struct Playback<P> {
    player: P,
    previous: Option<Pose>,
    more: bool,
    frame: Frame,
}

/// Keep stable documents (including identical successive motion samples) in
/// the backend's raster cache without filling the view's static SVG cache.
#[derive(Default)]
struct Frame {
    markup: String,
    document: Option<SvgDocument>,
}

impl Frame {
    fn update(&mut self, markup: String, document: fn(usvg::Tree) -> SvgDocument) {
        if self.markup == markup {
            return;
        }
        self.markup = markup;
        self.document = usvg::Tree::from_str(&self.markup, &usvg::Options::default())
            .ok()
            .map(document);
    }

    fn draw(&self, bounds: kurbo::Rect, alpha: u8, scene: &mut Scene) {
        let Some(document) = &self.document else {
            return;
        };
        let side = bounds.width().min(bounds.height());
        if side <= 0. {
            return;
        }
        let offset = bounds.center().to_vec2() - kurbo::Vec2::new(side / 2., side / 2.);
        let scale = side / f64::from(document.0.size().width());
        scene.fade(f32::from(alpha) / 255., Some(bounds), |scene| {
            scene.draw_svg(
                document.clone(),
                Affine::translate(offset) * Affine::scale(scale),
            );
        });
    }
}
