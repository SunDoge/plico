use super::*;
use plico_desktop::{HostView, testing::Tester};
use plico_dev::App;

struct View(Library);

impl HostView for View {
    fn show(&mut self, cx: &mut UiContext) {
        self.0.show(cx);
    }

    fn theme(&self) -> Theme {
        self.0.theme()
    }
}

fn near(actual: [f32; 4], expected: [f32; 4]) {
    assert!(
        actual
            .into_iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1.),
        "actual: {actual:?}, expected: {expected:?}"
    );
}

#[test]
fn opening_returning_and_reversing_a_photo_keeps_the_presented_crop() {
    let mut assets = crate::media::samples().unwrap();
    assets.truncate(1);
    let mut driver = Tester::new(
        View(Library::new(assets, false, Design::Stillroom)),
        1280,
        850,
    )
    .unwrap();
    let tile = driver.find("Quiet elevations").unwrap().bounds;
    driver.click("Quiet elevations").unwrap();
    near(driver.find("Toggle immersive zoom").unwrap().bounds, tile);

    driver.advance(Duration::from_millis(85)).unwrap();
    let opened = driver.find("Toggle immersive zoom").unwrap().bounds;
    assert_ne!(opened, tile);
    driver.update_view(|view| view.0.back()).unwrap();
    let first_return = driver.view().0.stillroom.return_frame.unwrap();
    let [x, y, w, h] = first_return.geometry.clip;
    near([x, y + HEADER, x + w, y + HEADER + h], opened);

    driver.advance(Duration::from_millis(60)).unwrap();
    let [x, y, w, h] = driver
        .view()
        .0
        .stillroom
        .return_frame
        .unwrap()
        .geometry
        .clip;
    driver.update_view(|view| view.0.select(1)).unwrap();
    near(
        driver.find("Toggle immersive zoom").unwrap().bounds,
        [x, y + HEADER, x + w, y + HEADER + h],
    );

    driver.settle().unwrap();
    driver.update_view(|view| view.0.back()).unwrap();
    // Observe the last presented crop before the wall takes ownership.
    let mut last = driver.view().0.stillroom.return_frame.unwrap();
    for _ in 0..240 {
        driver.advance(Duration::from_nanos(8_333_333)).unwrap();
        let state = &driver.view().0.stillroom;
        if state.return_photo.is_none() {
            let (_, bounds) = state.matched_tile.unwrap();
            let rest = bounds.cropped(driver.view().0.assets[0].poster_dimensions);
            near(last.geometry.clip, rest.clip);
            near(last.geometry.content, rest.content);
            break;
        }
        last = state.return_frame.unwrap();
    }
    driver.advance(Duration::from_nanos(8_333_333)).unwrap();
    assert!(driver.view().0.stillroom.return_photo.is_none());
    near(driver.find("Quiet elevations").unwrap().bounds, tile);
    driver.settle().unwrap();
    let settled = driver.layout_snapshot();
    driver.advance(Duration::from_millis(32)).unwrap();
    assert!(driver.layout_snapshot() == settled);
}

#[test]
fn reduced_motion_lands_on_the_same_photo_without_travel() {
    let mut assets = crate::media::samples().unwrap();
    assets.truncate(1);
    let mut driver = Tester::new(
        View(Library::new(assets, false, Design::Stillroom)),
        1280,
        850,
    )
    .unwrap();
    driver
        .dispatch_event(plico_renderer::UiEvent::WindowMetrics(
            plico_renderer::WindowMetrics {
                reduced_motion: true,
                ..Default::default()
            },
        ))
        .unwrap();
    let tile = driver.find("Quiet elevations").unwrap().bounds;
    driver.click("Quiet elevations").unwrap();
    let opened = driver.find("Toggle immersive zoom").unwrap().bounds;
    assert_ne!(opened, tile);
    driver.advance(Duration::from_millis(80)).unwrap();
    assert_eq!(driver.find("Toggle immersive zoom").unwrap().bounds, opened);
    driver.update_view(|view| view.0.back()).unwrap();
    assert_eq!(driver.find("Quiet elevations").unwrap().bounds, tile);
    assert!(driver.view().0.stillroom.return_photo.is_none());
}
