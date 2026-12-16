# Plico 开发 CLI

CLI 使用 usage-rs 和 Snafu，不链接窗口与渲染器。默认调用 PATH 中的 cargo，保留 mbx/mise；`PLICO_CARGO` 可显式覆盖。

```sh
cargo plico new /tmp/my-app
cargo plico dev /tmp/my-app
cargo plico dev apps/gallery --no-watch
cargo plico dev apps/gallery --no-watch --release
cargo plico capture apps/gallery --scenario apps/gallery/scenarios/controls.json --output reports/controls.png
cargo plico fmt --check
```

默认情况下，`dev` 监听源码变化，编译成功后重启应用，失败时保留原进程。加 `--no-watch` 只启动一次，替代原来的 `run`。应用目录决定 package，工作区根目录使用 default-members，有歧义时指定目录或 `-p`。

原生开发的两种模式均支持 `--bin`、`--release`、`--features` 和 `--no-default-features`。`--` 后的参数原样传给应用。多可执行文件的包可以设置 `package.default-run`。`--wasm` 模式从 `package.metadata.plico.wasm` 读取宿主和特性配置，不能与上述四个原生构建选项混用。

`capture` 与 `--watch`、场景 JSON、虚拟时间、应用接入方式见 [场景预览](preview.md)。`plico new` 生成静态 App 和预览入口，既能 `cargo run`，也能直接接收 `--scenario` 与 `--capture`。

`fmt` 对普通 Rust 使用 rustfmt，也支持独立的 `.wgsl` 文件。可用 `--check` 只读检查，或用
`--width`、`-p` 和显式路径指定行宽和检查范围。`icons` 为应用按需生成图标。应用打包交给 [Anvix](packaging.md)，由应用在 `BUILD.ts` 中声明产物和资源。

工作区检查和测试直接使用 Cargo。Gallery 的静态截图和计数器通过示例运行。

```sh
cargo check --workspace --all-targets
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p gallery --example capture -- --out /tmp/gallery.png
cargo run -p gallery --example probe
```

### Rust UI 格式化

需要紧凑排版时，在接收 `&mut Ui<'_>` 的函数上保留 `#[rustfmt::skip]`，这样普通 rustfmt
不会重新拆开链式调用。`#[component]` 负责组件身份，单独使用时沿用普通 Rust 排版。
长链换行时，如果宽度允许，最后一个设置方法会与子视图的 `.show(...)` 排在同一行。短链
并排放在同一行。换行时，`.show(ui, |ui| { … })` 和 `.show_children(ui, |ui| { … })` 的子块
跟随打开闭包的行缩进。移动会让原本符合行宽的内容超限时，保留原缩进。字符串、块注释和宏内部的
多行内容保留原样。普通 rustfmt 会跳过标记函数，可通过 `cargo plico fmt --check` 统一检查。

### WGSL formatting

`plico fmt` also formats standalone `.wgsl` files in package `src`, `tests`,
`examples`, `benches`, `shaders` and `assets` directories. Explicit file/directory
paths work as well; `--width` controls the shader line width. Rust string literals
containing WGSL remain untouched. `--check` is read-only, and all selected files
must parse and format successfully before any writes begin.

The CLI embeds wgsl-analyzer's MIT/Apache-2.0 `wgsl-formatter` library, pinned to
upstream tag `2026-11-02.1`. No separately installed `wgslfmt` or language server is
required. This adds development CLI dependencies only, not GUI application runtime
dependencies. Formatting reparses its output to check syntax; upstream may normalize optional
commas and attribute ordering. It is
not a replacement for Naga semantic validation or GPU tests.

```sh
cargo plico fmt crates/plico-wgpu/src
cargo plico fmt --check -p plico-wgpu
```
