use plico_script::Runner;

#[path = "../scripts/fixtures.rs"]
mod fixtures;

fn run(name: &str, source: &str) {
    let runner = Runner::new().expect("initialize Rune");
    if let Err(error) = pollster::block_on(runner.run(name, source)) {
        panic!("{error}");
    }
}

#[test]
fn tooltip_and_checkbox() {
    run("tooltip.rn", include_str!("../scripts/tooltip.rn"));
}

#[test]
fn slider_and_text_input() {
    run("controls.rn", include_str!("../scripts/controls.rn"));
}

#[test]
fn radio_and_tabs() {
    run("navigation.rn", include_str!("../scripts/navigation.rn"));
}

#[test]
fn progress_autoplay() {
    run("progress.rn", include_str!("../scripts/progress.rn"));
}
