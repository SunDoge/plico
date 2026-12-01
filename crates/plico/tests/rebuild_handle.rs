use plico::{Engine, RebuildHandle, UiContext};
use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

#[test]
fn background_completion_wakes_once_and_invalidates_only_its_enclosing_memos() {
    let mut engine = Engine::default();
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = wakes.clone();
    engine.set_component_wake(Arc::new(move || {
        count.fetch_add(1, Ordering::Relaxed);
    }));
    let handle = RefCell::new(None::<RebuildHandle>);
    let mounted = Cell::new(true);
    let counters = [Cell::new(0), Cell::new(0), Cell::new(0)];
    let build = |cx: &mut UiContext| {
        cx.memo_at(1, (), |_| counters[0].set(counters[0].get() + 1));
        if mounted.get() {
            cx.memo_at(2, (), |cx| {
                counters[1].set(counters[1].get() + 1);
                cx.memo_at(3, (), |cx| {
                    counters[2].set(counters[2].get() + 1);
                    handle.replace(Some(cx.rebuild_handle()));
                });
            });
        }
    };
    engine.frame_declarations(build).unwrap();
    engine.frame_declarations(build).unwrap();
    let previous = handle.borrow().clone().unwrap();
    let worker = previous.clone();
    std::thread::spawn(move || {
        worker.request();
        worker.request();
    })
    .join()
    .unwrap();
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    assert!(engine.poll_component_rebuilds());
    assert!(!engine.poll_component_rebuilds());
    engine.frame_declarations(build).unwrap();
    assert_eq!(counters.each_ref().map(Cell::get), [1, 2, 2]);
    mounted.set(false);
    engine.frame_declarations(build).unwrap();
    previous.request();
    assert_eq!(wakes.load(Ordering::Relaxed), 1);
    mounted.set(true);
    engine.frame_declarations(build).unwrap();
    previous.request();
    assert!(!engine.poll_component_rebuilds());
    handle.borrow().as_ref().unwrap().request();
    assert!(engine.poll_component_rebuilds());
}
