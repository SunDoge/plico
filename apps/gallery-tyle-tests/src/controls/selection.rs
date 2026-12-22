use super::*;
use plico::Direction;

#[derive(Debug, Default)]
pub(super) struct Segments {
    selected: usize,
    custom: usize,
    equal: bool,
    direction: Direction,
}

impl Segments {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        ui.provide(self.direction, |ui| {
            column()
                .width_full()
                .padding(20.)
                .gap(8.)
                .align(Align::Start)
                .show(ui, |ui| {
                    let control =
                        segmented(&mut self.selected, &["Light", "Dark", "System settings"])
                            .aria_label("Appearance");
                    let control = if self.equal {
                        control.fill_equally()
                    } else {
                        control
                    };
                    control.show(ui);
                    segmented(&mut self.custom, &["List", "Grid", "Columns"])
                        .aria_label("View")
                        .disabled_indices(&[1])
                        .fill_equally()
                        .show_custom(
                            ui,
                            row().padding(3.).gap(2.).width(120.),
                            |face, _| face.padding(4.).radius(6.),
                            |ui, label, _| {
                                text(if label == "List" { "1" } else { "2" })
                                    .semantic_hidden()
                                    .show(ui);
                            },
                        );
                    button("After").show(ui);
                });
        });
    }
}

#[derive(Debug, Default, Clone, tyle::Tyle)]
pub struct Format {
    bold: bool,
    italics: bool,
    preview: bool,
    disabled: bool,
    changes: u32,
    actions: u32,
    guides: bool,
}

impl Format {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        column().width_full().gap(10.).padding(10.).show(ui, |ui| {
            button("Before").show(ui);
            toggle_group("Style").fill_equally().show(ui, |ui| {
                self.changes += u32::from(toggle_button("Bold", &mut self.bold).show(ui));
                self.changes += u32::from(
                    toggle_button("Italic style", &mut self.italics)
                        .disabled(self.disabled)
                        .show(ui),
                );
                self.actions += u32::from(button("Reset").show(ui).clicked());
            });
            button("After").show(ui);
            toolbar().aria_label("Preview tools").show(ui, |ui| {
                button("Fit").show(ui);
                toggle_group("Overlay").show(ui, |ui| {
                    toggle_button("Guides", &mut self.guides).show(ui);
                });
                toggle_button("Preview", &mut self.preview).show(ui);
            });
            button("Close").show(ui);
        });
    }
}

#[tyle::export]
pub fn mount_segments(equal: bool, rtl: bool) {
    let view = Fixture::Segments(Segments {
        equal,
        direction: if rtl { Direction::Rtl } else { Direction::Ltr },
        ..Default::default()
    });
    mount(view, Size::new(if equal { 520. } else { 400. }, 260.))
}

#[tyle::export]
pub fn mount_toggle_group() {
    let view = Fixture::ToggleGroup(Format::default());
    mount(view, Size::new(360., 260.))
}

#[derive(tyle::Tyle)]
pub struct SelectedSegments {
    pub appearance: u32,
    pub custom: u32,
}

#[tyle::export]
pub fn selected_segments() -> SelectedSegments {
    UI.with_borrow(|ui| {
        let Fixture::Segments(view) = ui.as_ref().unwrap().view() else {
            panic!("mount segments first")
        };
        SelectedSegments {
            appearance: view.selected as u32,
            custom: view.custom as u32,
        }
    })
}

#[tyle::export]
pub fn toggle_group_state() -> Format {
    UI.with_borrow(|ui| match ui.as_ref().unwrap().view() {
        Fixture::ToggleGroup(view) => view.clone(),
        _ => panic!("mount toggle group first"),
    })
}

#[tyle::export]
pub fn set_equal_segments(equal: bool) {
    update(|view| match view {
        Fixture::Segments(view) => view.equal = equal,
        _ => panic!("mount segments first"),
    });
}

#[tyle::export]
pub fn disable_italic_toggle() {
    update(|view| match view {
        Fixture::ToggleGroup(view) => view.disabled = true,
        _ => panic!("mount toggle group first"),
    });
}
