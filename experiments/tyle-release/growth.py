"""Generate equivalent, independently reachable pricing screens and measure ELF size."""

import csv
import gzip
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TARGET = (ROOT / "../../target").resolve()
OUT = TARGET / "tyle-growth"
CHUNK = 32
LABELS = [
    "Storage",
    "Bandwidth",
    "Requests",
    "Backup",
    "Support",
    "Transfer",
    "Compute",
]


def fields(i):
    return [
        (LABELS[(i + j * 3) % 7], 3 + (i * 73 + j * 31) % 293) for j in range(3 + i % 4)
    ]


def rules(i):
    # Same integer arithmetic and branching on both backends. Each plan
    # has its own fees, volume discount, surcharge, tax and minimum charge.
    base = " + ".join(f"units * {rate}" for _, rate in fields(i))
    return f"""let mut cost = {base} + {i * 7 + 9};
    if units > {2 + i % 3} {{ cost = cost - cost * {3 + i % 18} / 100; }}
    if units < {3 + i % 4} {{ cost = cost + {13 + i % 51}; }}
    cost = cost + cost * {1 + i % 19} / 100;
    if cost < {120 + i * 8} {{ return {120 + i * 8}; }}
    return cost;"""


def page(i, rust, shared):
    if rust:
        body = [
            f"#[component]\nfn page{i}(state: &State, ui: &mut Ui) {{",
            f'text("Plan {i}").show(ui);',
        ]
    else:
        body = [f"fn page{i}(state: State) -> void {{", f'text("Plan {i}").show();']
    for label, rate in fields(i):
        if shared:
            args = "ui, " if rust else ""
            body.append(f'field({args}"{label}", state.units * {rate});')
        elif rust:
            body.append(f'''row().gap(6.).show(ui, |ui| {{
                text("{label}").show(ui);
                text(format!("{{}}", state.units * {rate})).show(ui);
            }});''')
        else:
            body.append(f'''row().gap(6.0).show() {{
                text("{label}").show();
                text("${{state.units * {rate}}}").show();
            }};''')
    body += ["}", f"fn price{i}(units: i64) -> i64 {{ {rules(i)} }}"]
    return "\n".join(body)


def rust_pages(n, shared):
    code = [f"const COUNT: usize = {n};"]
    if shared:
        code.append("""#[component]
fn field(ui: &mut Ui, label: &str, value: i64) {
    row().gap(6.).show(ui, |ui| {
        text(label).show(ui);
        text(value.to_string()).show(ui);
    });
}""")
    code.extend(page(i, True, shared) for i in range(n))
    code.append("const PAGES: &[(fn(&State, &mut Ui), fn(i64) -> i64)] = &[")
    code.extend(f"(page{i}, price{i})," for i in range(n))
    code.append("""];
#[component]
fn render(state: &mut State, ui: &mut Ui) {
    let (page, price) = PAGES[state.page as usize];
    column().gap(8.).show(ui, |ui| {
        page(state, ui);
        text(format!("Total {}", state.total)).show(ui);
        if button("Add").show(ui).clicked() {
            state.units += 1;
            state.total = price(state.units);
            ui.request_rebuild();
        }
        if button("Reset").show(ui).clicked() {
            state.units = 1;
            state.total = 0;
            ui.request_rebuild();
        }
    });
}""")
    return "\n".join(code)


def tyle_pages(indices, shared):
    code = []
    if shared:
        code.append("""fn field(label: str, value: i64) -> void {
    row().gap(6.0).show() { text(label).show(); text("${value}").show(); };
}""")
    code.extend(page(i, False, shared) for i in indices)
    code.append("pub fn view(state: State) -> void { column().gap(8.0).show() {")
    code.extend(f"if state.page == {i} {{ page{i}(state); }}" for i in indices)
    code.append("""text("Total ${state.total}").show();
    button("Add", "add").show();
    button("Reset", "reset").show();
}; }
pub fn update(state: State, action: str) -> State {
    if action == "reset" { return State { page: state.page, units: 1, total: 0 }; }
    let units = state.units + 1;
    let mut total = 0;""")
    code.extend(f"if state.page == {i} {{ total = price{i}(units); }}" for i in indices)
    code.append("return State { page: state.page, units: units, total: total }; }")
    return "\n".join(code)


def build(features, pages=None):
    env = dict(os.environ, CARGO_TARGET_DIR=str(TARGET))
    if pages:
        env["GROWTH_PAGES"] = str(pages)
    subprocess.run(
        [
            "cargo",
            "build",
            "--release",
            "--locked",
            "--no-default-features",
            "--features",
            "growth," + features,
            "--bin",
            "growth",
        ],
        cwd=ROOT,
        env=env,
        check=True,
    )
    return TARGET / "release/growth"


def generate(folder, n, shared):
    folder.mkdir(parents=True, exist_ok=True)
    images = []
    for i in range(0, n, CHUNK):
        src = folder / f"part{i}.tyl"
        src.write_text(tyle_pages(range(i, min(i + CHUNK, n)), shared))
        subprocess.run([OUT / "pack", src], check=True)
        images.append(src.with_suffix(".tyb"))
    (folder / "rust.rs").write_text(rust_pages(n, shared))
    (folder / "vm.rs").write_text(
        f"const COUNT: usize = {n}; const CHUNK: usize = {CHUNK};\n"
        + "const IMAGES: &[&[u8]] = &[\n"
        + "".join(f'include_bytes!("{p.name}"),\n' for p in images)
        + "];\n"
    )
    return sum(p.stat().st_size for p in images)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / "../../Cargo.lock", ROOT / "Cargo.lock")
    subprocess.run(
        ["cargo", "metadata", "--format-version", "1"],
        cwd=ROOT,
        stdout=subprocess.DEVNULL,
        check=True,
    )
    shutil.copyfile(build("pack"), OUT / "pack")
    (OUT / "pack").chmod(0o755)
    requested = [int(x) for x in sys.argv[1:]]
    if requested and min(requested) < 1:
        raise ValueError("page counts must be positive")
    for shared in [False, True]:
        variant = "shared" if shared else "inline"
        if os.getenv("ONLY", variant) != variant:
            continue
        counts = requested or (
            [1, 32, 64, 128, 256, 384, 415, 416, 512]
            if shared
            else [1, 32, 63, 64, 128]
        )
        for n in counts:
            folder = OUT / f"{variant}-{n}"
            size = generate(folder, n, shared)
            result = [variant, n, size]
            for mode in ["rust", "vm"]:
                extra = ",vm" if mode == "vm" else ""
                path = folder / f"{mode}.rs"
                if n == max(counts):
                    test = build("bench" + extra, path)
                    rows = subprocess.check_output([test]).decode().splitlines()
                    assert len(rows) == n * 4
                    (folder / f"{mode}.csv").write_text("\n".join(rows))
                exe = build("desktop" + extra, path)
                dest = folder / mode
                subprocess.run(["strip", "-o", dest, exe], check=True)
                result += [
                    dest.stat().st_size,
                    len(gzip.compress(dest.read_bytes(), compresslevel=9, mtime=0)),
                ]
            if n == max(counts):
                assert (folder / "rust.csv").read_bytes() == (
                    folder / "vm.csv"
                ).read_bytes()
            print(*result, flush=True)
            with (folder / "sizes.csv").open("w") as out:
                csv.writer(out).writerow(result)


if __name__ == "__main__":
    main()
