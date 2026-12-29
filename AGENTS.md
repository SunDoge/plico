# Plico 项目约定

- Plico 是后续 Rust GUI 开发的主仓库。原 Wabou 暂停开发；除非用户另行明确要求，不在原 Wabou 仓库实现功能、修复或提交改动。
- 需要复用的 Wabou 代码直接复制到 Plico 后维护，保留必要的许可证和来源记录。Plico 的正常 Rust 构建不依赖原 Wabou checkout，不引入指向它的 path dependency 或源码 symlink。
- 原 Wabou 可以作为只读参考；Solid gallery 对照脚本目前仍可使用其现有 CLI 和前端包。它是可选验证工具，不是 Plico 的开发或运行前提。
- 根目录是 Cargo workspace 和不发布的 examples package。共享类型位于 `plico`，声明 API、保留树和宿主无关运行时位于 `plico-tree`。完整应用放在 `apps/`。wgpu 是桌面渲染器，`plico-desktop` 提供窗口宿主，`plico-cli` 提供开发命令。
- 提交使用 Cocogitto / Conventional Commits，参见 docs/contributing.md。
- 设计目标、原实验结果与当前已实现能力要明确区分，参见 docs/README.md、docs/status.md。

## Rust UI 的四项设计原则

- **开发体验**。用普通 Rust 控制流组合界面。复杂组件推荐用具名的 `Props<'a>` 封装本次声明的输入，按需借用数据，用类型化返回值向调用方报告操作。简单控件可以直接传参。普通调用点自动分配身份，动态集合按业务 key 保持状态。Tyle 可用于集成测试，基础 Rust 应用不依赖脚本运行时。
- **运行性能**。目标为 120 Hz，常规交互以 CPU P95 4 ms 为预算。空闲时停止持续请求帧，绘制动画避免重复声明、测量和布局。先测量实际热点，再优化共享路径，保留视觉、输入和减弱动态效果语义。
- **编译成本**。分别关注冷构建和单文件修改后的增量构建。控制默认依赖、过程宏和泛型展开，重型公共算法优先放在非泛型实现中。可以使用类型擦除和动态分发，变更前后要对照成本。
- **产物体积**。按需编译重型依赖，按需绑定组件能力。用独立消费者检查最终链接结果，不能仅凭 Cargo 依赖树或全量 Gallery 推断最小应用体积。

修改共享 UI、依赖或渲染热路径时，按[架构文档](docs/architecture.md#rust-ui-回归检查)运行对应检查。提升预算须给出同口径前后数据与原因，不要通过跳过样本、关闭功能或放宽断言消除回归。

## 实现与验证

- CLI 参数解析统一使用 usage-rs，不引入 Clap 或自行维护完整参数解析器。错误处理使用 Snafu。

- 布局通过 `.show(ui, |ui| { ... })` 挂载。使用 `#[component]` 生成调用点身份，使用 `plico fmt` 格式化嵌套布局。
- 在仓库根目录使用 mise 运行测试，命令见[测试文档](docs/testing.md)。控件交互、参数组合、虚拟时钟和截图用例优先放入 Tyle Gallery 套件，通过 `mise run test:gallery` 执行。Rust 私有契约和原生平台断言使用 `mise run test:rust -- -p <crate>` 或对应平台任务。仅浏览器和配方的 TypeScript 测试需要 Bun。
- 开发中按改动 package 或文件运行 `plico fmt`；准备 commit／push 时，必须在最后一次源码修改之后运行与 CI 完全相同的 `cargo run --locked --profile ci -p plico-cli -- fmt --check`。这条检查之后若又修改 Rust／WGSL，检查结果立即作废，提交前必须重跑；不得把远程 CI 当作格式检查器。

- 应用实现 `TreeView`，运行时使用 `TreeSource`。类型化宿主服务通过 `TreeServiceApp` 和 `TreeServiceView` 接入。
- 应用持有普通 Rust 状态，Tree 保留节点、文字、布局和绘制缓存。动态列表使用业务 key。时间由宿主注入。
- 组件用普通 Rust 结构体和 `show(&mut self, ui, props)` 封装交互状态。随组件卸载的状态放在 `ui.local`，需要跨页面保留的状态由调用方持有。业务操作和副作用交给调用方处理。参见 [Props 与组件状态](docs/tree.md#component-props-and-state)。

- 从 `plico_tree::prelude` 导入控件，通过 `.show(ui)` 挂载。组合控件可由 `component_view` 返回 `Component`。应用宿主编辑器和终端等平台控件，具体渲染契约由框架提供。异步任务留在宿主，通过服务快照和消息回到 UI。

- reports/ 下的截图、日志与性能报告是本地生成产物，不参与提交；提交可重建脚本、测试断言与文档结论，文档不依赖生成文件链接。

- 开发使用静态编译重启与 JSON 场景预览（docs/preview.md）。桌面动态热重载、stabby ABI 与 cdylib 导出已移除，不重新引入。App 不强制序列化；预览状态采用应用定义的配置类型。WASM host/UI 拆分协议独立保留。

- 可复用的原生桌面能力（托盘、原生菜单、通知回调、窗口生命周期与事件循环唤醒）在 Plico 框架实现，经 plico-desktop 公开；应用只提供品牌资源、菜单与业务事件映射、通知内容和偏好持久化，不在应用重复实现平台后端。不得把密码库、SDK、SSH 审批等 GPL 应用业务搬入框架。

- 框架默认按需绑定可选重型能力。让启用能力的构造函数或 setter 绑定实现，轻量控件的共享声明、更新和绘制路径只调用已绑定的能力。优先复用 `BoundIcon`、类型化函数指针或已有服务接口，避免按控件拆 Cargo feature。运行时可切换的状态应保留所需能力。修改相关路径时对照 [Tree 设计原则](docs/tree.md#on-demand-binding)，在 Linux 运行 `python3 scripts/check-widget-linkage.py` 验证独立链接结果。

- Rust 控件与布局默认使用 corner_smoothing = 1 的连续圆角；不要要求应用逐个开启。显式 .corner_smoothing(0.) 保留圆弧选择，完全圆角的正圆／胶囊使用精确圆弧。

- 当前优先支持纯 Rust 路径；新渲染架构和公共 API 不以 FFI/C# ABI 兼容或跨语言验证作为交付前置。除非用户明确要求，不新增跨语言适配层。

- 遇到界面或桌面宿主问题，先查 MyGO 对应源码，再决定修复。控件交互、动效、玻璃合成、阴影和渲染缓存优先对照 MyGO 的现有实现，再决定 Plico 的适配；不要在已有成熟参考时从头设计。可直接迁移的代码保留许可证与来源 revision，通用能力沉淀到框架，以确定性 recipe 和相关性能断言验证。MyGO checkout 只用于参考，不成为构建依赖。

- MyGO 对齐工作把对应源码视为规格：优先逐项翻译组件结构、精确尺寸、状态、绘制顺序、交互和动效，不凭截图重新设计，也不为追求 Rust 风格另造一套近似 API。若 Plico 缺少表达该实现的通用能力，先在框架补一次可组合的基础 API，再翻译组件；不得用应用层特例绕过。
- MyGO 组件按完整组件族批量迁移。实现阶段通过 Tyle Gallery 交互测试和 Rust 私有契约测试验证结构、状态和交互，整批完成后再做一次统一视觉验收；不要为每个微小样式反复进行双语言构建和截图。性能优化与源码对齐分轮进行：先得到行为和视觉基线，再用测量结果做 Rust／wgpu 专属优化，优化不得改变已锁定的组件契约。
