//! Shared navigation shell for the generated pricing pages.
#[cfg_attr(any(feature = "pack", feature = "vm"), derive(tyle::Tyle))]
#[derive(Clone)]
struct State {
    page: i64,
    units: i64,
    total: i64,
}

#[cfg(feature = "pack")]
fn main() {
    for path in std::env::args_os().skip(1).map(std::path::PathBuf::from) {
        let src = std::fs::read_to_string(&path).unwrap();
        let module = plico_tyle::NativeComponents::default()
            .compile_module::<State>(&src)
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        std::fs::write(path.with_extension("tyb"), module.to_bytecode().unwrap()).unwrap();
    }
}

#[cfg(not(feature = "pack"))]
mod pages {
    use super::State;
    use plico_tree::prelude::*;
    include!(env!("GROWTH_PAGES"));

    #[cfg(feature = "vm")]
    type Page = plico_tyle::ScriptView<State>;
    #[cfg(not(feature = "vm"))]
    type Page = State;

    pub struct App {
        index: usize,
        current: Page,
    }

    impl App {
        pub fn new(index: usize) -> Self {
            let state = State {
                page: index as i64,
                units: 1,
                total: 0,
            };
            #[cfg(feature = "vm")]
            let current = Page::from_module(
                plico_tyle::load_bytecode(IMAGES[index / CHUNK]).unwrap(),
                state,
                Default::default(),
            )
            .unwrap();
            #[cfg(not(feature = "vm"))]
            let current = state;
            Self { index, current }
        }
    }

    impl TreeView for App {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            column().padding(16.).gap(10.).show(ui, |ui| {
                if button("Next plan").show(ui).clicked() {
                    *self = Self::new((self.index + 1) % COUNT);
                    ui.request_rebuild();
                }
                ui.keyed(self.index, |ui| {
                    #[cfg(feature = "vm")]
                    self.current.show(ui);
                    #[cfg(not(feature = "vm"))]
                    render(&mut self.current, ui);
                });
            });
        }
    }

    #[cfg(feature = "bench")]
    pub fn verify() {
        let mut ui = plico_tree::TreeTester::new(App::new(0));
        for i in 0..COUNT {
            assert_eq!(ui.view().index, i);
            assert!(ui.has_text(&format!("Plan {i}")));
            for action in ["Add", "Add", "Add", "Reset"] {
                ui.click_button(action);
                #[cfg(feature = "vm")]
                let state = ui.view().current.state();
                #[cfg(not(feature = "vm"))]
                let state = &ui.view().current;
                assert!(ui.has_text(&format!("Total {}", state.total)));
                println!("{i},{},{}", state.units, state.total);
            }
            ui.click_button("Next plan");
        }
        assert_eq!(ui.view().index, 0);
    }
}

#[cfg(all(not(feature = "pack"), feature = "bench"))]
fn main() {
    pages::verify();
}

#[cfg(not(any(feature = "pack", feature = "bench")))]
fn main() {
    plico_desktop::run_source(
        plico_tree::TreeSource::new(pages::App::new(0)),
        plico_desktop::WindowOptions::new()
            .title("Plans")
            .initial_inner_size(800, 600),
    )
    .unwrap();
}
