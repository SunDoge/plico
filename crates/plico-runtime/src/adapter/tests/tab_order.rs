use super::Adapter;
use plico::Engine;
use plico::prelude::*;
use plico_renderer::{FrameSource, TextContext};

struct ModalForm {
    rows: usize,
    dialog: ModalState,
    popup: PopoverState,
}

impl crate::HostView for ModalForm {
    #[component]
    fn show(&mut self, cx: &mut UiContext) {
        column(cx)
            .width(200)
            .height(180)
            .scroll_y(true)
            .children(|cx| {
                for index in 0..self.rows {
                    button(cx).key(index).text("Background");
                }
            });
        let anchor = cx.popover_anchor("nested");
        dialog_base(cx, &mut self.dialog).children(|cx| {
            button_base(cx, "Inside")
                .popover_anchor(anchor)
                .height(26.)
                .children(|cx| {
                    text(cx, "Inside");
                });
            button(cx).text("Continue");
        });
        popover_base(cx, anchor, &mut self.popup).children(|cx| {
            button(cx).text("Popup action");
        });
    }
}

fn modal_form(rows: usize, popup_open: bool) -> crate::Source<ModalForm> {
    let mut dialog = ModalState::default();
    dialog.open();
    let mut popup = PopoverState::default();
    if popup_open {
        popup.open();
    }
    let mut source = crate::Source::new(ModalForm {
        rows,
        dialog,
        popup,
    });
    source.build_frame(&mut TextContext::new(), 420, 360);
    assert!(source.adapter.tab_order.len() >= rows + 2);
    source
}

#[test]
fn prepared_scope_matches_modal_isolation_during_popup_departure() {
    let mut source = modal_form(8, true);
    let popup = source.adapter.passive_popups[0];
    let mut candidate_count = Vec::new();
    for departing in [None, Some(popup)] {
        source.adapter.departing_popup = departing;
        let scope = source.adapter.modal_input_scope(&source.engine).unwrap();
        let mut count = 0;
        for &entity in &source.adapter.tab_order {
            let allows = scope.contains(&source.engine, entity);
            assert_eq!(allows, source.adapter.modal_allows(&source.engine, entity));
            count += usize::from(allows);
        }
        candidate_count.push(count);
    }
    assert_eq!(candidate_count, [3, 2]);
}

#[test]
#[ignore = "manual CPU benchmark for modal tab scopes"]
fn profile_modal_tab_scope() {
    use std::{hint::black_box, time::Instant};

    for rows in [128, 2048] {
        let source = modal_form(rows, false);
        let adapter = &source.adapter;
        let engine = &source.engine;
        let mut samples = [Vec::with_capacity(400), Vec::with_capacity(400)];
        for step in 0..440 {
            for path in [step % 2, 1 - step % 2] {
                let start = Instant::now();
                let order: Vec<_> = if path == 0 {
                    adapter
                        .tab_order
                        .iter()
                        .copied()
                        .filter(|&entity| adapter.modal_allows(engine, entity))
                        .collect()
                } else {
                    let scope = adapter.modal_input_scope(engine).unwrap();
                    adapter
                        .tab_order
                        .iter()
                        .copied()
                        .filter(|&entity| scope.contains(engine, entity))
                        .collect()
                };
                let elapsed = start.elapsed();
                assert_eq!(black_box(order).len(), 2);
                if step >= 40 {
                    samples[path].push(elapsed);
                }
            }
        }
        for (label, times) in ["direct", "prepared"].into_iter().zip(&mut samples) {
            times.sort_unstable();
            eprintln!(
                "{rows} background stops {label}: p50 {:?}, p95 {:?}",
                times[200], times[380]
            );
        }
    }
}

#[test]
fn tab_navigation_wraps_and_respects_reordered_stops() {
    let [first, second, third] = [1, 2, 3].map(plico::Entity::from_raw);
    let engine = Engine::default();
    let mut adapter = Adapter::default();
    adapter.tab_order.extend([first, second, third]);

    for (backwards, target) in [(true, third), (false, first), (false, second)] {
        assert!(adapter.move_sequential_focus(&engine, backwards, None));
        assert_eq!(adapter.focused, Some(target));
    }
    // Rebuilding the order or setting focus externally can change its index.
    adapter.tab_order.swap(0, 1);
    assert!(adapter.move_sequential_focus(&engine, false, None));
    assert_eq!(adapter.focused, Some(first));
    adapter.focused = Some(second);
    assert!(adapter.move_sequential_focus(&engine, true, None));
    assert_eq!(adapter.focused, Some(third));
    adapter.tab_order.clear();
    assert!(!adapter.move_sequential_focus(&engine, false, None));
}

#[test]
#[ignore = "manual CPU benchmark for sequential focus navigation"]
fn profile_tab_navigation() {
    use std::{hint::black_box, time::Instant};

    let engine = Engine::default();
    for count in [8, 128, 2048] {
        let mut adapter = Adapter::default();
        adapter
            .tab_order
            .extend((1..=count).map(plico::Entity::from_raw));
        // Start halfway through the order to account for finding the current stop.
        let mut index = count as usize / 2;
        adapter.focused = Some(adapter.tab_order[index]);
        let mut samples = Vec::with_capacity(400);
        for step in 0..440 {
            let backwards = step % 3 == 0;
            let start = Instant::now();
            assert!(adapter.move_sequential_focus(&engine, backwards, None));
            let elapsed = start.elapsed();
            if step >= 40 {
                samples.push(black_box(elapsed));
            }
            let len = adapter.tab_order.len();
            index = if backwards {
                (index + len - 1) % len
            } else {
                (index + 1) % len
            };
            assert_eq!(adapter.focused, Some(adapter.tab_order[index]));
        }
        samples.sort_unstable();
        eprintln!(
            "{count} stops: p50 {:?}, p95 {:?}",
            samples[200], samples[380]
        );
    }
}
