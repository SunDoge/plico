#[cfg_attr(any(feature = "source", feature = "vm"), derive(tyle::Tyle))]
#[derive(Clone)]
struct State {
    rows: i64,
    count: i64,
}

#[cfg(feature = "pack")]
fn main() {
    let module = plico_tyle::NativeComponents::default()
        .compile_module::<State>(include_str!("list.tyl"))
        .unwrap();
    std::fs::write(
        std::env::var("TYLE_IMAGE").unwrap(),
        module.to_bytecode().unwrap(),
    )
    .unwrap();
}

#[cfg(not(feature = "pack"))]
mod run;
#[cfg(not(feature = "pack"))]
fn main() {
    run::main();
}
