> 当前开发路径已迁移：桌面热重载、动态 ABI 与模块加载器已移除。使用 [JSON 场景预览与编译重启](preview.md)。下文旧实验中的热重载结论仅作历史记录。

# 实现状态与边界

## 节点编辑器

`plico-node-editor` 提供独立可复用的图模型与普通 immediate 组合界面：稳定 ID、类型化端口校验、
级联删除、序列化、节点拖动、画布平移、缩放、选择和点击式连线已实现。所有边合并为一个 SVG
绘制层，节点仍是普通 Plico 控件；Gallery 提供实际页面、recipe 截图和交互测试。拖线预览、框选、
剪贴板及撤销命令尚未实现，详见 [节点编辑器](node-editor.md)。

## 框架材质

`plico::materials::LiquidGlass` 和 `Elevation` 已提供声明式液态玻璃、接触/环境双层阴影预设；
容器自动定位材质背景，内容保持普通控件。Warden 与 Gallery 已消费公共 API，应用不维护玻璃 WGSL。
框架测试覆盖参数、关闭材质、reduced motion、paint-only 更新和 wgpu 折射像素。
启用玻璃当前需要 wgpu；关闭玻璃的纯色替代不依赖 shader。内置 Liquid Glass 已走 MyGO 风格固定 sigma、1／2／4／8 面积缩减与两轴 Gaussian 快路径；其他 backdrop shader 使用受最大 sigma 限制的通用预滤波金字塔。
背景采样材质合成继承祖先矩形裁剪与圆角遮罩；滚动、透明分组和裁剪离屏目标均有 GPU 像素回归，覆盖 100%／150%／200% 缩放。
wgpu 已按背景依赖局部失效，并将同阶段等尺寸副本合并为有界纹理数组，批量生成 mip；
普通 backdrop effect 已将 shader 与 clip/mask replacement 合为直接 framebuffer pass，不再为每个 pane
保留同尺寸 effect 输出纹理或执行第二次全区域合成；atomic layer 的独立输出路径继续按需使用 compositor。
全量／局部与独立／分组的逐像素对照及同进程 A/B 见 [背景架构实验](experiments/wgpu-backdrop-architecture.md)。
见 [Liquid Glass](liquid-glass.md)。

## 原生桌面服务

可选 `plico-desktop/desktop-integration` 提供声明式托盘菜单、菜单事件、
关闭后隐藏／恢复、Linux StatusNotifier 宿主探测和消失恢复、可点击系统通知，
通过 `EventLoopOptions::extensions` 接入 `run_windows` 的原生事件循环。
普通 NotificationShow effect 与可点击通知共享系统通知构造逻辑。
通知监听最多一个；应用拥有通知内容、偏好存储与业务动作。
已有独立桌面示例和框架单元测试；Linux X11/D-Bus 原生路径由独立消费应用回归。
macOS/Windows 原生与打包身份验证尚未完成，不包含开机启动、系统锁屏或账户服务。
详见 [桌面集成](desktop-integration.md)。

## 窗口状态、激活与文件监视

`WindowOptions` 支持初始位置、最大化和无边框全屏，`WindowCommand::SetFullscreen` /
`ToggleFullscreen` 可在运行时切换，`WindowMetrics.fullscreen` 向应用报告当前状态。
`WindowStatePersistence` 保存普通尺寸、外框位置以及最大化／全屏标志，关闭和退出时原子写入；
旧的仅含尺寸的 JSON 仍然兼容。`EventLoopOptions::persist_app` 在应用数据目录恢复
`window-state.json`。

无系统标题栏窗口已按平台拆分外框：macOS 使用 Core Animation continuous corner 与
AppKit shadow；Windows 保留 Win32 sizing/system-menu style，使用 DWM shadow 和 Windows 11
系统圆角；Linux 可选纯 Rust/wgpu CSD margin、阴影和连续轮廓。`has_shadow` 是显式窗口
契约，透明 overlay 默认关闭；运行时 decorations 切换同步 Windows/Linux frame。
Linux 有实际 wgpu 像素回归，Windows GNU/MSVC 已交叉编译，macOS/Windows 真机外观与
Windows Snap UI 尚待物理平台验收。详见 [窗口轮廓](window-corners.md)。

