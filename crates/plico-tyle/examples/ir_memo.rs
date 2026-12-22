//! Small compiler experiment: infer a memo key for a generated read-only label.
//! Run with cargo run --release -p plico-tyle --example ir_memo
use plico_tree::{Size, TreeTester, prelude::*};
use plico_tyle::{NativeComponents, ScriptPanel};
use std::time::Instant;
use tyle::{
    Module,
    vm::ir::{Library, Native, Op, Type},
};

#[derive(Clone, tyle::Tyle)]
struct Snapshot {
    tick: i64,
    scale: i64,
}

const TOTAL: &str = r#"
fn total(state: Snapshot) -> i64 {
    let mut sum = 0;
    let mut i = 0;
    while i < 2048 {
        sum = sum + (i * state.scale) % 97;
        i = i + 1;
    }
    return sum;
}
"#;

// Only scalar arithmetic/control flow and one direct i64 input qualify.
// Reject aliases of the snapshot, other dependencies and every unknown effect.
fn dependency(module: &Module) -> Option<&str> {
    let f = module.functions().iter().find(|f| &*f.name == "total")?;
    if f.params != 1
        || f.result != Type::I64
        || f.regs[0] != module.registry().lookup("Snapshot")?
    {
        return None;
    }
    if !f.regs[1..]
        .iter()
        .all(|t| matches!(t, Type::I64 | Type::Bool))
    {
        return None;
    }
    let mut field = None;
    for ins in &f.code {
        match &ins.op {
            Op::Read(_, 0, 0, index) => {
                if field
                    .replace(*index)
                    .is_some_and(|previous| previous != *index)
                {
                    return None;
                }
            }
            Op::Native(_, Native::Library(Library::Rem), _)
            | Op::Const(..)
            | Op::Move(..)
            | Op::Binary(..)
            | Op::Neg(..)
            | Op::Jump(..)
            | Op::JumpIfFalse(..)
            | Op::Return(_) => {}
            _ => return None,
        }
    }
    let (name, ty) = module
        .registry()
        .variant(f.regs[0], 0)?
        .fields
        .get(field?)?;
    (*ty == Type::I64).then_some(name)
}

fn compile(calculation: &str, optimize: bool) -> (Module, Option<String>) {
    let components = NativeComponents::default();
    let build = |label: &str| {
        let source = format!(
            r#"{calculation}
pub fn view(state: Snapshot) -> void {{
    column().show() {{
        text("Frame ${{state.tick}}").show();
        {label}
    }}
}}
"#
        );
        components.compile_module::<Snapshot>(&source).unwrap()
    };
    let label = r#"text("Total ${total(state)}").show();"#;
    let plain = build(label);
    if optimize && let Some(field) = dependency(&plain) {
        return (
            build(&format!("memo(state.{field}) {{ {label} }}")),
            Some(field.into()),
        );
    }
    (plain, None)
}

struct View(ScriptPanel<Snapshot>);
impl TreeView for View {
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        self.0.component().show(ui);
    }
}

fn run(module: Module, period: i64, count: i64, times: &mut Vec<u128>) {
    let initial = Snapshot { tick: 0, scale: 1 };
    let panel = ScriptPanel::from_module(module, initial, NativeComponents::default()).unwrap();
    let mut t = TreeTester::with_viewport(View(panel), Size::new(480., 320.));

    for tick in 1..=660 {
        let scale = 1 + (tick / period) % 11;
        let start = Instant::now();
        t.source
            .update(|v| v.0.set_snapshot(Snapshot { tick, scale }).unwrap());
        t.frame();
        if tick > 60 {
            times.push(start.elapsed().as_nanos());
        }
        let expected: i64 = (0..count).map(|i| i * scale % 97).sum();
        assert!(t.has_text(&format!("Frame {tick}")));
        assert!(t.has_text(&format!("Total {expected}")));
    }
}

fn main() {
    let one = "fn total(state: Snapshot) -> i64 { return state.tick + 1; }";
    assert_eq!(compile(one, true).1.as_deref(), Some("tick"));
    for expr in ["state.tick + state.scale", "helper(state.scale)"] {
        let src = format!(
            "fn helper(x: i64) -> i64 {{ return x + 1; }} fn total(state: Snapshot) -> i64 {{ return {expr}; }}"
        );
        assert!(compile(&src, true).1.is_none());
    }
    println!("terms,period,mode,mean_us,p50_us,p95_us");
    for count in [1, 2048] {
        let source = TOTAL.replace("2048", &count.to_string());
        let (normal, _) = compile(&source, false);
        let (optimized, field) = compile(&source, true);
        assert_eq!(field.as_deref(), Some("scale"));
        for period in [1, 10, 100, 1000] {
            let mut samples = [Vec::new(), Vec::new()];
            for round in 0..4 {
                for index in [round % 2, 1 - round % 2] {
                    let module = if index == 0 { &normal } else { &optimized };
                    run(module.clone(), period, count, &mut samples[index]);
                }
            }
            for (label, mut times) in ["plain", "inferred"].into_iter().zip(samples) {
                times.sort_unstable();
                let mean = times.iter().sum::<u128>() as f64 / times.len() as f64;
                let median = times[times.len() / 2] as f64;
                let p95 = times[times.len() * 95 / 100] as f64;
                println!(
                    "{count},{period},{label},{:.2},{:.2},{:.2}",
                    mean / 1000.,
                    median / 1000.,
                    p95 / 1000.
                );
            }
        }
    }
}
