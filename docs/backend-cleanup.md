# 后端清理

当前 crate 职责以根目录 README 的 workspace 清单为准。自绘后端名为
`plico-desktop`，浏览器宿主为 `plico-web-host`；split-loading 的 UI 示例位于
`apps/web-demo`（package `web-demo`），不属于通用框架 crate。

## 从旧接口迁移

| 已删除的接口 | 现有写法 |
| --- | --- |
| `ImageAsset::encoded()`、`encoded_str()` | `asset.data()` 直接借用 PNG、JPEG 等文件的字节。删除预热调用。 |
| `ImageAsset::decode(hex)` | 静态资源用 `ImageAsset::new(include_bytes!(...))`，运行时字节用 `ImageAsset::from_bytes(&bytes)`。旧存档里的十六进制文本需由存档读取方先还原为字节。 |
| `plico::Display`、`plico::FlexWrap` | 使用 [布局构造器](layout-api.md) 选择 `row()`、`column()` 或 `grid()`，Flex 换行用 `.wrap(true)`。这两个枚举没有接入 Tree 布局。 |
| `code_slots`、`code_slots_with_caret` | 只读验证码用 `code_slots_feedback(ui, value, length, feedback, active)`。自动跟随末尾时传 `Some(value.chars().count())`。 |
| `numeric_code`、`numeric_code_with_feedback` | 可编辑验证码用 `one_time_code_input(label, value).length(length).feedback(feedback).show(ui).input`。 |

验证码的 `invalid` 为真时使用 `CodeFeedback::Rejected`，否则使用 `CodeFeedback::Normal`。
旧图片接口只负责文本通道的十六进制转换。图片格式解码仍由渲染器完成，
已解码的像素可用 `Bitmap`。平台目录和效果协议仍可从原来的 `plico_shell`
路径导入，类型定义归 `plico-platform` 所有。

在 Linux 上用下列命令分别检查无窗口测试依赖和实际行为。单独选择 Gallery
可以避免工作区其他应用把桌面和 GPU 功能合并进来。

```sh
python3 scripts/check-ui-dependencies.py
bun run test:rust -p gallery --no-default-features --lib --tests
```

## Tree 身份迁移的 Release 对照

Intel Core Ultra 9 285K 上固定同一逻辑 CPU。用同一套 Release 基准比较移除旧会话
协议与调用者身份之前的迁移快照，以及收尾后的版本。两版分别预热一次，交错执行四轮，
每轮使用基准内置的 120 次采样。下表取各轮百分位的中位数，单位为 µs。

| 场景 | p50 迁移前 → 迁移后 | p95 迁移前 → 迁移后 |
|---|---:|---:|
| 1,000 行稳定借用文本声明 | 149.76 → 119.88 | 153.21 → 123.65 |
| 10,000 行稳定借用文本声明 | 1,772.92 → 1,455.98 | 2,509.31 → 2,160.87 |
| 1,000 行交替更新全部样式 | 165.11 → 174.46 | 168.82 → 178.85 |
| 1,000 行交替逆序 | 271.91 → 282.95 | 275.93 → 287.64 |
| 1,000 行窗口插删 | 245.30 → 255.98 | 250.14 → 260.94 |
| 4,000 行重新声明并构帧 | 446.51 → 420.20 | 467.42 → 432.80 |
| 4,000 行全部改色并构帧 | 1,561.69 → 1,610.40 | 1,844.46 → 1,938.46 |

`bench_tree` 的稳定借用文本测试验证无节点重挂载、无额外分配。
`declaration_churn` 全部使用显式 key，并验证两版访问、创建和移除节点的数量。
`scene_work` 测量 CPU 声明、布局和场景编码，按样本校验场景输出。
桌面提交和显示 FPS 需在应用中独立测量。

另做了一组只改隐式序号的对照。在实验构建中，用现有子节点游标代替独立的
隐式序号，三项变化基准的 p50 分别少了 1.61、0.14 和 2.02 µs。
该结果适用于这些全显式 key 的基准，独立序号只解释了约 0–1% 的耗时。

```sh
cargo build --locked --release -p plico-tree --example bench_tree --example declaration_churn -p plico-desktop --example scene_work
```

### GalgameManager 首页

同一份 2,048 游戏 Demo 应用对比框架 `3c19a2a3` 和本分支的迁移实现。
两版均使用 Tree。候选版的临时测试副本只把旧宿主类型的导入改到 `plico-runtime`。
Intel ARL Vulkan、Xwayland 119.86 Hz、960×740 窗口，以 120 Hz 注入滚轮。
每版交错跑三轮，取中位数。CPU 为整个应用进程占一个逻辑核的百分比。

| 操作 | 呈现 FPS | 帧间隔 p95 | CPU |
|---|---:|---:|---:|
| 冷滚 | 112.3 → 112.8 | 9.2 → 9.2 ms | 95.8% → 81.8% |
| 热反滚 | 114.6 → 117.6 | 9.1 → 9.1 ms | 44.6% → 44.5% |

## 早期 Wabou 迁移记录

下文记录早期 Wabou 迁移与后端合并，不代表当前 package 数量。

删除 wabou-bindgen、wabou-bindgen-macros、wabou-host-api、wabou-protocol、wabou-style、wabou-telemetry 六个独立 crate。删除旧 JS 绑定生成入口、二进制 UI 协议、utility-class/stylesheet 编译器，以及 shell 的旧 widgets feature 和实现。对应的 Specta、QuickJS、协议 intern 等依赖与无引用 fixtures 一起移除。

原生资源句柄 `ResourceKey` 位于 `renderer::platform`，CPU 诊断位于 `shell::telemetry`。旧 CSS 行内值解析与级联应用只由旧测试调用，现已移除。渲染器直接初始化默认 `Paint`，并在 `renderer::style` 保留变换使用的 `IrLength` 及其反序列化格式。原生资源句柄校验和诊断测试随对应模块保留，组件时间仍由 Plico 的 `Clock` / `FrameTime` 注入。

绘制操作直接定义在 `plico_renderer::Scene` 上。隔离图层按值接收可选的 `GaussianBlur`，背景模糊继续用独立的场景命令表达。原生终端的字符串配置由终端模块处理，通用 `Widget` trait 保留测量、绘制与宿主事件契约。

gallery 是应用而不是后端依赖：main.rs 启动桌面入口，lib.rs 定义同一个静态 Gallery App。desktop 为默认 feature，关闭后仍可作为轻量 rlib；后端只在测试时依赖 gallery。capture/probe 参数由应用入口处理，CLI 只负责构建和转发。

```sh
cargo run -p gallery
cargo run -p gallery --example capture -- --out /tmp/gallery.png
cargo check -p gallery --lib --no-default-features
cargo plico dev
```

渲染、文字、布局、通用 Widget/FrameSource 和平台事件/窗口能力继续保留。后续 widget 在 Plico 声明层实现；本次不重写成熟渲染算法，不修改原 Wabou checkout。历史 Solid 对照代码仍为 workspace 外的可选验证材料。UPSTREAM.json 保存原始来源清单和哈希，并额外记录当前保留 crate 与模块迁移。

原 wabou-shell-api 已整体并入 plico-renderer::platform，事件、窗口、effect 和资源句柄保持同一实现与测试。shell 引用 renderer 的 platform 模块，无独立契约 crate，也不产生循环依赖。
