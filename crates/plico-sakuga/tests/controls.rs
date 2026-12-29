use plico_sakuga as sakuga;
use plico_tree::{TreeTester, prelude::*, testing::TestState};

#[test]
fn independent_controls_use_the_callers_data_and_fit_in_a_row() {
    let view = TestState::new((false, true, 0), |(left, right, actions), ui| {
        row().gap(8.).show(ui, |ui| {
            if sakuga::slash_checkbox("原图", left).show(ui) {
                *actions += 1;
            }
            sakuga::slash_checkbox("译文", right).show(ui);
            if sakuga::impact_button("导出", !*left).show(ui) {
                *actions += 10;
            }
        });
    });
    let mut ui = TreeTester::with_viewport(view, (600., 160.));
    let a = ui.expect("原图").bounds;
    let b = ui.expect("译文").bounds;
    assert_eq!(b[0] - a[2], 8.);
    let [x, y, right, bottom] = ui.expect("导出").bounds;
    ui.click_point((x + right) / 2., (y + bottom) / 2.);
    assert_eq!(ui.view().model, (false, true, 0));
    ui.click("原图");
    ui.click("译文");
    ui.click("导出");
    assert_eq!(ui.view().model, (true, false, 11));
    assert!(ui.settle_for(150, Duration::from_millis(16)));
}

#[test]
fn selection_handles_an_empty_list_and_external_changes() {
    let view = TestState::new((0usize, 0usize), |(len, selected), ui| {
        let labels = ["一", "二", "三", "四", "五"];
        sakuga::streak_tabs("章节", &labels[..*len], selected).show(ui);
    });
    let mut ui = TreeTester::with_viewport(view, (480., 140.));
    ui.set_model((5, 4));
    assert_eq!(ui.expect("五").states.selected, Some(true));
    ui.click("一");
    assert_eq!(ui.view().model, (5, 0));
    ui.set_model((5, 3));
    assert!(ui.settle_for(120, Duration::from_millis(16)));
    assert_eq!(ui.expect("四").states.selected, Some(true));
}

#[test]
fn custom_trigger_preserves_its_action_and_content() {
    let view = TestState::new(0, |clicks, ui| {
        let trigger = button_base("下一页").size(36., 36.);
        if sakuga::speech_tooltip_for(trigger, 36., "翻页", |ui| {
            text(">").show(ui);
        })
        .show(ui)
        {
            *clicks += 1;
        }
    });
    let mut ui = TreeTester::new(view);
    assert!(ui.has_text(">"));
    ui.click("下一页");
    assert_eq!(ui.view().model, 1);
}
