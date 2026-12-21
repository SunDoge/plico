use plico_tree::prelude::*;

#[derive(Default)]
struct Application {
    local_a: i32,
    local_b: i32,
    global: i32,
}

impl TreeView for Application {
    #[component]
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        grid().size_full().padding(24.).gap(16.).grid_columns([fr(1.), fr(1.)])
            .grid_rows([fr(1.), fr(1.)]).show(ui, |ui| {
                counter("Local A · application state", &mut self.local_a).show(ui);
                counter("Local B · application state", &mut self.local_b).show(ui);
                counter("Global A · shared state", &mut self.global).show(ui);
                counter("Global B · shared state", &mut self.global).show(ui);
            });
    }
}

#[rustfmt::skip]
fn counter<'a>(title: &'a str, count: &'a mut i32) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        column().min_width(0.).padding(16.).gap(12.).radius(12.).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                text(title).font_size(16.).weight(600).show(ui);
                fmt!("{count}").font_size(36.).show(ui);
                row().gap(8.).wrap(true).show(ui, |ui| {
                    if button("−").ghost().show(ui).clicked() {
                        *count -= 1;
                    }
                    if button("+").primary().show(ui).clicked() {
                        *count += 1;
                    }
                    if button("Reset").show(ui).clicked() {
                        *count = 0;
                    }
                });
            });
    })
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::DesktopServices::interactive().run_source(
        TreeSource::new(Application::default()),
        plico_desktop::WindowOptions::new()
            .title("Local and global counters")
            .initial_inner_size(640, 480)
            .min_inner_size(560, 440),
    )
}