### 原生背景模糊与窗口玻璃

运行 `cargo run --locked --profile ci --example window_glass`，将示例拖到有文字的窗口上方。
切换 **Opaque background** 对比实色与玻璃，拖动音量滑块观察应用内折射。

- `WindowOptions::new().background(WindowBackground::Blurred)` 在 KDE Wayland 上通过 KWin 协议请求整窗模糊，
  其他 Wayland 合成器交给 winit 请求标准背景模糊协议。Windows 11 22H2 及以上请求 DWM Desktop Acrylic，
  `Mica` 和 `MicaAlt` 分别选择主窗口和标签窗口材质。合成器及系统设置决定实际效果。
- macOS 使用同一个 `Blurred` 选项。AppKit 的 `NSVisualEffectView` 使用 `BehindWindow` 和
  `Sidebar` 材质，位于 Metal 画布和 WebView 下方，随窗口大小和激活状态变化。
  系统开启“降低透明度”时示例使用实色。macOS 目前仅做 Rust 交叉检查，尚未实机验收。
- `run_tree(view, options)` 自动接入系统时钟，非实色窗口保留清屏透明度。使用自定义源时可用
  `TreeSource::with_clock(view, clock).with_transparent_background()`。根容器使用透明或
  半透明背景；不透明的全窗填充会遮住系统材质。
- 面板使用 `.material(LiquidGlass::window())`。应用内的内容参与 WGSL 折射，
  透明区域保留系统背景，`frost` 和染色控制遮盖程度。桌面像素只由系统合成器处理。
  普通 `LiquidGlass::regular()` 保持原有的不透明面板输出。关闭透明效果时应同时给根容器绘制实色背景。

在 Wayland 桌面运行 `scripts/test-window-glass.sh`，用嵌套 KWin、mpv 棋盘格和 Spectacle
对比模糊开关前后的窗口像素。脚本还依赖 qdbus6、ImageMagick 7、dbus-run-session。
KWin 6.3.6 下已验证带系统标题栏的窗口。透明度和应用内折射另有离屏像素测试。

原生调用集中在 `plico-shell::window_backdrop` 内，KDE 使用 `wayland-protocols-plasma`，macOS 使用 `objc2-app-kit`，Windows 使用 `windows-sys`。
绑定版本由 Cargo.lock 管理，Anvix 打包应用时无需额外生成绑定或复制系统动态库。

Windows 通过 MSVC 交叉编译。Windows 11 22H2 以上的交互式桌面可用下列命令检查
DWM 是否接受 Acrylic 及客户区扩展请求。开启系统透明效果，保持示例窗口在前台且无遮挡。
最后一个测试会在示例背后放置黑白条纹，检查粗略明暗对比仍在、细条纹对比衰减。
测试仅读取窗口上方一条带状区域内的采样点，不保存桌面截图。该检测尚未在 Windows 实机验证。

```sh
bun run test:rust -p plico-shell --no-default-features --lib -- native_acrylic_accepts --ignored --test-threads=1
cargo build --locked --profile ci --example window_glass
cargo test --locked --profile ci -p plico-shell --no-default-features --test window_glass -- --include-ignored --nocapture --test-threads=1
```

剪贴板在原有文本 effect 之外增加 `ClipboardReadContent` / `ClipboardWriteContent`：
读取时返回可用的文本、HTML、RGBA 图像与文件列表；写入按文件列表、图像、HTML（带纯文本
回退）、文本的顺序选择平台能承载的最丰富表示。

`FileWatcher` 封装 notify 的平台后端，在通知线程中入队并通过 `WakeCallback` 唤醒事件循环；
应用调用 `drain` 消费创建、修改、删除、重命名事件，不轮询文件系统。

