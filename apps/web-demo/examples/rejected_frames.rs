//! Generate structurally valid archives for the browser activation rollback test.
use std::{fs, path::PathBuf};
use web_demo::{
    protocol::{Input, Update},
    render,
};

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("fixture directory"));
    let mut frame = render(Input::default()).unwrap();
    frame.abi += 1;
    fs::write(
        dir.join("protocol"),
        rkyv::to_bytes::<rkyv::rancor::Error>(&frame).unwrap(),
    )
    .unwrap();
    frame.abi -= 1;
    if let Update::Full(nodes) = &mut frame.update {
        nodes.push(nodes[0].clone());
    }
    fs::write(
        dir.join("tree"),
        rkyv::to_bytes::<rkyv::rancor::Error>(&frame).unwrap(),
    )
    .unwrap();
}
