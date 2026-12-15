//! CPU frame benchmark following MyGO ui/framecost_bench_test.go (e577a4d7).
//! cargo run --release -p plico-tree --features plico-text/system --example bench_framecost
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
fn main() {
    desktop::run();
}
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn main() {}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
mod desktop {
    use plico_renderer::{
        FrameSource, ImeEvent, Point, PointerButton, PointerEvent, PointerPhase, Scene,
        TextContext, UiEvent,
    };
    use plico_tree::{NodeId, prelude::*};
    use std::time::{Duration, Instant};

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Case {
        Change,
        Same,
        Hover,
        Hit,
        Type,
        Clean,
    }
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Mode {
        Full,
        Clipped,
        Memo,
        Chunked,
        Virtual,
    }

    struct Rows {
        labels: Vec<String>,
        mode: Mode,
        revision: u64,
        query: String,
        fifth: Option<NodeId>,
        button: Option<NodeId>,
        builds: usize,
        declaration: Duration,
    }

    impl Rows {
        #[component]
        fn show_row(&mut self, ui: &mut Ui<'_>, i: usize) {
            row()
                .key(i)
                .clip(self.mode == Mode::Clipped)
                .width_full()
                .gap(8.)
                .padding_y(4.)
                .padding_x(8.)
                .show(ui, |ui| {
                    let label = text(self.labels[i].as_str()).grow(1.).show_id(ui);
                    if i == 5 {
                        self.fifth = Some(label);
                    }
                    let (id, _) = button("Open").show_id(ui);
                    if i == 0 {
                        self.button = Some(id);
                    }
                });
        }

