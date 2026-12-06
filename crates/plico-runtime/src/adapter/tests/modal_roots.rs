use super::Adapter;
use plico::prelude::*;

#[test]
#[ignore = "manual CPU benchmark for discovering top-level modals"]
fn profile_root_modal_sync() {
    use std::time::Instant;

    for (count, open) in [(128_usize, true), (2048, false), (2048, true)] {
        let mut engine = plico::Engine::default();
        let mut modal = ModalState::default();
        if open {
            modal.open();
        }
        engine
            .frame_declarations(|cx| {
                dialog_base(cx, &mut modal).children(|cx| {
                    button(cx).text("Dialog action");
                });
                for index in 0..count {
                    column(cx).key(index).end();
                }
            })
            .unwrap();
        let mut adapter = Adapter::default();
        let mut samples = Vec::with_capacity(400);
        for step in 0..440 {
            let start = Instant::now();
            adapter.sync_modal_focus(&engine, adapter.focused());
            if step >= 40 {
                samples.push(start.elapsed());
            }
            assert_eq!(adapter.modal_root().is_some(), open);
        }
        samples.sort_unstable();
        eprintln!(
            "{count} root siblings, modal open {open}: p50 {:?}, p95 {:?}",
            samples[200], samples[380]
        );
    }
}
