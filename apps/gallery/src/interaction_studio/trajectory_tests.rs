use std::time::Duration;

use plico_tree::{Size, TreeTester, prelude::*};

use super::Studio;

struct Presentation(Studio);

impl TreeView for Presentation {
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.0.show(ui);
    }
}

#[test]
fn onboarding_moves_then_updates_the_count_and_lands() {
    let mut gallery = TreeTester::with_viewport(
        Presentation(Studio {
            start_on_mount: true,
            presentation: true,
            ..Studio::default()
        }),
        Size::new(540., 540.),
    );
    let ms = Duration::from_millis;
    let trace = gallery.trace_motion(
        &[
            ms(0),
            ms(415),
            ms(465),
            ms(515),
            ms(565),
            ms(615),
            ms(665),
            ms(750),
        ],
        |ui| {
            (
                ui.find("Reset").unwrap().bounds[1],
                ui.find("Completed (3) ⌃").is_some(),
                ui.text_bounds("3 of 5 complete").is_some(),
            )
        },
    );
    let early_distance = trace[1].value.0 - trace[2].value.0;
    let late_distance = trace[4].value.0 - trace[5].value.0;
    assert!(
        early_distance > late_distance && late_distance >= 0.,
        "{trace:?}"
    );
    assert!(!trace[1].value.1);
    assert!(trace[2].value.1);
    assert!(!trace[6].value.2);
    assert!(trace[7].value.2);
    assert_eq!(trace[6].value.0, trace[7].value.0);

    let finale = gallery.trace_motion(&[ms(35_700), ms(35_900), ms(36_300), ms(37_200)], |ui| {
        ui.find("Go to dashboard  →").is_some()
    });
    assert_eq!(
        finale.iter().map(|frame| frame.value).collect::<Vec<_>>(),
        [false, false, false, true]
    );
}
