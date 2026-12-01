use plico::{Color, UiContext, prelude::column};
use plico_render::{Composition, Frame, FrameOptions, frames, layer, still};
use std::{cell::RefCell, time::Duration};

fn clip(cx: &mut UiContext, frame: Frame) {
    layer(cx)
        .background(Color::Literal(0x0000ff))
        .children(|_| {});
    frame.sequence(cx, 1, 1, |cx, local| {
        assert_eq!((local.index, local.count), (0, 1));
        column(cx)
            .width_percent(100.)
            .height_percent(100.)
            .background(Color::Literal(0xff0000))
            .children(|_| {});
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
