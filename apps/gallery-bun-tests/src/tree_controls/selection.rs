use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico::Direction;
use plico_tree::{Size, TreeTester, prelude::*};

use super::{Controls, TreeSession};

#[derive(Default)]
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

#[derive(Default)]
pub(super) struct Format {
    bold: bool,
    italics: bool,
    preview: bool,
    disabled: bool,
    changes: usize,
    actions: usize,
    guides: bool,
}

impl Format {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        column().width_full().gap(10.).padding(10.).show(ui, |ui| {
            button("Before").show(ui);
            toggle_group("Style").fill_equally().show(ui, |ui| {
                self.changes += usize::from(toggle_button("Bold", &mut self.bold).show(ui));
                self.changes += usize::from(
                    toggle_button("Italic style", &mut self.italics)
                        .disabled(self.disabled)
                        .show(ui),
                );
                self.actions += usize::from(button("Reset").show(ui).clicked());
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

#[napi]
pub fn mount_segments(equal: bool, rtl: bool) -> TreeSession {
    let view = Controls::Segments(Segments {
        equal,
        direction: if rtl { Direction::Rtl } else { Direction::Ltr },
        ..Default::default()
    });
    TreeSession::mount(TreeTester::with_viewport(
        view,
        Size::new(if equal { 520. } else { 400. }, 260.),
    ))
}

#[napi]
pub fn mount_toggle_group() -> TreeSession {
    let view = Controls::ToggleGroup(Format::default());
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(360., 260.)))
}

#[napi(object, object_from_js = false)]
pub struct SelectedSegments {
    pub appearance: u32,
    pub custom: u32,
}

#[napi(object, object_from_js = false)]
pub struct ToggleGroupState {
    pub bold: bool,
    pub italics: bool,
    pub preview: bool,
    pub guides: bool,
    pub changes: u32,
    pub actions: u32,
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn selected_segments(&self) -> Result<SelectedSegments> {
        let Controls::Segments(view) = self.tester.view() else {
            return Err(Error::from_reason(
                "session does not contain segmented controls",
            ));
        };
        Ok(SelectedSegments {
            appearance: view.selected as u32,
            custom: view.custom as u32,
        })
    }

    #[napi]
    pub fn set_equal_segments(&mut self, equal: bool) -> Result<()> {
        let Controls::Segments(view) = self.tester.view_mut() else {
            return Err(Error::from_reason(
                "session does not contain segmented controls",
            ));
        };
        view.equal = equal;
        self.tester.source.request_rebuild();
        self.tester.frame();
        Ok(())
    }

    #[napi]
    pub fn toggle_group_state(&self) -> Result<ToggleGroupState> {
        let Controls::ToggleGroup(view) = self.tester.view() else {
            return Err(Error::from_reason(
                "session does not contain a toggle group",
            ));
        };
        Ok(ToggleGroupState {
            bold: view.bold,
            italics: view.italics,
            preview: view.preview,
            guides: view.guides,
            changes: view.changes as u32,
            actions: view.actions as u32,
        })
    }

    #[napi]
    pub fn disable_italic_toggle(&mut self) -> Result<()> {
        let Controls::ToggleGroup(view) = self.tester.view_mut() else {
            return Err(Error::from_reason(
                "session does not contain a toggle group",
            ));
        };
        view.disabled = true;
        self.tester.source.request_rebuild();
        self.tester.frame();
        Ok(())
    }
}
