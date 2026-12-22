use super::State;
#[cfg(any(not(feature = "bench"), not(any(feature = "source", feature = "vm"))))]
use plico_tree::prelude::*;

#[cfg(not(any(feature = "source", feature = "vm")))]
impl TreeView for State {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(12.).gap(4.).show(ui, |ui| {
            if button("Next").show(ui).clicked() {
                self.count += 1;
                ui.request_rebuild();
            }
            for i in 0..self.rows {
                text(format!("Item {i} · {}", self.count)).key(i).show(ui);
            }
        });
    }
}

#[cfg(any(feature = "source", feature = "vm"))]
type View = plico_tyle::ScriptView<State>;
#[cfg(not(any(feature = "source", feature = "vm")))]
type View = State;

fn create(rows: i64) -> View {
    let state = State { rows, count: 0 };
    #[cfg(feature = "source")]
    return View::compile(include_str!("list.tyl"), state).unwrap();
    #[cfg(all(feature = "vm", not(feature = "source")))]
    return View::from_module(
        plico_tyle::load_bytecode(include_bytes!(env!("TYLE_IMAGE"))).unwrap(),
        state,
        Default::default(),
    )
    .unwrap();
    #[cfg(not(any(feature = "source", feature = "vm")))]
    state
}

#[cfg(not(feature = "bench"))]
pub fn main() {
    plico_desktop::run_source(
        TreeSource::new(create(32)),
        plico_desktop::WindowOptions::new()
            .title("List")
            .initial_inner_size(800, 600),
    )
    .unwrap();
}

#[cfg(feature = "bench")]
pub fn main() {
    use plico_tree::TreeTester;
    use std::hint::black_box;
    use std::time::Instant;
    fn report(rows: i64, stage: &str, mut samples: Vec<u128>) {
        samples.sort_unstable();
        println!(
            "{rows},{stage},{},{}",
            samples[samples.len() / 2],
            samples[samples.len() * 95 / 100]
        );
    }
    for rows in [1, 32, 128] {
        let mut init = Vec::new();
        let mut first = Vec::new();
        for i in 0..55 {
            let start = Instant::now();
            let view = black_box(create(black_box(rows)));
            if i >= 5 {
                init.push(start.elapsed().as_nanos());
            }
            let tester = TreeTester::new(view);
            if i >= 5 {
                first.push(start.elapsed().as_nanos());
            }
            assert!(tester.has_text(&format!("Item {} · 0", rows - 1)));
        }
        report(rows, "init", init);
        report(rows, "first", first);
        let mut t = TreeTester::new(create(rows));
        assert!(t.has_text("Item 0 · 0"));
        let mut clicks = Vec::new();
        let mut replay = Vec::new();
        for i in 1..=330 {
            let start = Instant::now();
            t.click_button("Next");
            let click = start.elapsed().as_nanos();
            assert!(t.has_text(&format!("Item {} · {i}", rows - 1)));
            let start = Instant::now();
            t.source.update(|_| {});
            t.frame();
            let rebuild = start.elapsed().as_nanos();
            if i > 30 {
                clicks.push(click);
                replay.push(rebuild);
            }
        }
        report(rows, "click", clicks);
        report(rows, "replay", replay);
    }
}
