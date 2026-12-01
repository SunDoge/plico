use gallery::{Gallery, component_preview::ComponentPreview};
use plico_script::script_fixture;

#[script_fixture("tooltip")]
fn tooltip() -> Gallery {
    preview("tooltip--sakuga-speech")
}

#[script_fixture("checkbox")]
fn checkbox() -> Gallery {
    preview("checkbox--sakuga-slash")
}

#[script_fixture("slider")]
fn slider() -> Gallery {
    preview("slider--sakuga-speed")
}

#[script_fixture("input")]
fn input() -> Gallery {
    preview("text-input--sakuga-dust")
}

#[script_fixture("radio")]
fn radio() -> Gallery {
    preview("radio--sakuga-pop")
}

#[script_fixture("tabs")]
fn tabs() -> Gallery {
    preview("tabs--sakuga-streak")
}

#[script_fixture("progress")]
fn progress() -> Gallery {
    preview("progress--sakuga-storm")
}

fn preview(slug: &str) -> Gallery {
    Gallery {
        component_preview: Some(ComponentPreview::from_slug(slug).expect("Gallery preview slug")),
        ..Default::default()
    }
}
