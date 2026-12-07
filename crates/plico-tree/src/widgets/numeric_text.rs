//! Single-line numeric content transitions. Source: MyGO ui/content.go,
//! revision 2b2ff53d (MIT), see licenses/MyGo-MIT.txt.

use std::{cell::RefCell, sync::Arc, time::Duration};

use kurbo::{Affine, Rect};
use plico::{Animation, SpringOptions, ValueChannel};
use plico_renderer::{
    Scene, SemanticNode, SemanticRole, TextContext,
    style::TextAlign,
    text::{brush_for_color, layout_text_styled_overflow},
};

use crate::{
    AccessCx, BoxConstraints, Color, DirtyFlags, LayoutCx, PaintCx, Size, Theme, Ui, Widget,
    WidgetSpec, style::resolve_color,
};

type Layout = parley::Layout<[u8; 4]>;

struct Replacement {
    previous: Arc<str>,
    channel: ValueChannel,
    down: bool,
    animation: Animation,
}

fn common_ends(old: &str, new: &str) -> (usize, usize) {
    let prefix = old
        .chars()
        .zip(new.chars())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(c, _)| c.len_utf8())
        .sum();
    (prefix, suffix)
}

/// A single-line numeric content transition with stable surrounding characters.
#[must_use = "call .show(ui) to render"]
pub struct NumericText<'a> {
    value: &'a str,
    down: bool,
    animation: Animation,
    size: Option<f32>,
    weight: u16,
    now: Duration,
}

impl NumericText<'_> {
    pub fn font_size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn animation(mut self, animation: Animation) -> Self {
        self.animation = animation;
        self
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui<'_>) {
        self.animation.validate();
        self.now = ui.now();
        ui.widget(self);
    }
}

/// Animate changed characters. Assistive technology reads the target value
/// throughout the transition. Use `down` to roll the changed part downwards.
pub fn numeric_text(value: &str, down: bool) -> NumericText<'_> {
    NumericText {
        value,
        down,
        animation: Animation {
            spring: SpringOptions::CONTENT_REPLACEMENT,
            ..Animation::SMOOTH
        },
        size: None,
        weight: 400,
        now: Duration::ZERO,
    }
}

pub struct NumericTextWidget {
    value: Arc<str>,
    size: Option<f32>,
    weight: u16,
    replacement: RefCell<Option<Replacement>>,
}

impl NumericTextWidget {
    fn shape(
        &self,
        text: &mut TextContext,
        value: Arc<str>,
        size: f32,
        color: [u8; 4],
    ) -> Arc<Layout> {
        layout_text_styled_overflow(
            text,
            value,
            size,
            f32::from(self.weight),
            false,
            0.,
            None,
            TextAlign::Start,
            color,
            Arc::from([]),
            None,
            None,
            false,
        )
    }

    fn size_and_color(&self, theme: &Theme) -> (f32, [u8; 4]) {
        (
            self.size
                .unwrap_or_else(|| f32::from(theme.metrics.font_size)),
            brush_for_color(resolve_color(theme, Color::Foreground)),
        )
    }
}

impl Widget for NumericTextWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let (size, color) = self.size_and_color(cx.theme());
        let layout = self.shape(cx.text(), Arc::clone(&self.value), size, color);
        constraints.constrain(Size::new(layout.width().ceil(), layout.height().ceil()))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let (size, color) = self.size_and_color(cx.theme());
        let current = self.shape(cx.text(), Arc::clone(&self.value), size, color);
        let current_scene = cx.text().glyph_scene(&current);
        let mut replacement = self.replacement.borrow_mut();
        let Some(flight) = replacement.as_mut() else {
            scene.append_cached_scene((*current_scene).clone(), Affine::IDENTITY);
            return;
        };
        let (progress, moving) = flight.channel.sample(cx.now(), 1., flight.animation, false);
        if !moving {
            *replacement = None;
            scene.append_cached_scene((*current_scene).clone(), Affine::IDENTITY);
            return;
        }
        cx.repaint_next_frame();
        let old = self.shape(cx.text(), Arc::clone(&flight.previous), size, color);
        let old_scene = cx.text().glyph_scene(&old);
        let k = f64::from(progress.clamp(0., 1.));
        let height = f64::from(current.height().max(old.height()));
        let left = -height;
        let right = f64::from(current.width().max(old.width())) + height;
        let band = |x0, x1| Rect::new(x0, -height, x1, height * 2.);
        if cx.display_preferences().reduce_motion || current.len() != 1 || old.len() != 1 {
            paint_band(scene, &old_scene, band(left, right), (0., 0.), 1. - k);
            paint_band(scene, &current_scene, band(left, right), (0., 0.), k);
            return;
        }
        let (prefix, suffix) = common_ends(&flight.previous, &self.value);
        let old_start = caret_x(&old, prefix);
        let new_start = caret_x(&current, prefix);
        let old_end = caret_x(&old, flight.previous.len() - suffix);
        let new_end = caret_x(&current, self.value.len() - suffix);
        let suffix_offset = (old_end - new_end) * (1. - k);
        let travel = f64::from(current.height()) * if flight.down { -0.6 } else { 0.6 };
        if prefix > 0 {
            paint_band(scene, &current_scene, band(left, new_start), (0., 0.), 1.);
        }
        if suffix > 0 {
            paint_band(
                scene,
                &current_scene,
                band(new_end + suffix_offset, right),
                (suffix_offset, 0.),
                1.,
            );
        }
        paint_band(
            scene,
            &old_scene,
            band(old_start, old_end),
            (0., -travel * k),
            1. - k,
        );
        paint_band(
            scene,
            &current_scene,
            band(new_start, new_end + suffix_offset),
            (0., travel * (1. - k)),
            k,
        );
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Label;
        node.label = Some(self.value.to_string());
    }

    crate::impl_widget_any!();
}

fn caret_x(layout: &Layout, byte: usize) -> f64 {
    parley::Cursor::from_byte_index(layout, byte, parley::Affinity::Downstream)
        .geometry(layout, 0.)
        .x0
}

fn paint_band(scene: &mut Scene, text: &Scene, clip: Rect, offset: (f64, f64), alpha: f64) {
    if clip.width() <= 0. || alpha <= 0. {
        return;
    }
    if alpha == 1. {
        scene.push_clip_layer(Affine::IDENTITY, &clip);
    } else {
        scene.push_layer(
            peniko::BlendMode::default(),
            alpha as f32,
            Affine::IDENTITY,
            &clip,
            None,
        );
    }
    scene.append_cached_scene(text.clone(), Affine::translate(offset));
    scene.pop_layer();
}

impl WidgetSpec for NumericText<'_> {
    type Widget = NumericTextWidget;
    type Response = ();

    fn mount(self) -> (NumericTextWidget, ()) {
        (
            NumericTextWidget {
                value: Arc::from(self.value),
                size: self.size,
                weight: self.weight,
                replacement: RefCell::new(None),
            },
            (),
        )
    }

    fn update(self, widget: &mut NumericTextWidget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if widget.value.as_ref() != self.value {
            let previous = std::mem::replace(&mut widget.value, Arc::from(self.value));
            let mut channel = ValueChannel::new(0., self.now);
            channel.sample(self.now, 1., self.animation, false);
            *widget.replacement.get_mut() = Some(Replacement {
                previous,
                channel,
                down: self.down,
                animation: self.animation,
            });
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        if widget.size != self.size || widget.weight != self.weight {
            widget.size = self.size;
            widget.weight = self.weight;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}
