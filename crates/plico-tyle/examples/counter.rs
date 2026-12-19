use plico_tree::prelude::*;
use plico_tyle::{ScriptView, desktop};

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let view = ScriptView::compile(include_str!("counter.tyl"), Counter { count: 0 })?;
    desktop::run_source(
        TreeSource::new(view),
        desktop::WindowOptions::new()
            .title("Tyle counter")
            .initial_inner_size(360, 180),
    )?;
    Ok(())
}
