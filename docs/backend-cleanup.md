# 后端清理

当前 crate 职责以根目录 README 的 workspace 清单为准。自绘后端名为
`plico-desktop`，浏览器宿主为 `plico-web-host`；split-loading 的 UI 示例位于
`apps/web-demo`（package `web-demo`），不属于通用框架 crate。

下文记录早期 Wabou 迁移与后端合并，不代表当前 package 数量。

删除 wabou-bindgen、wabou-bindgen-macros、wabou-host-api、wabou-protocol、wabou-style、wabou-telemetry 六个独立 crate。删除旧 JS 绑定生成入口、二进制 UI 协议、utility-class/stylesheet 编译器，以及 shell 的旧 widgets feature 和实现。对应的 Specta、QuickJS、协议 intern 等依赖与无引用 fixtures 一起移除。

原生资源句柄 `ResourceKey` 位于 `renderer::platform`，CPU 诊断位于 `shell::telemetry`。旧 CSS 行内值解析与级联应用只由旧测试调用，现已移除。渲染器直接初始化默认 `Paint`，并在 `renderer::style` 保留变换使用的 `IrLength` 及其反序列化格式。原生资源句柄校验和诊断测试随对应模块保留，组件时间仍由 Plico 的 `Clock` / `FrameTime` 注入。

绘制操作直接定义在 `plico_renderer::Scene` 上。隔离图层按值接收可选的 `GaussianBlur`，背景模糊继续用独立的场景命令表达。原生终端的字符串配置由终端模块处理，通用 `Widget` trait 保留测量、绘制与宿主事件契约。

gallery 是应用而不是后端依赖：main.rs 启动桌面入口，lib.rs 定义同一个静态 Gallery App。desktop 为默认 feature，关闭后仍可作为轻量 rlib；后端只在测试时依赖 gallery。capture/probe 参数由应用入口处理，CLI 只负责构建和转发。

```sh
cargo run -p gallery
cargo plico render --out /tmp/gallery.png
cargo check -p gallery --lib --no-default-features
cargo plico dev
```

渲染、文字、布局、通用 Widget/FrameSource 和平台事件/窗口能力继续保留。后续 widget 在 Plico 声明层实现；本次不重写成熟渲染算法，不修改原 Wabou checkout。历史 Solid 对照代码仍为 workspace 外的可选验证材料。UPSTREAM.json 保存原始来源清单和哈希，并额外记录当前保留 crate 与模块迁移。

原 wabou-shell-api 已整体并入 plico-renderer::platform，事件、窗口、effect 和资源句柄保持同一实现与测试。shell 引用 renderer 的 platform 模块，无独立契约 crate，也不产生循环依赖。
