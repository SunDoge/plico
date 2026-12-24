# Plico

**一个尊重 Rust borrow checker 的 GUI 框架。**

[![CI](https://github.com/SunDoge/plico/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/SunDoge/plico/actions/workflows/ci.yml)

[English](README.md) · 简体中文

用普通 Rust 函数、`if`、`for` 和借用的数据写界面，在声明按钮的地方处理点击。
Plico 提供 immediate mode 的编写方式，底层保留节点、布局、文字和绘制缓存。

**Alpha / 正在准备 0.1.0。** API 仍在演进，crate 尚未发布。

## 为什么选择 Plico？

- **顺着 borrow checker 写 UI。** 声明函数和 children 闭包同步执行：借用应用数据，
  就地处理事件，返回后结束借用。不强制 Signal 包装、hook 调用顺序，
  也不要求长期保存捕获应用状态的事件闭包。
- **原生 Rust 语法，减少视觉噪声。** 用 `column().gap(12.).show(ui, |ui| { ... })` 声明容器。
  静态控件使用调用点身份，动态列表使用业务 key。`plico fmt` 保持链式调用和嵌套层级易读。
- **即时声明，复用底层工作。** 业务更新重新执行声明，匹配保留节点，分别复用布局、文字和绘制缓存。
- **按需使用局部状态。** 共享数据放在普通 Rust struct 中。组件自己的状态可用 `ui.local`，
  随组件卸载释放。
- **可重复的开发预览。** 普通 Rust 程序自动编译重启；JSON 场景配置状态、操作与虚拟时间，直接生成离屏 PNG。桌面热重载已移除，App 不再被迫序列化。参见[场景预览](docs/preview.md)。

- **GPU 优先的渲染路径。** wgpu 是桌面渲染器。可选 LVGL 和
  浏览器/WASM 路径验证同一套声明模型。LVGL 已在 ESP32-P4 / ESP-IDF 上验证。

## 一个小例子

组件可以直接借用调用方的状态。不保存事件回调，children 闭包也不要求 `'static`。

```rust
use plico_tree::prelude::*;

#[rustfmt::skip]
fn counter(ui: &mut Ui<'_>, count: &mut u32) {
    column().gap(12.).padding(24.).show(ui, |ui| {
        text("Counter").font_size(28.).show(ui);
        if button("Increment").primary().show(ui).clicked() {
            *count += 1;
        }
        fmt!("Count: {}", *count).show(ui);
    });
}
```

完整的 [counter 示例](examples/counter.rs) 可用 `cargo run --example counter` 启动。

新的桌面应用实现 `plico_tree::TreeView`，用 `plico_desktop::run_tree` 启动。
组件是普通 Rust 函数。详见[编写方式](docs/authoring.md)和[调用点身份](docs/identity.md)。

## 运行与开发

浏览器也能运行交互式组件 Gallery，见 [Web Gallery 构建与预览](docs/web.md#运行-gallery)。
使用 `anvix build //website:build` 构建[组件网站](website/README.md)。

首次检出后可直接运行 `cargo build --locked`。Cargo 会从 GitHub 获取集成测试使用的固定版本 Tyle。

```sh
cargo run --example counter
cargo run -p gallery
cargo run -p launcher
cargo run -p backend-settings

# 创建和开发普通 Rust 应用。
cargo plico new /tmp/my-plico-app
cargo plico dev /tmp/my-plico-app
cargo plico dev /tmp/my-plico-app --no-watch

# 开发 gallery，或检查 UI 声明的格式。
cargo plico dev apps/gallery
cargo plico fmt --check
```

Gallery 包含布局、控件、动画、2048、流式 Markdown 和应用内毛玻璃。
CLI 支持按需生成应用自有的 SVG 图标集合，普通构建不依赖图标服务，也不必打包全部图标。
详见 [CLI](docs/cli.md)、[图标](docs/icons.md)和[平台依赖](docs/native-dependencies.md)。

## 后端与边界

| 路径 | 当前范围 |
| --- | --- |
| wgpu | 默认桌面渲染器，系统文字、WGSL 特效与自适应局部重绘，持续开发中 |
| LVGL | 实验性原生控件映射、SDL2/离屏验证，以及 ESP32-P4 / ESP-IDF 上板测试 |
| Bevy | 实验性 primary window UI 插件，共享 wgpu 设备与 3D 场景覆盖层；[用法](docs/bevy.md) |
| Web / WASM | 浏览器宿主与 host/UI 分离加载实验 |

Plico **不是细粒度响应式 runtime**。业务声明仍会执行视图代码并协调节点，
整条链路不保证 O(变化量)。缓存与宿主动效在保留这一简单模型的同时减少重复工作。
开发重启会重建应用状态；持久化由应用正常管理。各后端尚未完全对齐，
`no_std` 尚未接入。

桌面窗口和离屏截图统一使用 wgpu。历史 renderer 实验仍保留在文档中，但 workspace
不再包含 Skia package 或 Cargo feature。默认运行：`cargo run -p gallery`。

## 项目结构

框架库在 `crates/`，使用 `plico-` 前缀；完整应用在 `apps/`，不带前缀。

| 领域 | Package / 目录 |
| --- | --- |
| 保留式 UI 与控件 | `plico-tree` 提供 `TreeView`、builder、节点匹配和局部状态 |
| 共享类型与旧声明层 | `plico` |
| 运行时与桌面宿主 | `plico-tree`、`plico-desktop` |
| 类型化宿主服务与任务 | [`plico-app-host`](docs/host-services.md) |
| 渲染与平台集成 | `plico-renderer`、`plico-shell`、`plico-native`、`plico-text` |
| 可选后端 | `plico-lvgl`、`plico-web-host` |
| 开发工具 | `plico-cli`、`plico-macros` |
| 富内容 | `plico-markdown`、`plico-editor`、`plico-terminal` |
| 示例应用 | `apps/gallery`、`backend-settings`、`launcher`、`terminal`、`services-demo`、`web-demo`、`lvgl-esp32p4` |

复用的 Wabou 代码在 Plico 内维护，正常构建无需原 Wabou checkout。

[文档索引](docs/README.md) · [实现状态](docs/status.md) ·
[架构](docs/architecture.md) · [贡献指南](docs/contributing.md)
