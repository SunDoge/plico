//! Pointer choreography for the presentation. Interactive scenes use host input.
use plico::drawing::{BezPath, Drawing};
use plico_tree::prelude::*;

use super::beat;

const POINTER_MARKS: [([f32; 2], [f32; 2]); 17] = [
    ([153., -173.], [154., -50.]),
    ([125., 192.], [-112., 15.]),
    ([166., -128.], [157., -47.]),
    ([-172., -64.], [160., -97.]),
    ([-30., -60.], [127., -60.]),
    ([96., 113.], [101., 138.]),
    ([-143., -35.], [123., 116.]),
    ([-108., 67.], [124., 72.]),
    ([151., -66.], [167., 78.]),
    ([-120., 22.], [22., 25.]),
    ([-134., -63.], [79., -63.]),
    ([164., -37.], [104., -5.]),
    ([-115., -55.], [-65., -23.]),
    ([120., 209.], [139., 211.]),
    ([162., -72.], [165., -27.]),
    ([-76., -104.], [45., 67.]),
    ([-148., -66.], [153., 46.]),
];

pub(super) fn pointer(ui: &mut Ui<'_>, scene: usize, elapsed: f32) {
    if scene == 0 {
        let [width, height] = ui.viewport_size();
        let (x, y) = if elapsed < 10. {
            let handoff = beat(elapsed, 0.36, 0.15) - beat(elapsed, 0.54, 0.23);
            let finish = beat(elapsed, 1.71, 0.15) - beat(elapsed, 1.85, 0.19);
            (420. + 2. * finish, 151. + 14. * handoff - 10. * finish)
        } else {
            let time = elapsed - 10.;
            let leave = beat(time, 0.69, 0.55);
            let dashboard = beat(time, 1.89, 0.39);
            (
                414. - 40. * leave + 2. * dashboard,
                152. + 7. * leave - 9. * dashboard,
            )
        };
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    if scene == 1 {
        let [width, height] = ui.viewport_size();
        if elapsed >= 4. {
            let p = elapsed - 4.;
            if p < 0.45 {
                let release = beat(p, 0.035, 0.19);
                at(
                    ui,
                    (width * (0.259 + 0.024 * release)).into(),
                    height * (0.725 + 0.027 * release),
                );
            }
        } else {
            at(ui, (width * 0.66).into(), height * 0.97);
        }
        return;
    }
    if scene == 2 {
        let [width, height] = ui.viewport_size();
        let toward_copy = beat(elapsed, 0.26, 0.57);
        let away = beat(elapsed, 1.06, 0.44);
        let x = (88. + 367. * toward_copy - 319. * away) * (width / 540.);
        let y = (216. + 29. * away) * (height / 540.);
        at(ui, x.into(), y);
        return;
    }
    if scene == 4 {
        let [width, height] = ui.viewport_size();
        let x = 140. + 184. * beat(elapsed, 0.03, 0.30) + 96. * beat(elapsed, 1.12, 0.42);
        at(ui, (x * width / 540.).into(), height * (218. / 540.));
        return;
    }
    if scene == 5 {
        let [width, height] = ui.viewport_size();
        let change = beat(elapsed, 0.98, 0.16);
        let choose = beat(elapsed, 1.40, 0.57);
        let x = width * 0.5 + 86. + 102. * change - 160. * choose;
        let y = height * 0.5 + 89. - 34. * change - 110. * choose;
        at(ui, x.into(), y);
        return;
    }
    if scene == 8 {
        let [width, height] = ui.viewport_size();
        let plan = beat(elapsed, 0.02, 0.32);
        let refunds = beat(elapsed, 0.42, 0.28);
        let answer = beat(elapsed, 0.99, 0.40);
        let cancel = beat(elapsed, 1.34, 0.27);
        let export = beat(elapsed, 1.65, 0.25);
        let x = 360. + 8. * plan + 61. * refunds - 55. * answer + 49. * cancel - 22. * export;
        let y = 298. + 18. * plan + 81. * refunds - 16. * answer + 61. * cancel + 16. * export;
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    if scene == 9 {
        let [width, height] = ui.viewport_size();
        let choose = beat(elapsed, 0.25, 0.39);
        let review = beat(elapsed, 0.90, 0.23);
        let submit = beat(elapsed, 1.25, 0.30);
        let release = beat(elapsed, 1.68, 0.18);
        let x = 146. + 124. * choose + 30. * review + 24. * submit - 24. * release;
        let y = 260. + 65. * review + 126. * submit + 18. * release;
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    if scene == 11 {
        let [width, height] = ui.viewport_size();
        let undo = beat(elapsed, 0.77, 0.43);
        let x = width * (0.78 - 0.066 * undo);
        let y = height * (122. / 540.) + 29. + 45. * undo;
        at(ui, x.into(), y);
        return;
    }
    if scene == 10 {
        let [width, height] = ui.viewport_size();
        let second = beat(elapsed, 0.45, 0.21);
        let third = beat(elapsed, 0.92, 0.17);
        let release = beat(elapsed, 1.71, 0.13);
        let x = 300. + 46. * second + 46. * third + 10. * release;
        let y = height * 0.27 + 22. + 2. * release;
        at(ui, (width * (x / 540.)).into(), y);
        return;
    }
    if scene == 12 {
        let [width, height] = ui.viewport_size();
        let trail = beat(elapsed, 0.36, 0.30);
        let choose = beat(elapsed, 1.29, 0.21);
        let descend = beat(elapsed, 1.68, 0.35);
        let x = 198. - 15. * trail + 59. * choose - 16. * descend;
        let y = 225. - 62. * trail + 44. * choose + 43. * descend;
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    if scene == 13 {
        let [width, height] = ui.viewport_size();
        at(ui, (width * (506. / 540.)).into(), height * (402. / 540.));
        return;
    }
    if scene == 14 {
        let [width, height] = ui.viewport_size();
        let copy = beat(elapsed, 0.02, 0.18);
        let done = beat(elapsed, 0.27, 0.23);
        let leave = beat(elapsed, 1.09, 0.39);
        let x = 442. + 10. * copy + 7. * done - 86. * leave;
        let y = 225. + 31. * copy + 43. * done + 69. * leave;
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    if scene == 15 {
        let [width, height] = ui.viewport_size();
        let t = beat(elapsed, 0.36, 0.36);
        at(
            ui,
            ((310. - 43. * t) * width / 540.).into(),
            (284. + 39. * t) * height / 540.,
        );
        return;
    }
    if scene == 16 {
        let [width, height] = ui.viewport_size();
        let review = beat(elapsed, 0.08, 0.34);
        let reflow = beat(elapsed, 1.16, 0.31);
        let facts = beat(elapsed, 1.49, 0.24);
        let x = 86. + 47. * review + 178. * reflow + 150. * facts;
        let y = 203. + 7. * review + 62. * reflow + 85. * facts;
        at(ui, (x * width / 540.).into(), y * height / 540.);
        return;
    }
    let ([sx, sy], [ex, ey]) = POINTER_MARKS[scene];
    let t = beat(elapsed, 0.08, 0.82);
    let position = ui.viewport_size();
    let x = (position[0] * 0.5 + sx + (ex - sx) * t).clamp(2., (position[0] - 15.).max(2.));
    let y = (position[1] * 0.5 + sy + (ey - sy) * t).clamp(2., (position[1] - 18.).max(2.));
    at(ui, x.into(), y);
}

pub(super) fn at(ui: &mut Ui<'_>, x: Length, y: f32) {
    canvas((), paint).absolute(x, y).size(12., 15.).show(ui);
}

fn paint(_: &(), _: CanvasFrame, drawing: &mut Drawing) -> bool {
    let mut arrow = BezPath::new();
    arrow.move_to((1., 1.));
    arrow.line_to((9.8, 8.1));
    arrow.line_to((6., 8.4));
    arrow.line_to((7.7, 12.1));
    arrow.line_to((5.6, 13.1));
    arrow.line_to((3.9, 9.3));
    arrow.line_to((1., 11.5));
    arrow.close_path();
    drawing.fill(arrow.clone(), Color::Literal(0x222221));
    drawing.stroke(arrow, Color::Literal(0xfafaf8), 0.9);
    false
}
