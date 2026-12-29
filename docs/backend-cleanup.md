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
| `code_slots_feedback`、`code_slots_sampled`、`code_slots_with_caret` | 只读验证码用 `code_slots(value, length).feedback(feedback).active(active).show(ui)`。指定动画帧时加 `.sampled(&presence)`，光标跟随末尾时传 `Some(value.chars().count())`。 |
| `panel(title, description, body)` | `panel().title("Projects").description("Recent").show(ui, body)`。只有一个子组件时可以写 `panel().child(content).show(ui)`。 |
| `progress`、`progress_with`、旧版 `progress_bar` | `progress_bar("Upload", value).heading(true).show(ui)`。默认隐藏标题但保留无障碍名称。用 `.colors(fill, track)` 和 `.reverse(true)` 调整轨道。 |
| `progress_ring_sized`、`progress_ring_named`、`step_progress_ring` 和 `step_progress_ring_with_gap` | `progress_ring(value, size).label(label).stroke(width).colors(fill, track).show(ui)`。分段时加 `.steps(count).gap(gap)`，原分段线宽为 4.2。 |
| `spinner_with`、旧版 `spinner` | `spinner(size).label(label).color(color).show(ui)`。名称和颜色可省略。 |
| `meter`、`meter_with` | `gauge(label, value, min..=max).levels(levels).show(ui)`。用 `.heading(false)` 隐藏标题，也可用 `.options(options)` 设置整组外观。 |
| `show_with_offset`、`show_with_viewport_response` 和四参数视口闭包 | `scroll().show_with_viewport(ui, \|ui, port\| ...)` 提供 `port.offset`、`port.max` 和 `port.moved_back`。返回值与 `.show` 一致，分别取 `.inner` 和 `.response`。 |
| `PaintContext::new_clipped*` | `PaintContext::new(w, h, scale, text).clipped(radius).local_to_window(transform)`。裁剪与变换可以单独使用，半径支持四角分别设置。 |
| 分开传入矩形、半径和平滑度 | `let edge = BoxContour::new(rect, radius)` 或 `let edge = style.contour(rect)`。填充、裁剪和内边框复用 `edge`，显式圆弧用 `.smoothing(0.)`。 |
| `pipeline::fullscreen_color` 的独立模块和布局参数 | 按着色器组顺序传入布局切片和 WGSL 源码。管线统一创建模块和布局，入口为 `vs`、`fs`。 |
| `Scene::draw_glyphs_vec` | `Scene::draw_glyphs` 接受 `IntoIterator`，可直接传入拥有所有权的 `Vec`。 |
| 分别传入图层混合、透明度、变换和滤镜 | 用 `Layer::new(alpha).blend(mode).transform(transform).blur(filter)` 组合需要的属性。无裁剪用 `scene.push_layer(layer)`，有裁剪用 `scene.push_clipped_layer(layer, &clip)`。 |
| 各阴影方法分别传入半径、平滑度和模糊值 | `let profile = ShadowProfile::new(radius, std_dev).smoothing(smoothing)` 可以传给 `draw_box_shadow` 和 `draw_inset_box_shadow`。 |
| `ValueChannel::new(value, now)` 和 `motion.place(key, geometry, now)` | 初值用 `ValueChannel::new(value)`，共享元素落位用 `SharedElementMotion::place(key, geometry)`。运动时间从实际改变目标时计算。 |
| `outline_table`、`OutlineTableState` 和单独设置行来源的接口 | `outline(roots, children, label)` 共享一份 `OutlineState`，整行用 `.show`，分列用 `.show_cells`。`data_table` 和 `virtual_grid_view` 在构造时传入数据、键和名称。见[集合控件](desktop-widgets.md)。 |
| `table_header(ui, columns)`、`table_row(ui, …)` 和 `outline_row` | `table_header(columns).show(ui)` 和 `table_row(key, columns, cells).selected(selected).show(ui)`。树形行加 `.outline(depth, Some(&mut open))`，叶子传 `None`。 |
| `SliderWidget` 上独立的数值字段 | `widget.range` 保存 `NumericRange::new(value, min..=max, step)`。旧的 `.normalized(v)` 和 `.normalize_stepper(v)` 分别用 `.normalize(v)` 和 `.snap_to_grid(v)`。 |
| `TextInput::padding_zero()` | 直接用 `.padding(0.)`。显式的零值会覆盖控件的默认内边距。 |
| `ToastHost::step_frame` 和 `finish_frame` | 常规应用用 `toast_viewport(&mut host).show(ui)`。自定义渲染在 `host.with_frame(now, interaction_ms, render)` 的回调中读 `card.key()`，设置 `held`、`activated` 或 `dismissed`，回调返回时统一提交。 |
| `PrefixSearch::find` 的前缀比较回调 | `search.find(ch, now, current, count, label)` 由控件提供单个字符和按索引取名称的函数。返回 `None` 跳过该行。重复输入、超时和大小写比较由搜索器统一处理。 |
| `numeric_code`、`numeric_code_with_feedback` | 可编辑验证码用 `one_time_code_input(label, value).length(length).feedback(feedback).show(ui).input`。 |

验证码的 `invalid` 为真时使用 `CodeFeedback::Rejected`，否则使用 `CodeFeedback::Normal`。
旧图片接口只负责文本通道的十六进制转换。图片格式解码仍由渲染器完成，
已解码的像素可用 `Bitmap`。平台目录和效果协议仍可从原来的 `plico_shell`
路径导入，类型定义归 `plico-platform` 所有。

### 自定义控件、宿主和测试

- 实现 `plico_tree::Widget` 时删除 `as_any` 和 `as_any_mut` 的手写实现。这两个方法由 `dyn Widget` 提供。
- `WidgetImeState` 和 `ImeState` 通过 `.input` 共享 `TextInputSnapshot`。光标在末尾时用 `TextInputSnapshot::at_end(text)`，取光标附近的内容用 `TextInputSnapshot::around(left, right, anchor)`。周围文本的偏移量按 UTF-8 字节计算，`selection_utf16` 和 `marked_range_utf16` 按 UTF-16 码元计算。
- `FrameSource` 和宿主控件通过 `ime_query_text`、`ime_query_bounds` 返回内容和实际范围。用 `ImeRangeResult::new(value, actual_range)` 一并返回二者，替代 `ime_text_for_range` 和 `ime_bounds_for_range`。
- `ExtensionContext` 的查询和点击共用 `plico_renderer::testing::Target`。将 `Target::new("button", "Save").nth(1)` 传给 `semantic_node(window, &target)` 或 `click(window, &target)`。省略 `.nth(1)` 时要求唯一命中。
- `Renderer` 和 `CaptureSession` 用同一个 `override_paths` 回调配置诊断选项。例如 `session.override_paths(|paths| paths.no_occlusion_culling = true)`。段落缓存的 `rust_payload_bytes` 改为 `layout_bytes`，栅格和固有宽度缓存分别统计 `raster_bytes` 和 `intrinsic_bytes`。
- 桌面视频示例已移到根包。用 `cargo run --locked --features gstreamer-player --example gstreamer_player -- /path/to/video.mp4` 启动。原生播放不再需要访问外部 GL 显示句柄，组件和宿主的依赖组合见[视频文档](video.md)。

在 Linux 上用下列命令分别检查无窗口测试依赖和实际行为。单独选择 Gallery
可以避免工作区其他应用把桌面和 GPU 功能合并进来。

```sh
python3 scripts/check-ui-dependencies.py
mise run test:rust -- -p gallery --no-default-features --lib --tests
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
