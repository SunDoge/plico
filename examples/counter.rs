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
                    button("−").ghost().on_click(|| *count -= 1).show(ui);
                    button("+").primary().on_click(|| *count += 1).show(ui);
                    button("Reset").on_click(|| *count = 0).show(ui);
                });
            });
    })
}

fn main() -> Result<(), plico_desktop::DesktopError> {
    plico_desktop::run_tree_with_services(
        Application::default(),
        plico_desktop::WindowOptions::titled("Local and global counters", 640, 480)
            .min_inner_size(560, 440),
        plico_desktop::DesktopServices::interactive(),
    )
}