`AppActivation` 从启动参数提取已声明的 URL scheme 与文件关联参数，
`SingleInstance::acquire` 使用按用户隔离的本地套接字：首个进程持有监听并在后台接收，
后续进程转发自己的激活后返回 `Secondary`，由宿主决定退出。URL scheme／文件关联的
系统注册、原生应用菜单栏和原生右键菜单执行器仍未实现。

## 原生显示偏好

macOS 监听 NSWorkspace 辅助功能偏好，Linux 在后台共享 portal Settings 连接并监听变化。
减少动画和高对比度接入共享 WindowMetrics / DisplayPreferences，应用不保存系统偏好；
Linux 还兼容 portal 暴露的 GNOME 动画、主题与高对比度设置。没有绘制期系统查询。
Linux 协议与关闭生命周期经私有 D-Bus mock 服务验证；真实桌面后端、异步首帧、
portal 不可用及未实现选项的边界见 [Linux 对照](linux-mygo.md)。

## 默认圆角

Rust Style、renderer Paint 与低层阴影便利接口的默认 corner_smoothing 已设为 1，控件、布局和阴影统一采用连续圆角，半径数值不变；完整圆形与胶囊会自动保持精确圆弧。
显式 0 保留圆弧；正圆与完全圆角胶囊在 CPU 与玻璃 WGSL 均保持精确圆弧，不变成方圆形。
默认／serde／显式覆盖、几何与 GPU 圆角和裁剪回归已覆盖。

## 默认视觉规范

默认 theme 已采用 4 point 网格、30/36/44 控件高度、10/14/18 控件／panel／surface
连续圆角和 14/16/18 偶数图标尺寸；compact 保持同一网格而使用 30 point 控件。
输入框静止与 hover 边界强于普通按钮 hairline，focus 才使用 accent。普通组件不默认投影；
popover 和 dialog 使用各自圆角以及 contact + ambient 两层浮层阴影。按钮按压在宿主层执行
0.97 paint-only 缩放，整行控件使用 0.98，不改变布局和命中。
这些约束参考 CUI revision `6e6b35326f655405822fcf863fac0d3bb35bb787`，来源与后续
动效收口清单见 [默认视觉规范](design.md)。尚未完成的 100/180/280/320/340/160 ms
用途化动效不能视为已实现。

## MyGO 材质继续迁移

新增 `LiquidGlass::regular()` / `clear()`、`GlassStyle` 与 Clarity。Regular 的明暗 tone
随 theme surface 变化，大面板清晰度不会削弱小控件；旧 default/Custom 保持兼容。
禁用玻璃按钮改用主题 fallback，减少无交互背景采样并保持可读性。
Gallery Effects 提供三种模式、清晰度和控件示例；材质参数、GPU 像素与交互测试已覆盖。
交互玻璃的按压外扩／悬停过渡已接入通用 shader scalar transition 与 paint_outset；原生输入、GPU 像素、焦点、裁剪和 idle 有回归。
新增 `.inset_shadow(BoxShadow)`，在背景上绘制模糊孔洞的补集，并沿连续圆角和祖先 clip 限制范围。
wgpu 内外阴影现已沿连续 caster／孔洞求 Gaussian coverage，显式圆弧和正圆／胶囊继续保留。
CPU 轮廓积分、1/1.5/2 倍缩放、中间平滑度、零 blur、裁剪与 damage 有 GPU 回归。
内置玻璃已接入固定 sigma、面积缩减和两轴 3σ Gaussian 快路径，workspace 跨帧复用；
ScrollEdge、BackdropBlur 与通用回退继续使用预滤波金字塔＋残余 Gaussian 核。
依赖范围按实际或声明的最大 sigma 与 DPI 截止，并有颜色／透明度／奇数尺寸／裁剪／LOD 连续性回归。
后续特效质量与性能验证统一以 wgpu 为准。

