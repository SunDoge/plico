use gallery::{Gallery, Page};
use plico::Router;
use plico_desktop::testing::Tester;
use plico_renderer::style::MotionTransform;
use plico_renderer::{SemanticRole, SemanticToggleState};
use std::time::Duration;

#[test]
fn motion_wall_runs_concurrent_tracks_and_can_switch_to_manual_controls() {
    let app = Gallery {
        router: Router::new(Page::MotionWall),
        sidebar_collapsed: true,
        ..Default::default()
    };
    let mut tester = Tester::new(app, 1440, 1080).unwrap();
    assert!(tester.has_text("Canyon"));
    let level = |tester: &Tester<Gallery>| {
        tester
            .get_by_role(SemanticRole::Slider, "Output level")
            .unwrap()
            .numeric_value
    };
    assert_eq!(level(&tester), Some(66.));
    let check = |tester: &Tester<Gallery>| {
        tester
            .get_by_role(SemanticRole::CheckBox, "Check contrast")
            .unwrap()
            .states
            .checked
    };
    assert_eq!(check(&tester), Some(SemanticToggleState::On));

    tester.advance(Duration::from_millis(1710)).unwrap();
    assert!(tester.has_text("Canyon"));
    assert_eq!(level(&tester), Some(86.));
    tester.advance(Duration::from_millis(150)).unwrap();
    assert!(tester.has_text("Mira Chen"));
    tester.advance(Duration::from_millis(1860)).unwrap();
    assert!(tester.has_text("Alpine"));
    assert!(tester.has_text("Access verified"));

    tester.click("Play animations").unwrap();
    assert_eq!(check(&tester), Some(SemanticToggleState::Off));
    tester.click("Builds").unwrap();
    tester.advance(Duration::from_millis(300)).unwrap();
    tester.click("Free 3.8 GB").unwrap();
    tester.advance(Duration::from_millis(1450)).unwrap();
    assert!(tester.has_text("70.4"));
    tester.click("Check contrast").unwrap();
    tester.click("Add seat").unwrap();
    tester.click("Next photo ›").unwrap();
    tester.advance(Duration::from_millis(4500)).unwrap();
    assert_eq!(check(&tester), Some(SemanticToggleState::On));
    assert!(tester.has_text("4"));
    assert!(tester.has_text("Alpine"));
    assert!(!tester.has_text("Access verified"));
    let [left, top, right, bottom] = tester.find("Hold to publish").unwrap().bounds;
    let (x, y) = (
        f64::from((left + right) * 0.5),
        f64::from((top + bottom) * 0.5),
    );
    tester.press_at(x, y).unwrap();
    tester.advance(Duration::from_millis(400)).unwrap();
    tester.release_at(x, y).unwrap();
    assert!(!tester.has_text("Published ✓"));
    tester.press_at(x, y).unwrap();
    tester.advance(Duration::from_millis(850)).unwrap();
    tester.release_at(x, y).unwrap();
    assert!(tester.has_text("Published ✓"));
}

#[test]
fn motion_wall_rolls_prices_from_a_fixed_text_origin_at_120_hz() {
    let mut tester = Tester::new(
        Gallery {
            router: Router::new(Page::MotionWall),
            sidebar_collapsed: true,
            ..Default::default()
        },
        1440,
        1080,
    )
    .unwrap();
    tester.click("Play animations").unwrap();
    tester.click("Yearly").unwrap();
    let mut samples = Vec::new();
    for _ in 0..30 {
        tester.advance(Duration::from_nanos(8_333_333)).unwrap();
        let price = tester
            .placed_nodes()
            .iter()
            .find(|node| node.paint.text.as_deref() == Some("$24"))
            .unwrap();
        let y = price
            .paint
            .runtime_transform
            .map_or(0., |transform| transform[5]);
        if y != 0. {
            assert_eq!(
                price.paint.motion_transform,
                MotionTransform::RestingTranslation([0.; 2])
            );
        }
        samples.push((price.rect, y));
    }
    assert!(samples.windows(2).all(|pair| pair[0].0 == pair[1].0));
    assert!(samples.windows(2).any(|pair| {
        let travel = (pair[1].1 - pair[0].1).abs();
        travel > 0. && travel < 1.
    }));
}
