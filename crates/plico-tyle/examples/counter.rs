use plico_tyle::{ScriptView, desktop};

#[derive(Clone, tyle::Tyle)]
struct Counter {
    count: i64,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let view = ScriptView::compile(include_str!("counter.tyl"), Counter { count: 0 })?;
    desktop::run_tree(
        view,
        desktop::WindowOptions::titled("Tyle counter", 360, 180),
    )?;
    Ok(())
}
