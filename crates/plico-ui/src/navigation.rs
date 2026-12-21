use plico::{Direction, SvgAsset, icons};
use plico_tree::prelude::*;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

// Observe the actual pane, not the window. A resize triggers one extra
// declaration only when it crosses the component's compact breakpoint.
fn adaptive<T: Copy + Default + PartialEq + 'static, R>(
    ui: &mut Ui,
    classify: impl Fn(f64) -> T + 'static,
    body: impl FnOnce(&mut Ui, T) -> R,
) -> R {
    ui.local(
        || Rc::new(Cell::new(T::default())),
        |compact, ui| {
            let (id, out) = column()
                .width_full()
                .min_width(0.)
                .align(Align::Center)
                .show_id(ui, |ui| body(ui, compact.get()));
            let compact = Rc::clone(compact);
            ui.observe_layout(move |rect| {
                let Some(bounds) = rect(id) else {
                    return false;
                };
                let next = classify(bounds.width());
                compact.replace(next) != next
            });
            out.inner
        },
    )
}

#[derive(Clone, Copy)]
pub struct PathItem<'a> {
    pub name: &'a str,
    pub icon: &'a SvgAsset,
}

impl<'a> PathItem<'a> {
    pub fn new(name: &'a str, icon: &'a SvgAsset) -> Self {
        Self { name, icon }
    }
}

/// A root-to-leaf path. Selecting an ancestor returns its index without
/// changing the path until the host has actually navigated there.
pub fn path_control<'a>(label: &'a str, items: &'a [PathItem<'a>]) -> PathControl<'a> {
    PathControl {
        label,
        items,
        popup: false,
    }
}

#[must_use]
pub struct PathControl<'a> {
    label: &'a str,
    items: &'a [PathItem<'a>],
    popup: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum PathMode {
    #[default]
    Full,
    Icons,
    Popup,
}
impl PathControl<'_> {
    pub fn popup(mut self) -> Self {
        self.popup = true;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Option<usize> {
        if self.popup {
            return self.render(ui, PathMode::Popup);
        }
        let count = self.items.len() as f64;
        // Reserve the icon, padding and separator before distributing name space.
        let base = count * 32. - 12.;
        adaptive(
            ui,
            move |width| {
                if width < base + 60. {
                    PathMode::Popup
                } else if width < base + 60. * count {
                    PathMode::Icons
                } else {
                    PathMode::Full
                }
            },
            |ui, mode| self.render(ui, mode),
        )
    }

    fn render(self, ui: &mut Ui, mode: PathMode) -> Option<usize> {
        let leaf = self.items.last()?;
        if mode == PathMode::Popup {
            return ui.local(
                || false,
                |open, ui| {
                    let choices = self
                        .items
                        .iter()
                        .enumerate()
                        .rev()
                        .map(|(index, item)| {
                            MenuItem::new(index, item.name)
                                .icon(item.icon)
                                .checked(index + 1 == self.items.len())
                        })
                        .collect::<Vec<_>>();
                    menu(self.label, open)
                        .trigger(
                            button(self.label)
                                .gap(5.)
                                .align(Align::Center)
                                .aria_label(self.label),
                        )
                        .show_with_trigger(ui, &choices, |ui| {
                            icon(leaf.icon).size(15., 15.).show(ui);
                            text(leaf.name).ellipsis(true).semantic_hidden().show(ui);
                            icon(&icons::CHEVRON_DOWN)
                                .size(12., 12.)
                                .color(Color::Muted)
                                .show(ui);
                        })
                },
            );
        }
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let separator = if direction == Direction::Rtl {
            &icons::CHEVRON_LEFT
        } else {
            &icons::CHEVRON_RIGHT
        };
        row()
            .group(self.label)
            .width_full()
            .min_width(0.)
            .align(Align::Center)
            .direction(direction)
            .clip(true)
            .show(ui, |ui| {
                let mut selected = None;
                for (i, item) in self.items.iter().enumerate() {
                    if i != 0 {
                        icon(separator)
                            .key(("separator", i))
                            .size(12., 12.)
                            .color(Color::Muted)
                            .show(ui);
                    }
                    let middle = i > 0 && i + 1 < self.items.len();
                    let icon_only = middle && mode == PathMode::Icons;
                    let response = button_base(item.name)
                        .key(i)
                        .min_width(20.)
                        .shrink(if icon_only { 0. } else { 1. })
                        .height(24.)
                        .padding_x(2.)
                        .gap(4.)
                        .align(Align::Center)
                        .radius(5.)
                        .focus_ring_offset(-2.)
                        .tooltip(item.name)
                        .hover_background(Color::ControlHover)
                        .pressed_background(Color::ControlPressed)
                        .show_children(ui, |ui| {
                            column().size(16., 16.).shrink(0.).show(ui, |ui| {
                                icon(item.icon).size(16., 16.).show(ui);
                            });
                            if !icon_only {
                                text(item.name).ellipsis(true).semantic_hidden().show(ui);
                            }
                        });
                    if response.clicked() {
                        selected = Some(i);
                    }
                }
                selected
            })
            .inner
    }
}

/// One width per divider. The last column takes the remaining space.
pub fn column_view(widths: &mut [f32]) -> ColumnView<'_> {
    ColumnView {
        widths,
        height: 200.,
    }
}
#[must_use]
pub struct ColumnView<'a> {
    widths: &'a mut [f32],
    height: f32,
}
impl ColumnView<'_> {
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(0.);
        self
    }
    pub fn show(self, ui: &mut Ui, mut content: impl FnMut(&mut Ui, usize)) {
        let minimum = 89. * self.widths.len() as f32 + 88.;
        adaptive(
            ui,
            move |width| width < f64::from(minimum),
            |ui, narrow| {
                let preferred = 88.
                    + self
                        .widths
                        .iter()
                        .map(|width| width.max(88.) + 1.)
                        .sum::<f32>();
                let render = |ui: &mut Ui| {
                    columns(
                        ui,
                        self.widths,
                        0,
                        &RefCell::new(&mut content as &mut RenderColumn<'_>),
                    )
                };
                if narrow {
                    scroll()
                        .axis(ScrollAxis::Horizontal)
                        .width_full()
                        .height(self.height)
                        .show(ui, |ui| {
                            column()
                                .width(preferred)
                                .height(self.height)
                                .show(ui, render);
                        });
                } else {
                    column()
                        .width_full()
                        .height(self.height)
                        .clip(true)
                        .show(ui, render);
                }
            },
        );
    }
}

type RenderColumn<'a> = dyn FnMut(&mut Ui, usize) + 'a;
fn columns(
    ui: &mut Ui,
    widths: &mut [f32],
    index: usize,
    content: &RefCell<&mut RenderColumn<'_>>,
) {
    let Some((width, rest)) = widths.split_first_mut() else {
        content.borrow_mut()(ui, index);
        return;
    };
    // The two pane callbacks run sequentially. Release the borrow before
    // traversing the next divider, including when the column contains a view.
    split_pane(width)
        .fill()
        .limits(SplitLimits {
            first_min: 88.,
            second_min: 88. * (rest.len() + 1) as f32,
            ..Default::default()
        })
        .aria_label(&format!("Column {} width", index + 1))
        .show(
            ui,
            |ui| content.borrow_mut()(ui, index),
            |ui| columns(ui, rest, index + 1, content),
        );
}

pub use plico_tree::widgets::{PageControl, page_control};