        #[component]
        fn list(&mut self, ui: &mut Ui<'_>) {
            scroll().width_full().height(684.).show(ui, |ui| {
                if self.mode == Mode::Chunked {
                    // Only row 5 changes in this fixture. Keep the other blocks mounted.
                    for start in (0..self.labels.len()).step_by(64) {
                        let end = (start + 64).min(self.labels.len());
                        let version = if (start..end).contains(&5) {
                            self.revision
                        } else {
                            0
                        };
                        ui.keyed(start, |ui| {
                            ui.memo(version, |ui| {
                                column().width_full().show(ui, |ui| {
                                    for i in start..end {
                                        self.show_row(ui, i);
                                    }
                                });
                            });
                        });
                    }
                    return;
                }
                for i in 0..self.labels.len() {
                    self.show_row(ui, i);
                }
            });
        }
    }
    impl TreeView for Rows {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            let start = Instant::now();
            self.builds += 1;
            column().size_full().show(ui, |ui| {
                text_input("Search", &mut self.query)
                    .width_full()
                    .height(36.)
                    .show(ui);
                match self.mode {
                    Mode::Full | Mode::Clipped | Mode::Chunked => self.list(ui),
                    Mode::Memo => ui.memo(self.revision, |ui| self.list(ui)),
                    Mode::Virtual => {
                        each(0..self.labels.len())
                            .item_height(40.)
                            .show(ui, |ui, i| self.show_row(ui, i));
                    }
                }
            });
            self.declaration += start.elapsed();
        }
    }

    fn pointer(phase: PointerPhase, position: Point) -> UiEvent {
        UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: (phase != PointerPhase::Move).then_some(PointerButton::Primary),
            buttons: u32::from(phase == PointerPhase::Down),
            modifiers: Default::default(),
            properties: Default::default(),
        })
    }

    fn bench(n: usize, case: Case, mode: Mode) {
        let mut src = TreeSource::new(Rows {
            labels: (0..n).map(|i| format!("Row {i}")).collect(),
            mode,
            revision: 0,
            query: String::new(),
            fifth: None,
            button: None,
            builds: 0,
            declaration: Duration::ZERO,
        });
        let mut tcx = TextContext::new();
        tcx.set_paragraph_engine(Box::new(plico_text::TextSystem::new().unwrap()));
        let mut scene = Scene::new();
        let mut render = |s: &mut TreeSource<Rows>, t: &mut TextContext| {
            s.render_frame(&mut scene, t, (980, 720), 1.).unwrap()
        };
        let (nodes, _, _) = render(&mut src, &mut tcx);
        if mode != Mode::Virtual {
            assert!(nodes >= n * 3);
        }
        let id = src.view().button.unwrap();
        let rect = src.tree.visible_rect_of(id).unwrap();
        assert!(
            src.tree
                .visible_rect_of(src.view().fifth.unwrap())
                .unwrap()
                .y1
                < 720.
        );
        let over = Point {
            x: rect.x0 + 5.,
            y: rect.y0 + 5.,
        };
        let away = Point {
            x: rect.x0 - 300.,
            y: over.y,
        };
        assert_eq!(src.hit_test(over), Some(id));
        assert_ne!(src.hit_test(away), Some(id));
        if case == Case::Type {
            for phase in [PointerPhase::Down, PointerPhase::Up] {
                src.dispatch(&mut tcx, pointer(phase, Point { x: 20., y: 15. }));
            }
            assert!(src.has_focused_text_input());
        }
        for _ in 0..3 {
            render(&mut src, &mut tcx);
        }
        let mut samples = Vec::with_capacity(120);
        let mut builds = 0;
        for i in 0..120 {
            let v = src.view_mut();
            v.declaration = Duration::ZERO;
            v.builds = 0;
            let start = Instant::now();
            match case {
                Case::Change => src.update(|v| {
                    v.labels[5] = format!("Row 5 ({i})");
                    v.revision += 1;
                }),
                Case::Same => src.request_rebuild(),
                Case::Clean => (),
                Case::Hit => assert_eq!(src.hit_test(std::hint::black_box(over)), Some(id)),
                Case::Hover => {
                    src.dispatch(
                        &mut tcx,
                        pointer(PointerPhase::Move, if i % 2 == 0 { over } else { away }),
                    );
                }
                Case::Type => {
                    if src.view().query.len() > 64 {
                        src.update(|v| v.query.clear());
                    }
                    src.dispatch(&mut tcx, UiEvent::Ime(ImeEvent::Commit("a".into())));
                }
            }
            let (_, _, paint) = render(&mut src, &mut tcx);
            let total = start.elapsed().as_secs_f64() * 1000.;
            let decl = src.view().declaration.as_secs_f64() * 1000.;
            builds += src.view().builds;
            if case == Case::Type {
                assert_eq!(src.view().query.len(), i % 65 + 1);
            }
            samples.push([total, decl, total - decl - paint, paint]);
        }
        assert!(tcx.take_native_paragraph_error().is_none());
        let mean = samples.iter().map(|v| v[0]).sum::<f64>() / 120.;
        let mut quantile = |col: usize, rank: usize| {
            samples.sort_unstable_by(|a, b| a[col].total_cmp(&b[col]));
            samples[rank][col]
        };
        println!(
            "{mode:?},{case:?},{n},{nodes},{:.3},{mean:.5},{:.5},{:.5},{:.5},{:.5},{:.5}",
            builds as f64 / 120.,
            quantile(0, 59),
            quantile(0, 113),
            quantile(1, 59),
            quantile(2, 59),
            quantile(3, 59)
        );
    }
    pub fn run() {
        println!("mode,case,rows,nodes,builds,mean_ms,p50_ms,p95_ms,show_ms,other_ms,paint_ms");
        bench(1000, Case::Change, Mode::Full);
        bench(3000, Case::Hit, Mode::Full);
        bench(10000, Case::Hit, Mode::Full);
        for case in [
            Case::Change,
            Case::Same,
            Case::Hover,
            Case::Type,
            Case::Clean,
        ] {
            bench(3000, case, Mode::Full);
        }
        for case in [Case::Same, Case::Type] {
            bench(3000, case, Mode::Memo);
        }
        bench(3000, Case::Change, Mode::Chunked);
        bench(3000, Case::Change, Mode::Clipped);
        bench(3000, Case::Hover, Mode::Clipped);
        bench(3000, Case::Change, Mode::Virtual);
        for case in [Case::Same, Case::Change, Case::Type] {
            bench(10000, case, Mode::Full);
        }
    }
}
