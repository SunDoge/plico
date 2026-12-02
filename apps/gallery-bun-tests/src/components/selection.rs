use napi::bindgen_prelude::Result;
use napi_derive::napi;
use plico::prelude::*;
use plico_runtime::HostView;

use crate::session::Session;

#[derive(Default)]
struct Segments {
    selected: usize,
    custom: usize,
    equal: bool,
    direction: Direction,
}

impl HostView for Segments {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width_percent(100.)
            .padding(20)
            .gap(8)
            .align(Align::Start)
            .children(|cx| {
                let control = segmented_control(
                    cx,
                    &mut self.selected,
                    &["Light", "Dark", "System settings"],
                )
                .label("Appearance")
                .direction(self.direction);
                if self.equal {
                    control.fill_equally().changed();
                } else {
                    control.changed();
                }
                segmented_base(cx, &mut self.custom, 3)
                    .label("View")
                    .track(|layout| layout.padding(3).gap(2))
                    .fill_equally()
                    .width(120.)
                    .children(|cx, segments| {
                        for (index, label) in ["List", "Grid", "Columns"].into_iter().enumerate() {
                            segments
                                .segment(cx, index, label)
                                .disabled(index == 1)
                                .style(|face| face.padding(4).radius(6.))
                                .children(|cx| {
                                    text(cx, if index == 0 { "1" } else { "2" });
                                });
                        }
                    });
                button(cx).text("After");
            });
    }
}

#[napi]
pub fn mount_segments(equal: bool, rtl: bool) -> Result<Session> {
    Session::mount_component(
        Segments {
            equal,
            direction: if rtl { Direction::Rtl } else { Direction::Ltr },
            ..Default::default()
        },
        if equal { 520 } else { 400 },
        260,
    )
}
#[derive(Default)]
struct Format {
    bold: bool,
    italics: bool,
    preview: bool,
    disabled: bool,
    changes: usize,
    actions: usize,
    guides: bool,
}

impl HostView for Format {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx).gap(10.).padding(10.).children(|cx| {
            button(cx).text("Before");
            toggle_group(cx, "Style").fill_equally().children(|cx| {
                self.changes += usize::from(toggle_button(cx, "Bold", &mut self.bold).changed());
                self.changes += usize::from(
                    toggle_button(cx, "Italic style", &mut self.italics)
                        .disabled(self.disabled)
                        .changed(),
                );
                self.actions += usize::from(button(cx).text("Reset").clicked());
            });
            button(cx).text("After");
            toolbar(cx).aria_label("Preview tools").children(|cx| {
                button(cx).text("Fit");
                toggle_group(cx, "Overlay").children(|cx| {
                    toggle_button(cx, "Guides", &mut self.guides).response();
                });
                toggle_button(cx, "Preview", &mut self.preview).response();
            });
            button(cx).text("Close");
        });
    }
}

#[napi]
pub fn mount_toggle_group() -> Result<Session> {
    Session::mount_component(Format::default(), 360, 260)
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

#[napi(object, object_from_js = false)]
pub struct SelectedSegments {
    pub appearance: u32,
    pub custom: u32,
}

#[napi]
impl Session {
    #[napi]
    pub fn selected_segments(&self) -> Result<SelectedSegments> {
        let view = self.component::<Segments>()?;
        Ok(SelectedSegments {
            appearance: view.selected as u32,
            custom: view.custom as u32,
        })
    }

    #[napi]
    pub fn set_equal_segments(&mut self, equal: bool) -> Result<()> {
        self.update_component(|view: &mut Segments| view.equal = equal)
    }

    #[napi]
    pub fn toggle_group_state(&self) -> Result<ToggleGroupState> {
        let view = self.component::<Format>()?;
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
        self.update_component(|view: &mut Format| view.disabled = true)
    }
}
