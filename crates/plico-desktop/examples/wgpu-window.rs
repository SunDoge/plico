//! The shared wgpu window host running an owned retained tree.
use plico_tree::prelude::*;

static PROGRESS: plico::ShaderAsset = plico::shader_asset!("assets/progress.wgsl");

#[derive(Default)]
struct Counter {
    count: i32,
    reported: Option<i32>,
    input: String,
    reported_input: Option<String>,
    animated: bool,
}

impl TreeView for Counter {
    fn show(&mut self, ui: &mut Ui<'_>) {
        content(ui, &mut self.count, &mut self.input, &mut self.animated);
        if self.reported_input.as_ref() != Some(&self.input) {
            println!("input={:?}", self.input);
            self.reported_input = Some(self.input.clone());
        }
        if self.reported != Some(self.count) {
            println!("count={}", self.count);
            self.reported = Some(self.count);
        }
    }
}

#[rustfmt::skip]
fn content(ui: &mut Ui<'_>, count: &mut i32, value: &mut String, animated: &mut bool) {
    column().size_full().padding(32.).gap(18.).background(Color::Surface).show(ui, |ui| {
        text("Plico / wgpu").font_size(26.).weight(600).show(ui);
        text("Shared window host, layout and input dispatch").font_size(14.).color(Color::Muted).show(ui);
        column().selectable(true).padding(24.).gap(16.).radius(12.).background(Color::Panel)
            .border(1., Color::Border).opacity(0.94).show(ui, |ui| {
                text("A normal Plico component").font_size(18.).weight(600).show(ui);
                fmt!("Count: {}", *count).font_size(32.).show(ui);
                text("中文与日本語の文字 · café · 👩‍💻").font_size(16.).show(ui);
                text("拖动选择文字 · 双击选词 · 三击选段落 · Ctrl+C 复制").font_size(14.).color(Color::Muted).show(ui);
                text_input("Native input", value).placeholder("Type here · 中文 · 日本語").show(ui);
                row().gap(10.).show(ui, |ui| {
                    if button("Increment").primary().show(ui).clicked() {
                        *count += 1;
                    }
                    if button("Reset").ghost().show(ui).clicked() {
                        *count = 0;
                    }
                    if button(if *animated { "Pause effect" } else { "Animate effect" }).ghost().show(ui).clicked() {
                        *animated = !*animated;
                    }
                });
                shader(&PROGRESS).size(380., 12.).radius(6.).clip(true).values(&[count.rem_euclid(11) as f32 / 10.])
                    .animated(*animated).show(ui).expect("valid progress shader");
            });
    });
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_source(
        TreeSource::with_clock(Counter::default(), plico::SystemClock::default()),
        plico_desktop::WindowOptions::new()
            .title("Plico — wgpu shared host")
            .initial_inner_size(620, 480)
            .min_inner_size(520, 450),
    )
}
