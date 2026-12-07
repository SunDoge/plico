//! Time-triggered reveal that reuses the child layout and paint fragments.

use std::time::Duration;

use kurbo::{Affine, Point};
use plico_renderer::Scene;

use crate::{
    BoxConstraints, BoxStyle, Color, DirtyFlags, FlexDirection, LayoutCx, PaintCx, Size, Ui,
    Widget, WidgetSpec, impl_box_style_methods, widgets::flex::TaffyLayout,
};

#[must_use = "call .show(ui, ...) to declare the content"]
pub struct Reveal {
    style: BoxStyle,
    timing: Option<(Duration, Duration)>,
    placeholder: Option<Color>,
}

pub struct RevealWidget {
    settings: Reveal,
    layout: TaffyLayout,
}

/// Keep one layout box while an optional entrance animates the content at paint time.
pub fn reveal() -> Reveal {
    Reveal {
        style: BoxStyle::default(),
        timing: None,
        placeholder: None,
    }
}

impl Reveal {
    impl_box_style_methods!(style);

    /// Reveal at a timestamp on the host frame clock and scale in over `duration`.
    pub fn timing(mut self, at: Duration, duration: Duration) -> Self {
        self.timing = Some((at, duration));
        self
    }

    /// Show this fill while waiting for the reveal. Content keeps its destination layout.
    pub fn placeholder(mut self, fill: Color) -> Self {
        self.placeholder = Some(fill);
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>)) {
        ui.container(self, body);
    }
}

impl Widget for RevealWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.settings.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.layout.run(self.taffy_style(), cx, constraints)
    }

    fn clips_children(&self) -> bool {
        self.settings.style.clip
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = &self.settings.style;
        let timing = self
            .settings
            .timing
            .filter(|_| !cx.display_preferences().reduce_motion);
        let now = cx.now();
        if let Some((at, _)) = timing
            && now < at
        {
            cx.paint_box(
                scene,
                &BoxStyle {
                    background: self.settings.placeholder,
                    ..*style
                },
            );
            cx.repaint_at(at);
            return;
        }

        cx.paint_box(scene, style);
        let progress = timing.map_or(1., |(at, duration)| {
            if duration.is_zero() {
                1.
            } else {
                (now.saturating_sub(at).as_secs_f64() / duration.as_secs_f64()).min(1.)
            }
        });
        if progress >= 1. {
            cx.paint_box_children(scene, style);
        } else {
            cx.repaint_next_frame();
            if progress > 0. {
                let mut children = Scene::new();
                cx.paint_box_children(&mut children, style);
                let center: Point = cx.rect().center();
                let transform = Affine::scale_about(1. - (1. - progress).powi(3), center);
                scene.append_cached_scene(children, transform);
            }
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Reveal {
    type Widget = RevealWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, ()) {
        (
            RevealWidget {
                settings: self,
                layout: TaffyLayout::default(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if self.style != widget.settings.style {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.timing != widget.settings.timing || self.placeholder != widget.settings.placeholder
        {
            dirty |= DirtyFlags::PAINT;
        }
        widget.settings = self;
        (dirty, ())
    }
}
