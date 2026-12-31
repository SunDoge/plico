use super::*;
use std::ptr::{null, null_mut};
use style::Length;

fn px(value: f32) -> Length {
    Length { value, unit: 1 }
}

fn root() -> Node {
    let full = Length { value: 1., unit: 2 };
    Node {
        width: full,
        height: full,
        ..Default::default()
    }
}

#[test]
fn layout_tracks_reparenting_fractional_offsets_and_grid() {
    let mut layout = Layout::new();
    let size = Size {
        width: 203.,
        height: 80.,
    };
    let mut nodes = [
        Node {
            grid_columns: 2,
            gap_x: 2.,
            ..root()
        },
        Node::default(),
        Node::default(),
        Node {
            parent: 2,
            flags: 1,
            x: 1.25,
            y: 5.,
            width: px(7.),
            height: px(9.),
            ..Default::default()
        },
    ];
    layout.compute(&nodes, size, None, null_mut()).unwrap();
    assert_eq!(layout.rects[1].width, 100.5);
    assert_eq!(layout.rects[2].x, 102.5);
    assert_eq!(
        layout.rects[3],
        Rect {
            x: 103.75,
            y: 5.,
            width: 7.,
            height: 9.
        }
    );
    nodes[3].parent = 1;
    layout.compute(&nodes, size, None, null_mut()).unwrap();
    assert_eq!(layout.rects[3].x, 1.25);
    nodes[1].flags = 4;
    layout.compute(&nodes, size, None, null_mut()).unwrap();
    assert_eq!(layout.rects[3], Rect::default());
}

#[derive(Default)]
struct Counter {
    id: u64,
    calls: usize,
    remove_status: i32,
    height: f32,
}

unsafe extern "C" fn measure(
    user: *mut c_void,
    _: u32,
    _: *const Constraints,
    out: *mut Size,
) -> i32 {
    let state = unsafe { &mut *user.cast::<Counter>() };
    state.calls += 1;
    state.remove_status = plico_layout_destroy_v1(state.id);
    unsafe {
        out.write(Size {
            width: 10.,
            height: state.height,
        })
    };
    0
}

#[test]
fn layout_pins_callbacks_and_invalidates_failed_measurements() {
    let mut state = Counter {
        height: 12.,
        ..Default::default()
    };
    assert_eq!(unsafe { plico_layout_create_v1(&mut state.id) }, 0);
    let mut rects = [Rect::default(); 2];
    let run = |state: &mut Counter, revision, out: &mut [Rect]| {
        let nodes = [
            Node {
                direction: 1,
                ..root()
            },
            Node {
                measure_revision: revision,
                ..Default::default()
            },
        ];
        unsafe {
            plico_layout_compute_v1(
                state.id,
                nodes.as_ptr(),
                nodes.len(),
                100.,
                80.,
                Some(measure),
                std::ptr::from_mut(state).cast(),
                out.as_mut_ptr(),
                out.len(),
            )
        }
    };
    assert_eq!(run(&mut state, 1, &mut rects), 0);
    assert_eq!(state.remove_status, 4);
    assert_eq!(rects[1].height, 12.);
    let calls = state.calls;
    assert!(calls > 0);
    state.height = f32::NAN;
    assert_eq!(run(&mut state, 1, &mut rects), 0);
    assert_eq!(state.calls, calls);
    assert_eq!(run(&mut state, 2, &mut rects), 2);
    assert_eq!(rects[1].height, 12.);
    state.height = 24.;
    assert_eq!(run(&mut state, 2, &mut rects), 0);
    assert_eq!(rects[1].height, 24.);
    assert_eq!(plico_layout_destroy_v1(state.id), 0);
    assert_eq!(plico_layout_destroy_v1(state.id), 3);
}

#[test]
fn layout_rejects_invalid_trees_before_publishing_results() {
    let mut id = 0;
    assert_eq!(unsafe { plico_layout_create_v1(&mut id) }, 0);
    let sentinel = Rect {
        width: -1.,
        ..Default::default()
    };
    let mut out = [sentinel; 66];
    let mut nodes = [Node::default(); 66];
    for (i, n) in nodes.iter_mut().enumerate().skip(1) {
        n.parent = (i - 1) as u32;
    }
    let mut run = |data: *const Node, len, cap| unsafe {
        plico_layout_compute_v1(
            id,
            data,
            len,
            127.,
            99.,
            None,
            null_mut(),
            out.as_mut_ptr(),
            cap,
        )
    };
    assert_eq!(run(null(), 1, 1), 1);
    assert_eq!(run(nodes.as_ptr(), 1, 0), 5);
    assert_eq!(run(nodes.as_ptr(), 66, 66), 2);
    nodes[1].parent = 1;
    assert_eq!(run(nodes.as_ptr(), 2, 2), 2);
    nodes[0].width = px(f32::INFINITY);
    assert_eq!(run(nodes.as_ptr(), 1, 1), 2);
    assert_eq!(out, [sentinel; 66]);
    assert_eq!(plico_layout_destroy_v1(id), 0);
}

#[test]
fn handles_and_diagnostics_are_thread_local() {
    use crate::error::plico_last_error;
    use std::ffi::CStr;
    let mut id = 0;
    assert_eq!(unsafe { plico_layout_create_v1(&mut id) }, 0);
    assert_eq!(unsafe { plico_layout_create_v1(null_mut()) }, 1);
    let message = unsafe { CStr::from_ptr(plico_last_error()) }.to_owned();
    std::thread::spawn(move || {
        assert_eq!(plico_layout_destroy_v1(id), 3);
        assert_ne!(
            unsafe { CStr::from_ptr(plico_last_error()) },
            message.as_c_str()
        );
    })
    .join()
    .unwrap();
    assert!(
        unsafe { CStr::from_ptr(plico_last_error()) }
            .to_bytes()
            .starts_with(b"missing")
    );
    assert_eq!(plico_layout_destroy_v1(id), 0);
}
