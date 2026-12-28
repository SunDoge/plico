use gallery::{Page, retained_gallery::RetainedGallery};
use plico::VirtualClock;
use plico_renderer::{Scene, TextContext, testing::draw_frame};
use plico_tree::TreeSource;
use std::{hint::black_box, time::Instant};
fn main() {
    for (name, page) in [
        ("workspace", Page::Workspace),
        ("controls", Page::Controls),
        ("layout", Page::Layout),
        ("data-table", Page::DataTable),
        ("tree", Page::TreeView),
        ("motion", Page::Motion),
    ] {
        let mut gallery = RetainedGallery::default();
        gallery.shell.navigation.go(page);
        let mut source = TreeSource::with_clock(gallery, VirtualClock::default());
        let mut text = TextContext::new();
        let mut scene = Scene::new();
        for _ in 0..100 {
            source.request_rebuild();
            black_box(draw_frame(
                &mut source,
                &mut scene,
                &mut text,
                (1120, 820),
                1.,
            ));
        }
        let mut elapsed = Vec::new();
        let mut builds = Vec::new();
        let mut checksum = 0;
        for _ in 0..3000 {
            source.request_rebuild();
            let start = Instant::now();
            let (count, build_ms, _) =
                draw_frame(&mut source, &mut scene, &mut text, (1120, 820), 1.);
            elapsed.push(start.elapsed().as_secs_f64() * 1e6);
            builds.push(build_ms * 1000.);
            checksum += black_box(count);
        }
        elapsed.sort_by(f64::total_cmp);
        builds.sort_by(f64::total_cmp);
        println!(
            "{name},{:.3},{:.3},{:.3},{checksum}",
            elapsed[1500], elapsed[2850], builds[1500]
        );
    }
}
