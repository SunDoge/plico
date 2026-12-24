# Tyle release experiment

Run `bash experiments/tyle-release/run.sh` from the Plico checkout. The probe
uses the same Git revision of Tyle as the workspace. On Linux set
`BENCH_CPU=0` to pin the measurement processes to one available core.
The isolated Cargo project uses the root lockfile as a seed. Three independent
release builds prevent the compiler feature from leaking into the VM host.
The packer runs once and produces a versioned module from the same source
used by the runtime compiler. This is a trusted, same-version artifact format.

The stripped desktop binaries under `target/tyle-release` use the same window,
wgpu backend and 32-row list. The harness also reports gzip -9 bytes, checks
the VM Cargo tree and inspects symbols before stripping. Each CSV records
row count, phase, median ns and p95 ns. Compare the medians of three runs.
The separate headless timing builds use TreeTester with semantics enabled.

- init measures view construction, including Tyle compilation or verified
  loading and its initial declaration. Rust just creates State here.
- first includes init and creation of a new tester through its first Scene.
  It measures warm-process CPU time, excluding window creation and GPU work.
- click dispatches a button click, increments the count in every row, and
  builds a Scene. The harness checks the last row after each timed update.
- replay requests a rebuild without changing state. Tyle reuses declarations.

Each run discards 5 of 55 initializations and 30 of 330 click/replay pairs.
All rows are mounted, including those beyond the viewport. Changing rows
changes the workload but does not increase the size of the script itself.

## Page-count sweep

Run `python3 experiments/tyle-release/growth.py` from the repository root.
For a shorter run use `ONLY=inline` or `ONLY=shared` and pass page counts
as positional arguments. Each directory under `target/tyle-growth` contains
the generated source, stripped desktop executables, packed modules and a
`sizes.csv` row in this order: variant, page count, bytecode bytes, Rust
bytes, Rust gzip bytes, VM bytes, VM gzip bytes. Bytecode is embedded in
the VM executable. Compression uses Python gzip level 9.

Each route has its own rendering function, rates, volume threshold,
discount, surcharge, tax and minimum charge. Both variants use the same
navigation shell and pricing functions. Inline emits 3–6 row layouts per
page. Shared calls one field component from each page. The VM splits
pages into 32-page modules to stay below the per-module verifier limits.
Loading a module on every navigation is for this size experiment only.

At the largest requested count in each variant a separate headless build
visits every page, checks its title and displayed total, clicks Add three
times and Reset, then checks that the two implementations produce identical
state traces. The harness is excluded from the measured desktop binaries.
These are synthetic plans with a shared formula shape. The crossover is
sensitive to generated code, platform, optimization and compression.
