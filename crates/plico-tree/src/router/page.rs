use kurbo::Affine;
use peniko::{BlendMode, Fill};
use plico_renderer::{Scene, SemanticNode, SemanticRole};

use crate::{
    AccessCx, BoxConstraints, BoxStyle, Color, DirtyFlags, Key, LayoutCx, PaintCx, Presentation,
    Size, Widget, WidgetSpec,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Pose {
    pub(super) opacity: f32,
    hidden: bool,
    active: bool,
    offset: f32,
    dim: f32,
    stacked: bool,
    shadow: bool,
}

impl Pose {
    pub(super) const CURRENT: Self = Self {
        opacity: 1.,
        hidden: false,
        active: true,
        offset: 0.,
        dim: 0.,
        stacked: false,
        shadow: false,
    };

    pub(super) const HIDDEN: Self = Self {
        hidden: true,
        active: false,
        ..Self::CURRENT
    };

    pub(super) fn lower(shown: f32, direction: f32, active: bool) -> Self {
        Self {
            offset: -0.3 * shown * direction,
            dim: 0.06 * shown,
            stacked: true,
            active,
            ..Self::CURRENT
        }
    }

    pub(super) fn upper(offset: f32, direction: f32, active: bool) -> Self {
        Self {
            offset: offset * direction,
            stacked: true,
            shadow: true,
            active,
            ..Self::CURRENT
        }
    }
}

pub(super) struct Page<'a> {
    key: u64,
    pose: Pose,
    title: Option<&'a str>,
}

impl<'a> Page<'a> {
    pub(super) fn new(key: u64, pose: Pose) -> Self {
        Self {
            key,
            pose,
            title: None,
        }
    }

    pub(super) fn title(mut self, title: Option<&'a str>) -> Self {
        self.title = title;
        self
    }
}

pub(super) struct PageWidget {
    pose: Pose,
    width: f32,
    title: Option<String>,
}

impl Widget for PageWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if self.pose.hidden {
            return Size::ZERO;
        }
        let size = constraints.max;
        for child in cx.children() {
            cx.layout_child(child, BoxConstraints::tight(size));
            cx.place_child(child, crate::Point::ZERO);
        }
        self.width = size.width;
        cx.tree.apply_presentation(cx.node_id, self.presentation());
        size
    }

    fn taffy_style(&self) -> taffy::Style {
        if self.pose.hidden {
            return taffy::Style {
                display: taffy::Display::None,
                ..Default::default()
            };
        }
        taffy::Style {
            position: taffy::Position::Absolute,
            inset: taffy::Rect {
                left: taffy::LengthPercentageAuto::length(0.),
                top: taffy::LengthPercentageAuto::length(0.),
                right: taffy::LengthPercentageAuto::auto(),
                bottom: taffy::LengthPercentageAuto::auto(),
            },
            size: taffy::Size::from_percent(1., 1.),
            ..Default::default()
        }
    }

    fn presentation(&self) -> Presentation {
        Presentation::default().translated(self.width * self.pose.offset, 0.)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.pose.hidden || self.pose.opacity == 0. {
            return;
        }
        let fade = self.pose.opacity < 1.;
        if fade {
            scene.push_layer(
                BlendMode::default(),
                self.pose.opacity,
                Affine::IDENTITY,
                &cx.rect(),
                None,
            );
        }
        if self.pose.stacked {
            cx.paint_box(
                scene,
                &BoxStyle {
                    background: Some(Color::Surface),
                    elevation: self.pose.shadow.then_some(crate::Elevation {
                        ambient: Some(plico::BoxShadow {
                            offset_x: 0.,
                            offset_y: 0.,
                            blur: 16.,
                            spread: 0.,
                            opacity: 0.15,
                            color: Color::Literal(0x000000),
                        }),
                        contact: None,
                    }),
                    ..Default::default()
                },
            );
        }
        cx.paint_children(scene);
        if self.pose.dim > 0. {
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                peniko::Color::BLACK.multiply_alpha(self.pose.dim),
                None,
                &cx.rect(),
            );
        }
        if fade {
            scene.pop_layer();
        }
    }

    fn is_inert(&self) -> bool {
        !self.pose.active
    }

    fn focusable(&self) -> bool {
        self.pose.active
    }

    fn tab_stop(&self) -> bool {
        false
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        if let Some(title) = &self.title {
            node.role = SemanticRole::Group;
            node.label = Some(title.clone());
            node.states.focus_target = self.pose.active;
        }
    }

    crate::impl_widget_any!();
}

impl WidgetSpec for Page<'_> {
    type Widget = PageWidget;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(Key::of(self.key))
    }

    fn mount(self) -> (PageWidget, ()) {
        (
            PageWidget {
                pose: self.pose,
                width: 0.,
                title: self.title.map(str::to_owned),
            },
            (),
        )
    }

    fn update(self, widget: &mut PageWidget) -> (DirtyFlags, ()) {
        let old = std::mem::replace(&mut widget.pose, self.pose);
        let mut dirty = DirtyFlags::empty();
        if old.hidden != self.pose.hidden {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if old.offset != self.pose.offset {
            dirty |= DirtyFlags::PLACEMENT;
        }
        if old.opacity != self.pose.opacity
            || old.stacked != self.pose.stacked
            || old.shadow != self.pose.shadow
            || old.dim != self.pose.dim
        {
            dirty |= DirtyFlags::PAINT;
        }
        if widget.title.as_deref() != self.title {
            widget.title = self.title.map(str::to_owned);
            dirty |= DirtyFlags::ACCESS;
        }
        if old.active != self.pose.active {
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}
