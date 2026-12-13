use super::*;
use parley::InlineBoxKind;

fn objects(count: usize) -> Vec<PositionedInlineBox> {
    (0..count)
        .map(|index| PositionedInlineBox {
            // Unequal heights and reversed positions within each row.
            x: (index % 5) as f32 * 30.,
            y: (index / 5) as f32 * 28.5 + (4 - index % 5) as f32 * 2.25,
            width: 24.,
            height: 13. + (index % 11) as f32 * 3.25,
            baseline: None,
            id: index as u64,
            kind: InlineBoxKind::InFlow,
        })
        .collect()
}

fn visible(object: &PositionedInlineBox, origin: f64, height: f64) -> bool {
    let y = origin + f64::from(object.y);
    y + f64::from(object.height) >= 0. && y <= height
}

#[test]
fn candidates_match_full_scan_in_paint_order() {
    for count in [0, 1, 32, 33, 395] {
        let mut objects = objects(count);
        if count > 100 {
            objects[32].height = 299.;
            objects[64].y = 21.25;
            objects[100].y = -20.25;
        }
        let windows = AttachmentWindows::new(&objects);
        for step in -32..1200 {
            let origin = -f64::from(step) * 2.125;
            for height in [0., 1.125, 112.5] {
                let visible_ids = |boxes: &[PositionedInlineBox]| {
                    boxes
                        .iter()
                        .filter(|object| visible(object, origin, height))
                        .map(|object| object.id)
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    visible_ids(windows.candidates(&objects, origin, 0., height)),
                    visible_ids(&objects),
                    "count {count}, origin {origin}, height {height}"
                );
            }
        }
    }
}

#[test]
fn dense_attachment_windows_match_a_full_scan() {
    let objects = objects(32_768);
    let windows = AttachmentWindows::new(&objects);
    for step in [0, 1, 127, 301, 599] {
        let origin = -201.375 - f64::from(step) * 293.375;
        let count = |candidates: &[PositionedInlineBox]| {
            candidates
                .iter()
                .filter(|object| visible(object, origin, 240.))
                .count()
        };
        let expected = count(&objects);
        assert!(expected > 0);
        assert_eq!(
            count(windows.candidates(&objects, origin, 0., 240.)),
            expected
        );
    }
}
