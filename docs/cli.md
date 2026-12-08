# Plico 开发 CLI

CLI 使用 usage-rs 和 Snafu，不链接窗口与渲染器。默认调用 PATH 中的 cargo，保留 mbx/mise；`PLICO_CARGO` 可显式覆盖。

```sh
cargo plico new /tmp/my-app
cargo plico dev /tmp/my-app
cargo plico dev apps/gallery --no-watch
cargo plico run apps/gallery --release
cargo plico capture apps/gallery --scenario apps/gallery/scenarios/controls.json --output reports/controls.png
cargo plico fmt --check
cargo plico check
cargo plico test
cargo plico clippy -- -D warnings
```

`dev` 编译并重启普通 Rust 可执行文件。应用目录推断 package；工作区根目录优先 default-members，歧义时明确指定目录或 `-p`。多 binary package 使用 package.default-run。编译失败保留旧程序；不恢复内存状态，不再加载 cdylib 或注入 ABI features。普通运行与开发使用相同默认 features。`run` 提供 release/bin/features/no-default-features 与 `--` 参数转发。

`capture` 与 `--watch`、场景 JSON、虚拟时间、应用接入方式见 [场景预览](preview.md)。`plico new` 生成静态 App 和预览入口，既能 `cargo run`，也能直接接收 `--scenario` 与 `--capture`。

`fmt` 对普通 Rust 使用 rustfmt，也支持独立的 `.wgsl` 文件。可用 `--check` 只读检查，或用
`--width`、`-p` 和显式路径指定行宽和检查范围。`icons` 为应用按需生成图标。`bundle` 构建发布目录、资源与 Linux 桌面入口。历史 `render` / `probe` 是 gallery 专用验证工具；应用截图使用 `capture`，不会静默改用 gallery。

### Rust UI 格式化

接收 `&mut Ui<'_>` 的 retained 声明函数可以添加 `#[rustfmt::skip]`，让 Plico 打包链式调用。短链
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