## 已退役 C# 实验迁入 Rust 的能力

已补齐 progressive BackdropBlur / 四方向 ScrollEdge、前景 `.blur` / `.no_shadow`、
Tone 与 Info 语义色、chip/tag、有界分页、alert/notification、empty_state 和 native-clock skeleton。
Rust Gallery 新增 Component kit 与圆角对照页；玻璃和 opaque fallback 继承容器的连续圆角。
原本位于 shared Rust 后端的文字、滚动、阴影和缓存优化继续共用，未重复实现。
旧 C# package、Gallery 和跨语言 ABI 已从当前源码树移除；这些能力现在只有 Rust 公共入口。
详细迁移矩阵与边界见 [迁移记录](experiments/csharp-mygo-rust-migration.md)。

## 当前主线

应用通过 `TreeView` 声明界面，使用 `TreeSource` 接入宿主。组件、节点身份和状态入口见
[Tree 文档](tree.md)。`Router::show` 负责导航页面的身份与保留。
旧 Engine、`UiContext`、`plico-runtime` 和 Rune 实验已移除。2048 由 Gallery 维护。
Gallery 的组件脚本测试使用可选的 Bun/N-API 测试包，复用 Rust 语义测试驱动，
从 Rust 导出同步生成 TypeScript 类型。用法见 [确定性应用测试](testing.md#bun-component-tests)。

声明层 scalar motion 已对照 MyGO channel 模型接入 `animate`、`animate_with`、
`animate_to`、`spring`、`jump`、`velocity`、`settled` 和 `loop_progress`。channel 按当前
元素、组件 scope 与 key 保存，卸载释放；curve→spring 与拖拽→spring 保留速度，支持
delay、解析弹簧、reduced-motion 和 non-spatial 例外。Gallery sidebar、Motion spring
与液态搜索已迁移，不再由应用保存 `plico::Animated`。

`collapsible` / `accordion` 复用同一 scalar channel 与稀疏布局尺寸反馈：展开面板先透明测量
真实内容高度，再以 200ms ease-out 裁剪；关闭期间保留节点但禁用交互并从语义树隐藏，结束后卸载。
reduced motion 直接挂载／卸载，不增加应用侧动画状态。

`number_input` 复用原生编辑器的 opt-in navigation 通道处理 Up/Down，焦点边沿由声明态记录，
因此离开输入框时可恢复／格式化暂存文字；按钮和键盘共用按 step 小数位取整的有界更新路径。

只读数值组件通过组合容器上的共享 `semantic_range` 写入名称和 `NumericRange`；`meter` 与
`progress` 因而向原生无障碍桥暴露 role、min/max/value，而视觉仍由普通 Rust children 组合。

原生输入的 find-navigation 模式把 Escape、Shift+Enter、Primary+G 与 F3 转成声明响应；
`find_bar` 复用它完成关闭和双向循环跳转，首次自动聚焦时全选旧查询，匹配计数使用 status 角色。

区间滑块保留共享轨道绘制，但结构上是命名 group 加 minimum/maximum 两个真实数值控件；
两个 thumb 分别参与 Tab、键盘和无障碍数值操作，轨道按最近距离选择并聚焦对应 thumb。

`plico-app-host` 通过 `TreeServiceApp` 和 `TreeServiceView` 把类型化宿主服务接到 Tree。
框架已移除旧声明引擎、`UiContext`、`HostView` 和 `plico_runtime::Source`。
应用使用 `plico_tree::Ui` 声明视图，并由 `TreeSource` 驱动。

应用直接持有普通 Rust 状态。局部状态使用 `Ui::local`，动态列表使用业务 key。Tree 保留布局和绘制缓存，并支持局部重绘。

## 已实现

- 普通 Rust 函数、调用点身份、动态业务 key、受控输入和事件稳定化。
- 保留节点、属性变化 journal、节点/结构删除与布局/绘制/语义失效。
- Tree 以业务 key 保留节点身份，按布局、绘制和语义的变化范围更新。
- 语义 `Arc` 快照与节点自身记录缓存、placed preorder 的 hit-testing 子树包围盒剔除；`HitTestDiagnostics` 提供只读 rebuild/check/pruned 计数，不公开 Adapter 缓存结构。动态 modal/tooltip/portal 上下文仍逐次计算，ButtonBase/ComboBox 不进入节点缓存。wgpu 窗口消费 retained Fragment 并跟踪局部 damage。
- `plico-tree` 的 allocations 示例验证 2 万节点场景第二次声明及之后的无变化、颜色变化和同容量文本更新均无分配。计数范围是声明阶段。
- Taffy 布局、系统文字与 Parley 后备排版；字体、选择复制、输入法和 SVG。
- 普通文字默认不额外几何加粗，保留 hint 与真实字重，避免淡边；显式扩张按实际扩张量收紧轮廓容差，避免直边变斜。Linux 默认优先 Noto 中英文字体栈，保留应用字体覆盖能力。
- hinted 字形在轮廓缓存插入时精细离散化，减小小字号曲线的局部粗细误差；当前通过本地 Glifo 补丁实现，无 hint 与位图字体不受影响，仍存在亚像素采样导致的局部覆盖率变化。
- Gallery 的布局、控件、动画、2048、[Mines 扫雷](../apps/gallery/docs/mines.md)、流式 Markdown 与应用内毛玻璃。
- Vello 样式按钮的宿主交互权重：hover/press 颜色、焦点环和禁用透明度；支持打断、reduced motion 与闲时停帧。
- [显示范围与裁剪](visibility.md)：Tree 按实际视口和祖先裁剪判断可见性，固定行和混合行高列表只挂载视口附近的行。
- 宿主直接绘制 retained 状态，干净帧和纯表现帧不必导出全量节点。
- 普通 main.rs + lib.rs、静态编译重启、JSON 场景离屏截图与宿主服务桥。
- [窗口内快捷键](shortcuts.md)：`TreeView` 和 `TreeServiceApp` 支持完整键盘事件、显式作用域 action 表和冲突检查。
- [可选系统全局热键](global-hotkeys.md)：plico-native 管理注册与状态，shell extension 负责唤醒和注销。X11 后台触发/冲突/释放已实测，Windows/macOS 通过交叉编译；Wayland portal 已接入并编译，但真实桌面授权与 activation token 聚焦尚未验收。
- usage-rs CLI、plico fmt、应用目录选择与 dev/run 分离。
- plico icons add/check：应用拥有选择集合、生成 Rust、清单和许可证，核心仅内置四个控件图标。
- launcher、terminal、services-demo；编辑器和 WASM 入口保留。

- [历史 Skia / Vello 对照实验](skia.md)：仅保留已完成实验的测量与结论，不再对应可构建 package。

## 同步组件的 local state 与宿主任务

Tree 的 `Ui::local` 在声明时提供局部状态，随节点卸载而释放。
`Ui::persisted_state` 使用显式名称，跨卸载保留。宿主可导入或导出 MessagePack 检查点。
`plico_dev::tasks::Task` 封装宿主 Future 的结果、唤醒、替换与取消；执行器及服务快照
仍由应用提供，不让 Future 进入 UI 状态。TaskService 提供单任务服务协议，
UI 可用 services.task().status() 匹配状态并发送 start/cancel/reset。见 [说明](local-state-and-tasks.md)。

## 当前代价和限制

`Ui::memo` 可以跳过依赖未变化的子树声明。布局约束发生变化时仍可能扩大重排范围，
布局、Scene、语义和命中测试分别维护缓存。
WASM 作为浏览器宿主与独立 UI 模块的交付路径保留。旧桌面热替换结果见
[历史实验记录](hotreload-protocol.md)。
[LVGL 后端实验](lvgl.md) 使用 lightvgl-sys，提供原生控件映射、对象复用与事件回传，
不是完整后端。ESP32-P4 / ESP-IDF 已有上板验证，范围见 [P4 实验记录](p4-counter-measurements.md)。
Bevy 已有实验性 primary window 覆盖层插件，见 [Bevy 接入](bevy.md)。尚未支持 no_std，也不承诺其他 ESP32 型号。

## 验证入口

```sh
cargo check --workspace --all-targets
cargo test --workspace --all-features --exclude plico-lvgl --exclude lvgl-esp32p4
cargo run -p gallery
cargo plico new /tmp/my-app
cargo plico dev /tmp/my-app --no-watch
cargo plico icons check --output apps/gallery/src/icons_local.rs
cargo plico icons check --output crates/plico-example-icons/src/lib.rs
```

具体行为和局限见 [文档索引](README.md)、[声明模型](declaration-model-choice.md)、
[帧调度](frame-scheduling.md)、[增量更新](incremental.md)、[缓存](cache.md)、
[宿主服务](host-services.md)、[历史热重载实验](hotreload-protocol.md)。
测试、截图和性能数据只代表对应版本与配置；reports 下的本地产物不提交。

## 本次清理验证（2026-10-23）

删除实验后，workspace all-features 测试共 606 项通过，workspace all-targets 编译通过。
通过 plico new 创建的独立项目已完成静态入口编译和 headless 场景执行，
点击 Increment 后业务状态从 0 变为 1，后续帧保持 1。
依赖锁文件已清除 Rune、reactive_graph、Sycamore 及仅供旧实验使用的依赖。



## Optional native text

[`plico-text`](../crates/plico-text) provides shared paragraph and editing geometry
contracts. Its standalone `TextSystem` shares native layout and raster caches
without requiring a window or GPU. Desktop wgpu hosts use Pango/Cairo, CoreText or DirectWrite with
`system-text`. The renderer retains its portable Parley path. See
[native text](native-text.md) and [vertical text](native-vertical-text.md).

## Widget input capabilities

Implemented static `Kind::capabilities()` without per-node storage. Focus, Tab navigation, activation, text selection/editing and numeric editing are independent. LVGL rejects unsupported controls before mutation and remounts native subtrees on class changes. See [capability contracts and validation](widget-capabilities.md). The unused coarse `KindFamily` compatibility API has been removed.

## Damage tracking

wgpu 使用 retained Scene damage 与呈现缓存跳过不变工作；局部重绘范围保持保守，
不会承诺每个 leaf 的最小矩形。文字、stroke 与 atomic Fragment 部分相交时扩展到完整边界；
the strict Immediate 240-frame settings probe and repeated-input raster matrices
match full redraws exactly, at a measured coverage/raster cost. Nested Fragment AA
also passes CPU and Intel Vulkan pixel comparisons including resize. Explicitly
supplied damaged regions remain the caller's responsibility, and the
reduced dirty-clip probe stays an ignored diagnostic. Vello's preserved-target partial
clear probe passes, while its normal window renderer remains unchanged. See
[measurements and limits](performance.md).

## 国际化

`plico-i18n` 提供 Fluent 消息和裁剪后的 ICU4X 数字/日期数据；核心通过短期借用的 `localized` scope 继承语言。Gallery 可切换中英文，并包含国际化演示页。详见 [i18n](i18n.md)。系统语言探测和自动 RTL 布局尚未实现。

## Wabou gallery 对照页

现有 gallery 增加 Data table / Tree navigation：从本地 Wabou 迁移项目数据、筛选/排序/选择与树形展开/选择交互。使用普通 immediate 函数和组件级持久状态；中英文、窄窗口和键盘输入有离屏/语义协议验证。表头与滚动行共享 Grid 列定义。树形页是按钮组合示例，不是完整 ARIA Tree 控件。来源和许可证见 `apps/gallery/reference/README.md`。

## Experimental wgpu quad renderer

`plico-wgpu` independently draws physical-pixel rounded rectangles, vertical gradients,
inside borders, hard rectangular clips and runtime-loaded WGSL materials. The
headless example compares identical quad inputs against Vello at four scales.
It also supports Linux Pango/Cairo text, ordered shape/text draws, bounded glyph
cache recycling and a GPU-only winit window demo. It supports analytical shared paint and an optional `plico-desktop/wgpu` host path.
Default shared-scene damage replay (`PLICO_WGPU_DAMAGE=0` disables it) preserves its color
target and skips unchanged presentation; local GPU pixel-oracle tests and an Xvfb
window exercise pass. A controlled [Linux damage benchmark](experiments/wgpu-damage.md) now records local GPU gains and a scrolling CPU regression; broader application performance and physical-display verification remain pending.
`plico_renderer::FrameBudgetSample` reports per-frame prepare/upload/encode/submit/wait CPU
time, upload bytes, instance and draw counts, and optional root-encoder GPU
timestamps (`PLICO_GPU_TIMER=1`). The shell HUD and the offscreen `--frames`
capture expose it; definitions and measurement caveats are in
[performance](performance.md).
New-image GPU mip chains are encoded ahead of sampling but submitted together
with the successful frame; an abandoned surface frame retains the pending work
for retry instead of issuing or forgetting a hidden upload submission.
Backdrop snapshots and same-stage arrays reuse exact-specification GPU textures
across ordered frames while remaining exclusive within a frame; idle cache trim
releases the pool.
Backdrop mapping/composite uniforms likewise use a device-aligned frame arena;
stable frames update retained buffers rather than creating two buffers per glass
draw, and atomic-group damage scissors share one entry.
Shared images share cached source textures across sampling bindings, with nearest/bilinear/Mitchell-bicubic premultiplied-alpha
sampling, independent pad/repeat/reflect axes and ordered batches. Affine image
geometry and image-filled/stroked paths use cached coverage with GPU source sampling; SVG
uses a cached resvg fallback. Static box backgrounds, continuous-corner borders, outlines,
overflow/widget/backdrop clips, scrollbars, text-selection rectangles, image destinations,
axis-aligned SVG destinations and rectangular strokes snap both physical edges independently.
Overlay scrollbars follow MyGO's split geometry: a 12-DIP edge-aligned track/hit lane contains
a centered 6-DIP thumb with two-DIP end gaps, so content padding does not shrink the hit target.
SVGs raster at that exact size; nonzero borders round to at least one physical pixel, and shadow
boxes plus inset-shadow offsets share the same device grid. This matches MyGO's small-icon and
control-chrome policy without snapping glyph outlines, animated transforms or arbitrary curves. Shared native WGSL
effect surfaces use the public shader widget, injected time and bounded local
damage; see [WGSL effect contracts](wgsl-effects.md). It is not yet a
complete Scene backend: solid/linear/radial/sweep gradient paths use a bounded tiny-skia
fallback, including affine linear-brush transforms and multi-stop primitive
fills/strokes; nested clip masks preserve native text drawing. Gaussian box shadows
and Gaussian filtered layers are implemented, with pooled GPU workspaces; general
filter graphs, non-default blends and
Windows/macOS text remain unfinished. Isolated source-over groups use cropped
GPU intermediates. Externally positioned glyph runs use shared memory-font
Cairo/FreeType rasterization, including normalized variable coordinates and
per-glyph/run affine matrices; editor and ANSI terminal fixtures display, with
editor insertion and terminal resize locally verified.
Geometric emboldening, stroke and non-solid glyph brushes remain unsupported. Single-line
editing uses Pango caret/selection geometry. Native paragraphs support
private application fonts and family aliases, and UTF-8
range overrides for size, weight, italic, line height and RGBA color, including
overlapping ranges with later-style precedence. Non-ellipsized line limits preserve
the original shaped prefix and constrain editing geometry; cross-paragraph ellipsis
remains unsupported. Actual input-method candidate-window
sessions and physical-display DPI transitions still need verification. See [experiment and verification](wgpu-backend-experiment.md).

## Renderer maintenance policy

`plico-wgpu` 是唯一桌面 renderer；原 Skia package、feature、窗口与离屏路径已经删除，
旧测量文档只保留历史结论。
The shared `plico-renderer` crate no longer owns wgpu devices, textures, bind
groups, pipelines or render passes. It retains the backend-neutral scene and
validated shader-effect contract; concrete shader execution lives in `plico-wgpu`.
`plico-shell` also no longer republishes renderer modules and scene/widget
types as a parallel facade. Its public surface is limited to window hosting,
extensions and desktop services; backend probes depend on `plico-renderer`
directly.
Runtime declaration errors have no retained side channel. Checked frame methods
return them to tests and non-window hosts directly; retained and combined
`FrameSource` methods, including event preparation, return a common
`FrameSourceError` to the native shell, which rejects the transaction through
its normal telemetry and initial-window path.
Hosts also have stable read-only queries for view state, retained layout,
semantics, selection, focus, theme and per-frame diagnostics. Declaration and
backend counters are exposed as a snapshot instead of mutable `Source` fields.
Runnable examples and performance probes are guarded against direct
Engine/Adapter/view field access; legacy integration tests remain the staged
migration boundary. The backend-settings, launcher and services-demo integration
suites are migrated and guarded test groups.
The complete Gallery integration suite is also migrated and guarded.
The plico-wgpu backend suite now uses retained/runtime queries rather than
Engine or Adapter fields and is guarded by the same boundary check.
Nine plico-runtime integration fixtures covering focus, fonts, semantics,
retained frames, motion, protocol input, toasts, activity and virtual tables
are migrated and guarded; the remaining runtime fixtures are staged next.
Alert-dialog, deadline, display-preference and secondary-click fixtures are
also migrated; scene assertions replace declaration-tree inspection where the
test is about rendered shader presence.
The Vello backend has been removed. `plico-vello`, the Vello WebGL2 browser
path and the `vello-compare` tooling are deleted; wgpu is the maintained desktop
renderer. The browser Gallery
uses wgpu (WebGPU adapter detection with WebGL2 fallback), with Canvas2D
ordinary text and a render-pass Gaussian blur on WebGL2. WebGL2 interaction
tests pass at 1×/2× DPI on Chrome SwiftShader; hardware WebGPU, rich text and
full IME are not yet accepted. See [browser scope](web.md).

`plico-render` now builds ordinary immediate views against an injected frame
clock and keeps one wgpu capture session warm across a composition. The public
frame surface includes shift/loop/sequence, piecewise interpolation, analytic
spring sampling and sampled motion blur. PNG sequences and H.264 MP4 / VP9
WebM are implemented; video frames use `ffmpeg-sidecar` without its automatic
download feature. The verified 1280×720 example produced exactly 90 H.264
frames at 30 fps. This path still performs GPU readback before the raw RGBA
stdin pipe; native hardware-encoder textures, audio mixing and live preview
are not implemented.

The default Cargo features, automatic window/capture selection and new-app CLI
template use wgpu. Windows/macOS runtime acceptance remains a separate platform concern.

Shared Scene support in `plico-wgpu` is unconditional; the former `paint-scene`
feature has been removed. `--no-default-features` disables system text but retains
Scene preparation/rendering. `system-text` and `window` remain
independent options. Remove explicit `paint-scene` entries from consumer manifests.

wgpu windows now enable damage by default, following MyGO's default partial-redraw
policy. Damage covering at least half the target falls back to a single full replay;
smaller changes retain multi-rectangle replay and identical frames skip present.
The scrolling benchmark returns to full-render CPU cost while local GPU gains remain.
See [the baseline and post-fallback measurements](experiments/wgpu-damage.md).
