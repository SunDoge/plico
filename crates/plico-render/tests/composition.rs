use plico::Color;
use plico_render::{Composition, Frame, FrameOptions, frames, layer, still};
use plico_tree::{Ui, widgets::column};
use std::{cell::RefCell, time::Duration};

fn clip(cx: &mut Ui, frame: Frame) {
    layer()
        .background(Color::Literal(0x0000ff))
        .show(cx, |_| {});
    frame.sequence(cx, 1, 1, |cx, local| {
        assert_eq!((local.index, local.count), (0, 1));
        column()
            .width_full()
            .height_full()
            .background(Color::Literal(0xff0000))
            .show(cx, |_| {});
    });
}

#[test]
fn real_wgpu_composition_layers_follow_the_same_ntsc_rate_as_the_file() {
    let observations = RefCell::new(Vec::new());
    let mut comp = Composition::new(32, 24, 3, |cx, frame| {
        observations
            .borrow_mut()
            .push((frame.index, frame.fps, frame.time(), cx.now()));
        clip(cx, frame);
    })
    .fps(29.97);
    let mut pixels = Vec::new();
    frames(&mut comp, FrameOptions::default(), |_, image| {
        let offset = 4 * (12 * 32 + 16);
        pixels.push(image.rgba()[offset..offset + 4].to_vec());
        Ok(())
    })
    .unwrap();
    assert_eq!(
        pixels,
        [
            vec![0, 0, 255, 255],
            vec![255, 0, 0, 255],
            vec![0, 0, 255, 255]
        ]
    );
    for &(n, rate, time, now) in observations.borrow().iter() {
        assert_eq!(rate, 30000. / 1001.);
        assert_eq!(time, Duration::from_secs_f64(n as f64 * 1001. / 30000.));
        assert_eq!(now, time);
    }
    // A random-access still and a frame from a full pass use the same layer.
    let frame = still(&mut Composition::new(32, 24, 3, clip).fps(0.), 1).unwrap();
    assert_eq!(
        &frame.rgba()[4 * (12 * 32 + 16)..4 * (12 * 32 + 17)],
        pixels[1]
    );
}

#[test]
fn held_composition_returns_the_same_readback_while_still_declaring_each_frame() {
    let mut declarations = Vec::new();
    let mut comp = Composition::new(32, 24, 12, |cx, frame| {
        declarations.push(frame.index);
        let color = if frame.index < 6 {
            Color::Literal(0xff0000)
        } else {
            Color::Literal(0x0000ff)
        };
        column()
            .width(16.)
            .height(16.)
            .background(color)
            .show(cx, |_| {});
    });
    let mut groups: Vec<plico_desktop::CapturedFrame> = Vec::new();
    frames(&mut comp, FrameOptions::default(), |_, image| {
        if groups
            .last()
            .is_none_or(|previous| previous.rgba().as_ptr() != image.rgba().as_ptr())
        {
            groups.push(image);
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(declarations, (0..12).collect::<Vec<_>>());
    assert_eq!(groups.len(), 2);
    assert_ne!(groups[0], groups[1]);
}
