use plico_tree::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
#[rustfmt::skip]
pub(crate) fn overlay(ui: &mut Ui<'_>, enabled: bool) {
    if enabled {
        shader(&super::BLACK_HOLE).absolute_fill().pointer_uniforms().show(ui).expect("valid black hole shader");
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn overlay(_: &mut Ui<'_>, _: bool) {}

#[plico_tree::component]
#[rustfmt::skip]
pub(crate) fn page(ui: &mut Ui<'_>, enabled: &mut bool) {
    text("Black hole").font_size(22.).weight(650).show(ui);
    text("A small lens at your pointer. Toggle it on, then move across any page.").color(Color::Muted).show(ui);
    #[cfg(not(target_arch = "wasm32"))]
    {
        control_row(10.).show(ui, |ui| {
            switch("Gravitational lens", enabled).show(ui);
            text(if *enabled { "Overlay on" } else { "Overlay off" }).color(Color::Muted).show(ui);
        });
        let description = "A 20 px dark core inside a broad gravitational field. \
            Nearby text and edges bend toward the pointer; \
            distortion fades smoothly within 300 px.";
        panel().title("How it works").child(text(description).font_size(14.).color(Color::Muted)).show(ui);
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = enabled;
        text("Backdrop-reading shaders require the desktop wgpu host.").color(Color::Muted).show(ui);
    }
}
