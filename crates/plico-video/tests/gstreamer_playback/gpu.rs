use super::*;
use plico_renderer::{GpuContext, PaintContext, TextContext, Widget, WidgetChanges};
use plico_video::GstreamerSurface;
use plico_wgpu::Renderer;

fn options() -> GstreamerOptions {
    GstreamerOptions {
        prefer_nv12: true,
        autoplay: false,
        audio_output: false,
        ..Default::default()
    }
}

fn render(renderer: &mut Renderer, surface: &mut GstreamerSurface, size: [u32; 2]) -> Vec<u8> {
    assert!(surface.poll_async_changes().contains(WidgetChanges::REDRAW));
    let mut text = TextContext::new();
    let mut paint = PaintContext::new(size[0] as f32, size[1] as f32, 1., &mut text);
    surface.paint(&mut paint);
    renderer
        .render_scene(&paint.finish(), size, [0.; 4], true)
        .unwrap()
}

#[test]
#[ignore = "requires a wgpu adapter and GStreamer WebM, VP9 and Opus plugins"]
fn gstreamer_gpu_decodes_and_seeks_nv12_in_the_scene() {
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_bytes(CLIP, options(), move || {
        let _ = wake.try_send(());
    })
    .unwrap();
    let mut surface = player.surface();
    surface.set_gpu_context(Some(GpuContext::new(
        "wgpu",
        renderer.external_gpu_context(),
    )));
    let start = wait_for(&player, &wakes, |s| {
        s.state == Paused && s.seekable && (s.nv12_frame.is_some() || s.frame.is_some())
    });
    let frame = start.nv12_frame.expect("opaque WebM should produce NV12");
    assert!(start.frame.is_none());
    assert_eq!(frame.dimensions(), [64, 48]);
    let (y, uv) = frame.planes();
    assert_eq!([y.len(), uv.len()], [64 * 48, 64 * 24]);
    let red = render(&mut renderer, &mut surface, frame.dimensions());
    assert!(
        red[0] > 210 && red[1] < 45 && red[2] < 45,
        "{:?}",
        &red[..4]
    );

    player.seek(Duration::from_millis(1150));
    wait_for(&player, &wakes, |s| {
        s.state == Paused
            && s.nv12_frame
                .as_ref()
                .and_then(|f| f.timestamp)
                .is_some_and(|time| time >= Duration::from_secs(1))
    });
    let blue = render(&mut renderer, &mut surface, frame.dimensions());
    assert!(
        blue[0] < 45 && blue[1] < 45 && blue[2] > 210,
        "{:?}",
        &blue[..4]
    );
    player.close();
}

#[test]
#[ignore = "requires a wgpu adapter, FFmpeg and GStreamer QuickTime/QuickTime Animation plugins"]
fn gstreamer_gpu_preserves_alpha_via_rgba_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("rgba.raw");
    let clip = dir.path().join("alpha.mov");
    std::fs::write(&input, [220, 30, 40, 128].repeat(4 * 4 * 3)).unwrap();
    let encoded = std::process::Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            "4x4",
            "-framerate",
            "2",
            "-i",
        ])
        .arg(&input)
        .args(["-pix_fmt", "argb", "-c:v", "qtrle"])
        .arg(&clip)
        .output()
        .unwrap();
    assert!(
        encoded.status.success(),
        "{}",
        String::from_utf8_lossy(&encoded.stderr)
    );
    let mut renderer = pollster::block_on(Renderer::new()).unwrap();
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_path(clip, options(), move || {
        let _ = wake.try_send(());
    })
    .unwrap();
    let mut surface = player.surface();
    surface.set_gpu_context(Some(GpuContext::new(
        "wgpu",
        renderer.external_gpu_context(),
    )));
    let snapshot = wait_for(&player, &wakes, |s| {
        s.state == Paused && (s.frame.is_some() || s.nv12_frame.is_some())
    });
    assert!(snapshot.nv12_frame.is_none());
    let frame = snapshot.frame.unwrap();
    assert_eq!(frame.image.dimensions(), [4, 4]);
    assert_eq!(&frame.image.pixels()[..4], &[220, 30, 40, 128]);
    let actual = render(&mut renderer, &mut surface, [4, 4]);
    assert_eq!(&actual[..4], &[110, 15, 20, 128]);
    player.close();
}
