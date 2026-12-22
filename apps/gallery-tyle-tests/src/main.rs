//! Headless interaction tests. Load the scripts at runtime so edits need no relink.
mod controls;

use controls::*;
use std::{error::Error, path::Path};
use tyle::{
    Host, Module, Value, Vm,
    vm::{Frame, Slot},
};

// One allowlist drives both the checked SDK and each fresh VM's grants.
macro_rules! imports {
    ($($name:ident),+ $(,)?) => {
        fn sdk() -> Result<String, tyle::BindError> {
            Host::new().exports(tyle::exports![$($name => 100),+]).sdk()
        }

        fn install(module: &Module, vm: &mut Vm<'_, '_>) -> Result<(), tyle::Trap> {
            $($name::grant(module, &mut vm.runtime, 100)?;)+
            vm.runtime.link(module)
        }
    };
}

imports!(
    mount_slider,
    mount_switch,
    inspect,
    click_at,
    drag,
    key,
    set_value
);

fn main() -> Result<(), Box<dyn Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let mut paths = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|file| file.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.retain(|path| path.extension().is_some_and(|ext| ext == "tyl"));
    paths.sort();
    if paths.is_empty() {
        return Err("no Tyle test files discovered".into());
    }
    let declarations = sdk()?;
    let mut failures = 0;
    for path in paths {
        failures += run(&path, &declarations)?;
    }
    if failures != 0 {
        return Err(format!("{failures} failed Tyle tests").into());
    }
    Ok(())
}

fn run(path: &Path, declarations: &str) -> Result<usize, Box<dyn Error>> {
    println!("{}", path.display());
    let source = std::fs::read_to_string(path)?;
    let (module, names) =
        Module::compile_with_tests(format!("{source}\n{declarations}")).map_err(|err| {
            format!(
                "{}:{}: {err}",
                path.display(),
                source.as_bytes()[..err.span.start.min(source.len())]
                    .iter()
                    .filter(|&&c| c == b'\n')
                    .count()
                    + 1
            )
        })?;
    if names.is_empty() {
        return Err("no Tyle tests discovered".into());
    }
    let mut failures = 0;
    for name in names {
        reset();
        let mut slots =
            vec![Slot::default(); module.slots_for_depth(64).ok_or(tyle::Trap::SlotLimit)?];
        let mut frames = [Frame::default(); 64];
        let mut vm = Vm::new(&module, &mut slots, &mut frames);
        install(&module, &mut vm)?;
        match vm.call(&name, &[], 1_000_000) {
            Ok(Value::Bool(true)) => println!("PASS {name}"),
            result => {
                failures += 1;
                eprintln!("FAIL {name} on {:?}: {result:?}", current_fixture());
            }
        }
    }
    Ok(failures)
}
