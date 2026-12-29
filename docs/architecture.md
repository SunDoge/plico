# 架构与后端边界


## Rust UI 的四项设计原则

1. **开发体验**。调用方用普通 Rust 表达分支和组合。复杂组件推荐用具名的 `Props<'a>` 封装当次输入，用类型化返回值表达交给调用方处理的操作。按生命周期选择 `ui.local` 或调用方持有的普通结构体，参见 [Props 与组件状态](tree.md#component-props-and-state)。组件工厂返回 `impl Component<Response = …>`，在调用处 `.show(ui)`。在接收 `&mut Ui` 的声明函数上标注 `#[component]`，列表和重排使用业务 key。参见 [Nova 组合用例](../crates/plico-shadcn/tests/nova.rs)。Tyle 可以驱动集成测试，普通 Rust 应用不需要脚本引擎。
2. **运行性能**。即时声明与保留树共同承担更新。仅绘制属性变化时复用布局和未变化的 Scene 片段，静止后不持续请求帧。120 Hz 下每帧约 8.33 ms，常规交互的 CPU P95 目标为 4 ms。另看 P99、连续慢帧、GPU 和实际呈现间隔。虚拟时钟验证工作量和动画连续性，真实窗口验证帧率。
3. **编译成本**。默认构建只编译所需的依赖。保留有助类型推导的泛型入口，将重型公共算法移入非泛型函数，必要时用函数指针或 trait 对象。分别测量全新目标目录的构建和修改一个组件后的重编，记录工具链、特性、并发数和缓存状态。新增依赖数量是预警指标，实际耗时需查看 Cargo timings。
4. **产物体积**。构造函数和 setter 绑定需要的实现，共享路径避免强引用整套组件或解码器。桌面服务等重型依赖用 feature 隔离，控件内部能力优先[按需绑定](tree.md#on-demand-binding)。链接器能删掉未使用的机器码，相关 crate 仍可能已经编译。依赖图和独立二进制要分开检查。

## Rust UI 回归检查

| 命令 | 检查范围 | 自动执行时机 |
|---|---|---|
| `mise run test:ui-contracts` | 组件身份、条件布局、借用 Props、类型化动作、虚拟列表、空闲帧、动画、分配 | 与桌面 CI 共用同一组选定目标，合并编译 |
| `python3 scripts/check-ui-dependencies.py` | 默认生产依赖、构建依赖和可选能力隔离 | Linux 的 `test:core` |
| `python3 scripts/check-widget-linkage.py` | Release 符号、去符号体积、增加调用点的边际成本 | 相关 PR 和 main 变更触发独立的 UI release linkage 工作流，也可手动运行 |
| `python3 scripts/check-desktop-services.py` | 独立桌面应用的服务、持久化、截图和文字后端链接结果 | 变更桌面宿主和服务绑定时，在 Linux 上运行 |
| `mise run test:ui-cpu` | 3,000 项虚拟列表和网格的缩放、正滚和反滚，每项预热后 CPU P95 ≤ 4 ms | 在空闲的基准机上按需运行，避免共享 CI 负载干扰 |

常规 CI 用确定性断言检查干净帧零布局和零重绘、动画结束停止请求帧，以及 10,000 项派生结果命中和已预热的声明路径零分配。分配探针只统计声明线程上的受测代码。CPU 探针覆盖输入、声明、布局至 Scene 生成，不含 GPU 和窗口呈现，首次挂载单独报告。全量列表和虚拟列表分别比较，参见[列表基准](tree.md#list-cost-checks)和[硬件 GPU 验证](testing.md#hardware-gpu-budgets)。

### 预算与排查

- 在 Linux 宿主上分别运行六次 `cargo tree --locked --edges normal,build`，按包名和版本去重，排除开发依赖和其他应用的 feature 合并。当前基线与上限分别为 Linux 的 `plico-ui` 和 `plico-sakuga` 各 165 / 172，`plico-shadcn` 为 166 / 173，`plico-desktop` 的 Linux 351 / 370、Windows MSVC 258 / 273、macOS arm64 241 / 255。跨目标依赖解析不代表在目标系统上编译或运行过。即使数量未超限，默认引入 WebView、文件监听、视频或 Tyle 等可选能力也会失败。
- 依赖变化查 `reports/ui-dependencies.json` 和相同目标下的 `cargo tree -p 包名 --target 目标 -e normal,build -i 依赖名`。用 `cargo build --locked --timings` 配合具体包和构建配置定位耗时。不要把热缓存命中当作冷编译改善。
- Linux x86-64 的普通控件、容器、分段选择、Nova、纯文字侧栏分组、树叶节点、数据表和固定行高列表探针各限制在 3 MiB，增加 15 个列表调用点最多增长 128 KiB。探针分别链接，覆盖声明和完整 CPU 帧。用 GNU nm 检查 SVG、WebP、列表动画、WGSL 解析、玻璃绘制、行内链接和状态编解码符号，显式启用的对照用例也必须检出。结果写入 `reports/widget-linkage.json`。
- [plico-shadcn](../crates/plico-shadcn/README.md) 提供 shadcn/ui 的 Nova 预设，单向复用 `plico-ui` 的选中状态、工具栏材质和排版。应用可直接使用 `plico_shadcn::theme(dark)`，也可以只取 `metrics()` 搭配应用配色。仅使用桌面控件的程序不会编译 shadcn。
- [Sakuga](../crates/plico-sakuga/README.md) 独立于 `plico-ui`。链接检查分别构建默认和启用 `lettering` 的单控件程序，逐个验证 SVG、WebP 解码符号与内嵌资源。只有开关需要动画图集。
- 启用 `plico-renderer/svg-raster` 的后端通过 `SvgImage::parse` 或 `SvgDocument::new` 自动选择光栅化路径。标准投影 `feDropShadow`、以 `SourceAlpha` 为输入的高斯模糊和部分 sRGB 边缘滤镜可只模糊有效区域的透明度，合成时再着色。识别依据是滤镜操作和输入关系。其他滤镜交给 resvg。运行 `cargo test --locked --release -p plico-renderer --features svg-raster --lib bench_svg_filters -- --ignored --nocapture` 可对比同一已解析文档的 CPU 光栅化耗时。
- [Kubai](../crates/plico-kubai/README.md) 的 Layered 图标使用通用 SVG 路径。确定不生成滤镜的 Line 和 Duotone 使用 `SvgDocument::unfiltered`，让链接器裁掉上述优化代码。链接检查分别验证各系列只保留被引用的具名图标和所需的光栅化路径。
- 桌面宿主在类型擦除前选择可选能力。默认的 `TreeSource::new` 和 `with_clock` 支持持久化扩展。没有扩展的 `run_tree` 和 `run_tree_with_services` 使用临时帧源，保留树内命名状态，省去保存和恢复快照的入口。自定义帧源默认支持截图，多窗口入口也会保留截图处理。
- 预算变更需要说明新增能力，提交同工具链、同目标和同特性下的对照数据。若只是多出依赖，先检查默认 feature、共享代码中的强引用和重复单态化。不得用减少样本或删除正向用例来换取通过。

### 按需绑定的实测范围

以下是同一工作区改造前后的独立程序对照。环境为 Linux x86-64、rustc 1.100.1，使用优化构建和 GNU `strip`，按十进制 MB 统计。每一行都包含程序自身和公共依赖，节省量不能相加。

| 入口 | 改造前 | 改造后 |
|---|---:|---:|
| 仅声明 `button("Test")` | 2.90 MB | 1.47 MB |
| `TreeTester` 为一行普通文字生成 CPU 帧 | 4.16 MB | 2.73 MB |
| 桌面 Hello World，`run_tree` 默认服务 | 22.23 MB | 21.95 MB |
| 同一窗口，`run_tree_with_services` 传入 `DesktopServices::new()` | 15.58 MB | 15.18 MB |

前两项能裁掉玻璃材质带入的 WGSL 解析器。桌面程序的 wgpu 自身依赖 WGSL，主要收益来自移除未使用的保存、恢复、截图和文本链接处理。默认服务仍可通过剪贴板使用 PNG 编码。检查回归时优先比较同一入口的符号和体积，单个控件的降幅不能外推到完整应用。

## 后端边界与迁移记录

当前 crate 划分与旧协议清理见 [后端清理](backend-cleanup.md)；下文部分迁移记录保留历史上下文。

`plico-renderer` 定义布局、文字、paint scene 与经过验证的 shader effect 描述，不能依赖
具体 GPU API。wgpu 的纹理、bind group、pipeline cache 和 render pass 执行归
`plico-wgpu` 所有；其他实验后端只消费同一份 effect 描述。CI 通过
`scripts/check-renderer-boundary.py` 守卫这条依赖方向。

与 MyGO 的公开 `mygo`/`ui` 和私有 `internal/scene`/`internal/surface` 分界一致，
`plico-shell` 只提供窗口循环、宿主扩展及桌面系统服务，不再二次公开整套
`plico-renderer` API。应用从 `plico`/`plico-runtime`/`plico-desktop` 使用声明与窗口
接口；渲染探针和后端实现直接依赖 `plico-renderer`，依赖所有权因此保持显式。

测试遵循 MyGO `ui.Tester` 的封装方式：`plico_runtime::testing::Tester` 不公开内部
`Source`/Engine/Adapter，只提供 view 断言、受控状态更新、语义快照、声明快照、retained
layout 查询、类型化事件与虚拟时钟。运行时缓存因此可以重构，而不要求应用测试绑定内部字段。
需要验证缓存正确性时，`DifferentialTester` 以相同初始 view 冷启动并重放确定性操作，逐项
比较长期增量实例与完整重放实例的声明、语义、布局、hit-test 和 Scene 投影；它不进入产品
运行路径，也不把 Adapter 缓存公开为测试协议。

原生、Web、Bevy 与离屏捕获通过 `render_frame` 构建场景。预览脚本可用 `prepare_layout`
提交布局后派发事件。布局由帧源持有，测试通过 Tree 的布局与命中查询读取结果。
窗口宿主通过 `FrameSource::prepare_for_event` 与 `FrameSource::render_frame` 获得
`FrameSourceError`；shell 统一处理遥测、首帧失败与截图完成，不再由 runtime 记录日志后伪装
成成功事务。后续按同一方向
先补齐查询和受控更新接口，再逐步收回仍公开的 Engine、Adapter 与 view 字段，避免一次机械
迁移所有旧测试。

和 MyGO 将 runtime、scene 与帧统计留在内部一致，普通宿主通过 `Source::view`、`update`、
`placed_nodes`、`semantics`、`selected_text`、`focused`、`theme` 和只读 hit-test 诊断读取或更新稳定能力，不拼接
Engine 与 Adapter 的内部字段。性能工具读取只读 `FrameDiagnostics` 快照；声明计数、耗时与
后端统计不再是可由调用方改写的 `Source` 状态。CI 的
`scripts/check-runtime-boundary.py` 禁止生产应用、宿主、可运行 examples 与性能 probes 重新
穿透这条边界。历史集成测试分批
迁往 `testing::Tester` 或同一稳定查询面；已迁移的 `backend-settings`、`launcher` 与
`services-demo` 测试也由边界脚本守卫。
Gallery 的 calendar、2048、mines、glass、markdown 与 wgpu 测试已全部按同一方式迁移。
`plico-wgpu` 后端测试也只读取 retained nodes、语义、shader diagnostics 与帧诊断，不再将
runtime 的 Engine/Adapter 当作渲染器测试接口。
Runtime 外部测试按功能分批迁移；焦点、字体、语义指示器、retained frame、滚动布局动效、
测试协议、toast、用户活动与虚拟表格宽度测试已进入同一边界守卫。
Alert dialog、deadline、系统显示偏好与 secondary-click 生命周期测试也已迁移；shader 存在性
直接从生成的 Scene 断言，不再读取 Engine 声明树。
Component kit、hover 与 range-slider 测试也已进入守卫。Collapsible 的挂载、裁剪和退场从
retained layout 与语义快照验证；hit-test 工作量通过类型化只读快照暴露，不泄漏 Adapter 元组。
固定／可变虚拟列表的稀疏挂载、锚点、sticky header 与 follow-end 测试也只读取 view 和
retained placed nodes，并通过 `Source::update` 驱动业务状态。最后一组 `adapter_work` 缓存与
增量测试也已改读统一的 `FrameDiagnostics.backend`、retained nodes、语义和 shader 诊断；
runtime 的全部外部集成测试已进入同一边界守卫。
Desktop 测试开始按同一原则迁移：absolute/backdrop/font/rich-text/retained-frame、组合按钮、
route menu、材质与滚动裁剪首批只使用 `Source` 查询、更新和统一诊断快照。直接验证 renderer-free
`Engine::frame` 的核心布局测试仍可独立使用 Engine，不经过 Source，也不属于边界穿透。
第二批覆盖 atomic compact metrics、feedback motion、玻璃像素/交互、native surface、scene layer、
密码输入与保存按钮稳定性。密码声明快照的核心保密断言保留在 `plico` Engine 测试；desktop
只验证宿主可观察的 IME、剪贴板与 retained paint，避免重复暴露声明树。
第三批覆盖 grid/flex 布局、平滑滚动、样式几何和图标缓存。SVG 与 WGSL 资源错误都通过只读
diagnostics 查询，业务状态统一经 `Source::update` 修改；独立验证序列化声明的测试直接使用
renderer-free `Engine`，不再借 `Source` 穿透运行时实现。
随后将时钟、对齐、基础滚动、结构增量同步和 SVG 资源生命周期也迁入守卫。宿主级 flex 测试
通过 retained paint 标记定位实际布局节点，不要求公开 key→Entity→Taffy 的内部映射；专门验证
Engine/Adapter 契约的后端测试仍可直接组合二者，与应用侧 `Source` 边界分开。
Capability、组合按钮、calendar、toggle 与 shader transition 测试同样只依赖语义快照、retained
paint、帧诊断和业务 view。语义焦点使用快照自己的稳定 ID，不将内部 `Entity` 映射泄漏给
应用测试；shader 动画采样也不再直接读取 Adapter registry。
批处理、布局复用、虚拟列表和 GPU shader 测试也已进入边界守卫。批处理仍通过 `BatchStats`
验证通知合并和声明提交次数，虚拟列表通过 retained node identity 验证复用；shader 声明的 JSON
往返由独立 Engine 测试承担，窗口路径只验证实际像素、资源诊断和增量帧工作量。
按钮状态、slider、style motion 与跨段文字选择也只从业务 view、语义、retained paint 和诊断
观察行为。Sidebar 的焦点选中测试以语义 bounds 关联最终 paint，不再读取 Engine 声明节点；
文本选择统一通过 `selected_text` 查询，保留复制、反向拖选、重声明和卸载覆盖。
Popover、search input 与 tooltip 的 overlay、焦点、IME 和退出动效测试也已迁移。禁用 popup
通过最终语义树不出现 dialog 验证，而不是读取内部 anchor 声明；tooltip 继续覆盖真实 GPU 像素、
延迟唤醒、modal 内 Escape 优先级和 retained scene 清理。
Retained sampling 与 presentation motion 测试现只依赖 `FrameDiagnostics`、语义、visual bounds 和
retained nodes。语义-only 更新通过最终语义变化且 paint/layout/flatten 工作量为零证明，不再公开
Engine change bit；idle reuse、手动 declare、失败重试和局部 presentation traversal 覆盖保持不变。
Scroll presentation 的平滑/直接滚动、虚拟行挂载、viewport observation、事件前采样与 scene reuse
测试也已迁移。时钟采样通过 event preparation 后的实际 presented offset 证明，不再读取
`Engine::time` 内部状态；scroll observation 的核心声明契约仍由独立 Engine 测试覆盖。
Select/menu 与 tree keyboard 测试也已迁移到语义快照。稳定 option ID、reorder 后焦点、长列表
滚动，以及 tree/accordion/sidebar/radio/rating/stepper 的方向键与 tab-stop 行为都不再依赖
Engine/Adapter 字段；高亮画质仍从 retained paint 验证。
Incremental 测试也已切到统一帧诊断：1000 节点稀疏 paint/layout patch、声明失败恢复、manual
declare、共享 scene cache 不可变性和零 placed-node clone 的统计断言均保留，不再读取 Adapter 字段。
Modal 综合测试也已迁移：portal clip escape、modal root、焦点陷阱、嵌套关闭、IME、backdrop、
小窗口滚动、退出冻结和 reduced motion 均从语义与 retained presentation 验证。Overlay 与 dialog
panel 的单一 entrance progress 通过 retained 层级和最终几何关联，不公开 Engine/backend ID 映射。
最后的 Gallery 综合测试也已进入守卫：真实指针/键盘、主题、路由、工作区持久化、全页面布局、
spring 和错误恢复均只依赖稳定查询面。进度控件按 `ProgressBar.numeric_value` 验证，不要求视觉
百分比文本重复进入可访问性树。至此 desktop 外部测试不再穿透 Source 字段。
`Source` 的 Engine、Adapter 与 view 字段现为 `pub(crate)`：runtime 内部 surface/testing 可协作，
外部 crate 无法访问。边界脚本同时守卫字段可见性、跨行链式穿透，并覆盖 desktop/runtime/wgpu
的完整测试目录；workspace all-targets 编译是第二道类型级检查。
投影器 `Adapter` 本身也只在 runtime crate 内可见；应用与 desktop 后端通过 `Source` 工作，诊断只
暴露不可变的 `BackendStats`。需要直接验证投影器代际身份的测试与实现放在同一内部模块。
`plico-desktop` 不再通配重导出 runtime；它显式列出启动、测试和高级宿主所需 facade，避免 runtime
新增实现类型时静默扩大桌面公共 API。诊断类型从 runtime 根完整导出，公开字段没有不可命名类型。
依赖边也按这一分层收紧：应用不再直接依赖只经 desktop 使用的 runtime，runtime 不保留未使用的
`slotmap`，renderer 不保留空的 WASM 依赖。目标平台过程宏隐式使用的 `windows-core` 与
`wasm-bindgen-futures` 明确登记为 machete 例外；交叉 target 编译守卫它们不能误删。
依赖检查禁止核心类型、文字、渲染器、应用服务和窗口宿主反向依赖上层。
`plico-app-host` 不直接依赖 MessagePack 编解码器。用于验证跨层契约的测试依赖放在
`dev-dependencies`，不改变生产构建图。
交互返回值沿用 MyGO Element 的查询语义：`clicked()`、`changed()`、`submitted()`、`focused()` 等
读取不可变帧快照，事件 flags 不作为可构造的 public fields；`inner` 等结构型 payload 仍可直接取得。

## 当前实现

```text
TreeView / TreeServiceApp → Ui + owned builders
                              ↓
             Tree → 保留节点、布局、文字与动效
                              ↓
             TreeSource → Scene → 原生或浏览器宿主
```

桌面应用通过 `plico_desktop::run_tree(view, options)` 启动。`TreeView` 提供声明、
主题与宿主事件钩子。需要类型化服务时直接使用 `plico_app_host::TreeServiceView`，
或开启 `plico-desktop` 的 `app-host` feature。`TreeServiceView` 在声明稳定后投递命令，
可使用普通 Rust 值作为快照和消息。

[桌面更新 SDK](../crates/plico-updater/README.md) 通过独立的 `plico-updater` crate 按需引入。
Anvix 负责打包、生成和还原差分，SDK 负责校验签名、切换下载源、暂存、安装、重启和回滚。
应用在宿主工作线程运行更新任务，自行控制提示、检查策略、安装前的业务处理和启动成功确认。
默认桌面宿主不依赖更新 SDK，SDK 也不依赖窗口或渲染器。

`TreeSource` 提供共用的 `FrameSource` 契约。`plico-renderer` 定义场景和文字接口，
`plico-wgpu` 执行具体的 GPU 绘制。拆分式 WASM 走 `apps/web-demo` 的独立协议。
v1 的 `Engine`、`UiContext` 与 `plico-runtime` 仍服务于旧宿主、投影实验和回归测试。

## 身份与存储

`#[component]` 生成静态调用点 key。动态列表使用业务 key，固定声明可按顺序匹配。
Tree 在同一父节点和身份作用域中按 key 与类型复用节点。重复 key 会拒绝提交。
跨父节点移动会重新挂载并分配新 `NodeId`。持久化数据使用业务 ID。
具体规则见 [声明位置与节点身份](identity.md)。

## 差异比较

声明一个节点时直接查找保留记录、比较属性，不需要先创建完整的第二棵重对象树，再调用通用 tree diff。新节点分配一次；文字接受 Cow，借用内容只在变化时复制；变化的 owned String 可移入。

子节点顺序稳定时，Tree 按原槽位复用节点。顺序或成员变化时，按 key 查找与提交孩子。

暂不引入通用 diff 库。只有当后端逐项 move/insert/remove 的代价值得优化时，再评估 keyed-list/LIS 算法；移动不能被误当成控件销毁重建。属性差异必须保留领域语义，例如颜色变化与字号变化的失效范围不同。

## 目标宿主模型：像 egui 一样嵌入

目标是共享 API、状态、交互、布局与文字语义，再向桌面宿主或 Bevy 输出可呈现的场景/绘制数据。宿主输入包括窗口尺度、输入、时间和唤醒；输出包括绘制、重绘需求、光标、IME、语义树和平台请求。

Bevy 是宿主集成目标，不强制把所有 Plico 控件映射成 bevy_ui Entity。使用 Bevy 原生 UI 可以作为另一条研究路径，但它会带来布局、文字与样式行为差异，不是当前优先路线。目前已有实验性 [Plico Bevy 插件](bevy.md)：复用 TreeSource、Taffy 和系统文字，与 Bevy 共享 GPU，在相机提交后合成 primary window 的透明 UI 纹理；多窗口和世界空间 UI 尚未实现。

布局引擎和 glyph 资源应位于可复用层；后端资源句柄不能反向污染 Ui API。不要现在就用一个巨大 Backend trait 锁死所有能力，也不要承诺抽象场景可以不经转换直接交给任意 GPU 后端。

## 集成边界必须验证的能力

输入坐标与 DPI、焦点与输入消费、IME 与剪贴板、多个 UI surface、时间和休眠、纹理/字体资源生命周期、渲染顺序、裁剪，以及宿主销毁时的清理。Bevy 集成还需要明确 system 排序和输入被 UI 消费后游戏系统能否继续处理。

核心不应被单线程 Rc 状态接口永久绑住。可以在独立运行时内部使用单线程数据，但与 Bevy Resources 和其他宿主状态的桥接应允许短期借用，不要求用户复制整份业务模型。

## 内置后端的维护方向

renderer/shell 及所需 Rust 依赖已复制到本仓库，目前位于 crates/plico-renderer、plico-shell 等 crate，不把外部 Wabou API 当作不可改变的边界。可以针对 Plico 调整测量缓存、场景片段复用、增量 paint、资源生命周期与嵌入呈现。本地 crate 已统一改为 Plico 名称，来源清单仍保留原上游名称；应按具体问题逐步重构，不一次重写已成熟的文字和平台实现。来源与许可见 backend/README.md。

## 开发主线

后续开发以 Plico 为主，原 Wabou 暂停迭代。所需 Wabou 模块直接复制进本仓库后独立维护，不要求先在 Wabou 实现，也不引入指向原 checkout 的 Rust path dependency。保留来源和许可证，不承诺双向同步。可选 Solid 对照工具仍可读取和执行原项目的已有产物，不在原仓库开发新功能。

## 当前开发模块边界

`gallery` 是普通静态 Rust 应用，组件状态的 MessagePack 往返验证只在测试中运行。`plico dev` 监听并重新编译同一个 executable，成功后重启，失败时保留旧进程。Tree、Taffy、字体和 GPU 资源随进程重建。需要跨重启保留的数据走应用自己的持久化。

Tree 的节点 arena 采用带世代的不透明句柄。Tree 使用共享 renderer 契约；窗口和 Bevy 宿主独立维护。JSON/TypeScript recipe 只描述应用定义的 preview 配置、交互和断言，不作为 Rust ABI 或任意 App 状态迁移协议。WASM host/UI 值协议是独立能力，不表示桌面动态加载仍存在。
