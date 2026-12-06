# MyGO 全功能迁移

本轮固定上游版本为 `2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc`。以该版本的源码、测试和平台行为为验收依据。旧批次保留自己的来源版本，升级上游时单独核对差异。

## 范围基线

在该版本的 Git 树中，排除 internal、示例、测试数据、基准、脚本、模板和网站后，有 55 个包含生产 Go 源文件的目录。下表也纳入 JS 包、CLI 模板和分发工具。包数只用于检查遗漏；一个包可能包含许多独立功能。上游 docs 下的 127 篇 Markdown 是另一份交叉检查索引。

| 上游范围 | 本地证据与待办 |
|---|---|
| 根包、native、netproxy | 涵盖窗口、WebView、菜单、系统服务、文档生命周期、自动更新、网络代理等。按上游 docs/windows、app、documents、updates 和 native 逐项核对各平台。已有窗口或相同名称的 API 不能直接证明行为覆盖。 |
| ui 及 chart、command、editor、golden、markdown/parser、mobile、netimage、richtext、shader、video | [已有组件和差异](mygo-ports.md)。逐族验证布局、输入、焦点、动效、渲染和无障碍；另外核对专项包与主包的集成。 |
| transfer | 数据模型已有实现和回归，见下节。系统剪贴板与原生拖放尚未全面接入。 |
| audio 及 aac、flac、mp3、mp4、vorbis | 独立的 `plico-audio` 提供解码、波形分析、有界流与立体声混音。见下方音频实测范围。 |
| i18n、locales/ja、locales/zh-Hans、locales/zh-Hant | plico-i18n 已随库提供英语、日语、简体及繁体中文的 Plico 控件消息和裁剪后的 ICU 数据。日历预览可切换四种语言，Bun 验证月份导航与星期名。MyGO 编辑器等专用词条、消息格式、地区规则与工具链仍需逐项核对。 |
| ffi、JS bridge/runtime、绑定生成 | 待核对动态库、类型生成、IPC、权限及生命周期。 |
| cmd/mygo、packages/cli、项目模板、打包与分发 | 待按产物和目标平台核对创建、开发、构建、签名、打包与发布。 |
| plugins | 按 automation（含 CLI）、background、biometrics、camera、fetch、game（含 gamepad）、glass、imagepicker、loading、location、maps、permissionflow、preferences、purchases、push、render、sensors、sfsymbols、sqlite、terminal、updater（含 native）、videoplayer、watch、websocket 分开验证。已有同类控件的插件仍需核对宿主、权限、事件与清理。 |

## transfer

- 已实现有序数据项、同一项的多种格式、按接收方顺序选择格式、按需生成、每个快照独立缓存成功和失败、按格式物化、跨数据项读取，以及 URL 和本地文件转换。[实现](../crates/plico-platform/src/transfer/mod.rs) · [并发和边界测试](../crates/plico-platform/src/transfer/tests.rs)
- 原生拖放的接收方可在悬停时选择格式，并将收到的系统数据转成独立的 transfer 数据。[拖放接入](../crates/plico/src/native_drag/transfer.rs)
- 拖出端通过 `UiContext::native_drag_transfer(&data, options)` 注册数据。越过拖动阈值后建立独立快照；桌面宿主按目的应用的请求读取 text/plain、text/html、image/png 或 text/uri-list。仅枚举或直接取消不会执行提供函数。重复读取共用结果，新的拖动重新取值。[运行时回归](../crates/plico-runtime/tests/native_drag.rs) · [宿主回归](../crates/plico-shell/src/app/native_drag/formats.rs)
- 桌面宿主支持单独枚举剪贴板格式，查询不读取数据。Linux X11 已用独立剪贴板验证；Windows 和 macOS 的格式别名已做单元测试，仍待实机验证。
- Linux X11 提供 `EffectPayload::ClipboardClearIfOwned`，写入没有任何格式的 `ClipboardContent` 也走相同路径。在 X-Resource 1.2 支持的本地会话中，宿主原子核对进程所有权；同进程后续写入可清理，其他进程接管后原样保留。Wayland 暂未接入这个操作。验证方式为 `env -u WAYLAND_DISPLAY xvfb-run -a cargo test -p plico-shell --lib x11_clear_only_relinquishes -- --ignored`，需要 xclip。
- Linux X11 可启用 `plico-desktop/x11-clipboard`。用 `let (writer, host) = X11Clipboard::new()` 创建写入端，把 `Box::new(host)` 加到 `EventLoopOptions::extensions`。`writer.write(&data, on_release)` 为每次写入建立快照，GTK 在独立线程响应接收方的格式请求，同一快照的同一格式只生成一次。另一应用接管、应用重新复制、主动清空或事件循环退出都会释放资源，回调在 Plico 事件循环线程执行，可以再次写入。该功能依赖 GTK3/GDK X11，与 WebKitGTK 共用 GTK 线程。[Xvfb 跨进程回归](../crates/plico-shell/src/app/x11_clipboard/tests.rs)
- Windows 桌面宿主通过专用消息窗口写入文本、HTML、自定义格式、文件及 PNG／CF_DIBV5。条件清理在同一个 Win32 剪贴板锁内查询拥有者进程并决定是否清空。MSVC 交叉构建的测试在独立 Wine 10 桌面上验证了跨进程竞争、富文本、文件与透明图像。当前 macOS 的条件清理返回 `Unsupported`。MyGO 的 Darwin Clear 直接调用 `clearContents`。AppKit 公开的 `changeCount` 可用于观察所有权，但 `clearContents` 不接受期望版本，检查后另一进程仍能在清理前替换内容。[Apple changeCount](https://developer.apple.com/documentation/appkit/nspasteboard/changecount) · [Apple clearContents](https://developer.apple.com/documentation/appkit/nspasteboard/clearcontents())
- 待接入其他宿主的剪贴板所有权、保密标记、延迟读取、释放回调、失去所有权时的错误、Flush 及各平台的多项写入；拖放仍需接入自定义原生 MIME／UTI、各平台多数据项语义，并做跨应用实机验收。

## device.haptics

七种反馈已接入平台效果协议。Android 宿主调用系统触觉 API，桌面宿主按 MyGO 行为忽略该效果。运行时测试覆盖开关和滚轮的实际输入与去重。Android 已通过编译与协议测试，真机振感仍待验收，iOS 尚无对应宿主。

## ui/golden

Rust 端可用 `CapturedFrame::match_golden` 验证参考 PNG，Bun 的 GPU addon 暴露相同的比较。覆盖通道容差、超差像素占比、不同尺寸、半透明像素、显式更新和失败图。Gallery 的 Skeleton 有固定时钟、无文字的参考图。[用法与测试](testing.md)

## 运行时优化对照

- 对照 MyGO retained 分支 `38d58633` 的 `startMoving`，Plico 在动画槽位记录活动状态。启动、重定向和查询活动状态直接访问槽位，采样继续按激活顺序遍历复用的列表。结束帧仍通知调用方精确目标值，提前停止仍保持列表顺序。[动画槽位](../crates/plico-motion/src/lib.rs) · [基准](../crates/plico-motion/src/arena_profile.rs)

  Release 对照固定在 Intel Core Ultra 9 285K 的同一逻辑 CPU，按 ABBA 顺序运行，每轮预热 20 帧并计时 200 帧。每帧交替重定向 43 通道的样式动画，再推进 8 ms。128 个轨道的重定向 p50 从 2.76–2.89 µs 降到 1.81–1.86 µs，2048 个从 299.26–299.29 µs 降到 45.25–46.15 µs，8192 个从 4.58–4.59 ms 降到 0.233 ms。2048 个轨道的单独采样 p50 从 23.20–23.29 µs 增到 24.97–25.51 µs。基准覆盖动画存储的重定向与采样，应用更新、场景绘制和屏幕呈现另计。复测可运行 `cargo test --locked --release -p plico-motion --lib profile_bulk_style_retarget -- --ignored --nocapture`。

  运行时同时只在建立轨道时登记所属节点，并复用一次提取的布局长度和 RGBA 值。以 `cc6e586c` 为对照，独立构建两版并按 ABBA 顺序在同一 CPU 核各执行两轮。每轮交替测量 200 次更新目标和 200 次只推进动画，场景中的方块同时改变透明度和平移。128 个节点更新目标的 CPU 帧 p50 从 200–202 µs 降到 194–195 µs，2048 个节点从 5.67–5.69 ms 降到 4.55–4.61 ms。2048 个节点只推进动画时，p50 从 4.13–4.20 ms 降到 3.35–3.43 ms，p95 从 5.38–5.41 ms 降到 4.27–4.50 ms。采用常规同步时，动画帧仍同步 2048 个节点，阶段 p50 分别为同步 2.12–2.13 ms、后端几何更新 0.71–0.72 ms、Scene 编码 0.40–0.41 ms。测试断言动画帧跳过应用声明及 Taffy 求解，计时覆盖 CPU 至 Scene 编码，GPU 与屏幕呈现另计。复测可运行 `cargo test --locked --release -p plico-runtime --test style_motion_work -- --ignored --nocapture`。[整帧基准](../crates/plico-runtime/tests/style_motion_work.rs)

  对照同一 MyGO 版本的 `engine.tick`，Plico 在动画生命周期内识别只变更平移或透明度的轨道。当帧没有应用样式变更时，普通行、列和文字可直接更新保留的 Paint 及呈现失效区。改颜色、缩放、排版以及节点交互变化仍走常规同步。运行时验证了子控件命中和无障碍边界、透明度继承以及中途改颜色。wgpu 回归在 1.5× DPI 下对裁剪后的中间态、终点和回到原位逐像素比较。沿用整帧基准与 ABBA 顺序，对照仅有动画槽位和目标值复用的版本，2048 个节点只推进动画的 CPU 帧 p50 从 3.37–3.38 ms 降到 1.34–1.36 ms，p95 从 4.41–4.51 ms 降到 1.78–1.98 ms。同步阶段 p50 约 0.23 ms。更新目标的 p50 从 4.57–4.60 ms 增到 4.78–4.91 ms。[呈现更新](../crates/plico-runtime/src/adapter/sync.rs) · [像素回归](../crates/plico-wgpu/tests/style_presentation.rs)

- 按 MyGO 的滚动状态与节点身份分离思路，纯滚动保持原有节点槽位时复用滚动、节点和控件对齐索引，命中测试仍刷新几何。[滚动探针与回归](scroll-presentation.md#纯滚动帧复用节点索引)
- 对照 MyGO `124b01c7` 中深层指针查询复用命中遍历的做法，Plico 的 Tooltip 也复用已有子树和同级块的命中索引，按原绘制顺序选最前节点。共享元素飞行和多个绘制根沿用平铺查询。4,096 行滚动区在 Release 下交替计时 200 次，暖索引从指针坐标查到绘制节点的 p50 从 39.689 µs 降到 0.919 µs，p95 从 39.992 µs 降到 0.966 µs。计时覆盖候选查询，Tooltip 显示计时与布局另计。回归与原扫描比对遮挡、变换溢出、裁剪和实际提示文字。用 `cargo test --locked --release -p plico-runtime --lib profile_tooltip_visual_hit -- --ignored --nocapture` 复测。[命中遍历](../crates/plico-runtime/src/adapter/hit.rs) · [回归与基准](../crates/plico-runtime/src/tooltip/hit_tests.rs)
- 继续对照 MyGO `6f3236b0` 让滚轮共享深层命中路径的做法，Plico 在滚动区较多时用已有索引筛选滚轮目标与滚动条。滚动区少时直接查询，编辑器滚动条的优先级及共享元素过渡时的查询顺序保持原样。2,048 个嵌套滚动区的 Release 对照交替计时 200 次，每次查找滚轮目标和滚动条部件。两次查询合计的暖 p50 从 44.221 µs 降到 1.201 µs，p95 从 44.500 µs 降到 1.257 µs。计时只覆盖查找，滚动、布局和绘制另计。回归比较内外层滚动区、裁剪边缘、滚动条滑块和轨道的命中。用 `cargo test --locked --release -p plico-runtime --lib profile_scroll_port_targets -- --ignored --nocapture` 复测。[目标筛选](../crates/plico-runtime/src/scroll_motion.rs) · [回归和基准](../crates/plico-runtime/src/adapter/tests/scroll_targets.rs)
- 对照 MyGO `e577a4d7` 从命中路径驱动滚动条悬停，Plico 用已有空间索引查找指针下的所有滚动区，再与上一帧的活跃滚动条比对。嵌套与重叠的悬停仍独立记录，指针移出后继续保持正在拖动的滚动条。2,048 个嵌套滚动区的 Release 对照交替计时 200 次，指针在同一内层滚动区移动。判断显隐是否变化的 p50 从 79.491 µs 降到 0.788 µs，p95 从 85.776 µs 降到 0.929 µs。计时使用已预热的索引，只覆盖指针状态检查；每帧仍采样滚动偏移、范围和淡出。可用 `cargo test --locked --release -p plico-runtime --lib profile_scrollbar_pointer_changes -- --ignored --nocapture` 复测。[显隐状态](../crates/plico-runtime/src/scrollbar_visibility.rs) · [回归与基准](../crates/plico-runtime/src/scrollbar_visibility/pointer_tests.rs)
- 参考 MyGO `e577a4d7` 通过 `barsFadeAt` 单独调度滚动条淡出，Plico 维护可见、未固定滚动条的淡出开始时间。同一时间有多条时按数量记录；重新显示、拖动、移除或减弱动效时同步更新。4,096 个滚动条状态中仅 16 条待淡出的 Release 对照交替计时 400 次，同时询问当前是否需要一帧和下一次定时唤醒。合并成一次全扫描的基线 p50 为 4.052 µs，时间索引为 35 ns，p95 分别为 4.231 µs 和 45 ns。计时只覆盖调度查询。可用 `cargo test --locked --release -p plico-runtime --lib profile_scrollbar_fade_deadlines -- --ignored --nocapture` 复测。[淡出调度](../crates/plico-runtime/src/scrollbar_visibility.rs) · [回归与基准](../crates/plico-runtime/src/scrollbar_visibility/deadline_tests.rs)
- 在同一时间索引下，Plico 的淡出帧直接更新已到期的滚动条。当输入、滚动或呈现几何变动时，继续重新采样滚动区。2,048 个内层滚动区中只有一条滚动条淡出的 Release 对照交替计时 160 次。采样并写入透明度的 p50 从 33.069 µs 降到 92 ns，p95 从 33.983 µs 降到 104 ns。计时不含场景编码。端到端回归验证中间透明度、最终隐藏、每帧只访问一条滚动条以及淡出结束后停止请求动画帧。可用 `cargo test --locked --release -p plico-runtime --lib profile_scrollbar_fade_sampling -- --ignored --nocapture` 复测。[采样实现](../crates/plico-runtime/src/scrollbar_visibility.rs) · [回归与基准](../crates/plico-runtime/src/scrollbar_visibility/pointer_tests.rs)
- 参考 MyGO `e577a4d7` 的 `scrollBy` 直接更新目标容器，Plico 记录发生偏移写入的滚动区，并与当前呈现偏移比较。单个滚动区通过局部投影验证后，只校正该子树内的偏移；多区域滚动或存在布局变化时沿用完整校正。2,048 个内层滚动区中只滚动一个区域，Release 对照交替计时 200 次。定位变化与同步偏移的 p50 从 63.243 µs 降到 108 ns，p95 从 67.884 µs 降到 123 ns。计时范围为 CPU 偏移处理。可用 `cargo test --locked --release -p plico-runtime --lib profile_scroll_offset_sync -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归与基准](../crates/plico-runtime/src/adapter/tests/scroll_targets.rs)
- 延续 MyGO `e577a4d7` 按滚动区保存指示条显隐的做法，Plico 在已验证的局部滚动帧只采样变动子树内的滚动条，再更新子树外已到期的淡出。真实滚轮输入的回归与全量采样逐项比较偏移、范围、透明度和交互态。41 个滚动区中一条滚动、一条淡出，只访问两条。2,048 个内层滚动区仅滚动一条的 Release 对照计时 160 次，滚动条采样 p50 从 47.213 µs 降到 174 ns，p95 从 48.555 µs 降到 290 ns。计时从投影完成后开始。可用 `cargo test --locked --release -p plico-runtime --lib profile_scrollbar_local_projection -- --ignored --nocapture` 复测。[采样实现](../crates/plico-runtime/src/scrollbar_visibility.rs) · [回归与基准](../crates/plico-runtime/src/scrollbar_visibility/pointer_tests.rs)
- 参考 MyGO `e577a4d7` 的 `layoutBox` 和 `reuseBox` 复用稳定控件的文字布局，Plico 在局部滚动投影后只恢复变动子树内的文字对齐。双栏回归中只滚动左栏时，对齐检查从 66 个控件降到 1 个，并逐项核对文字原点、裁剪和命中。两栏同时滚动时继续验证完整布局。2,048 个带标签的开关仅一个需要重对齐的 Release 对照计时 160 次，文字对齐 p50 从 154.667 µs 降到 118 ns，p95 从 161.979 µs 降到 187 ns。该基准不含输入框。可用 `cargo test --locked --release -p plico-runtime --lib profile_local_scroll_control_alignment -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归](../crates/plico-runtime/tests/split_scroll_projection.rs)
- 参考 MyGO `e577a4d7` 的 `layoutInput` 使用编辑器版本和局部坐标保留排版，Plico 在局部滚动帧对未移动输入框检查缓冲区版本、焦点和几何后，直接复用绘制片段。输入框外部编辑与滚动同时发生时，回归验证只重建变更输入框，最终 Scene 使用新片段。2,048 个静止输入框和一个移动输入框的 Release 对照计时 160 次，输入对齐 p50 从 368.028 µs 降到 133.259 µs，p95 从 416.752 µs 降到 139.997 µs。计时包含逐个检查静止输入框的版本。可用 `cargo test --locked --release -p plico-runtime --lib profile_local_scroll_input_alignment -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/input.rs) · [回归与基准](../crates/plico-runtime/src/adapter/layout/input_tests.rs)
- 延续 MyGO `e577a4d7` 编辑器按自身视口管理偏移的做法，Plico 允许包含可滚动文本区的子树参与父容器的局部投影。回归确认文本区自身偏移和范围保持稳定，滚动条随父容器移动，两条滚动条完成采样。子树外文本区同时改变范围时回到全量采样。512 个静止文本区和一个移动文本区的 Release 对照计时 160 次，CPU 投影、输入对齐和滚动条采样合计 p50 从 98.308 µs 降到 25.139 µs，p95 从 101.337 µs 降到 26.194 µs。可用 `cargo test --locked --release -p plico-runtime --lib profile_scroll_projection_with_text_areas -- --ignored --nocapture` 复测。[回归与基准](../crates/plico-runtime/src/adapter/layout/input_tests.rs)
- 参考 MyGO `e577a4d7` 在 `scrollBy` 和 `hoverScrolled` 同等处理两个轴，Plico 将单滚动区的局部投影扩展到横向与双轴滚动。横向滚动区内的固定边缘子节点使用该滚动区重新计算约束。LTR、RTL 两种方向与固定边缘用实际滚轮输入对照全量路径，逐项核对节点几何、命中和展开后的 Scene 命令。横滑一栏、旁边有 2,048 条静止内容的 Release 对照计时 160 次，CPU 投影与偏移同步 p50 从 260.175 µs 降到 3.180 µs，p95 从 270.431 µs 降到 4.183 µs。可用 `cargo test --locked --release -p plico-runtime --lib profile_horizontal_scroll_projection -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归与基准](../crates/plico-runtime/src/adapter/layout/inline_tests.rs)
- 参考 MyGO `e577a4d7` 的 `laidOutOrigin` 在放置阶段组合滚动和固定偏移，Plico 在局部滚动时只重新应用变动子树内的纵向固定约束。双栏回归验证标题固定、被下一节推走和反向复位，并逐项对照全量放置后的几何、命中和同一编码器的绘制命令；滚动区本身或祖先纵向固定时继续全量放置。滚动带固定标题的一栏、旁边有 2,048 条静止内容的 Release 对照计时 160 次，CPU 投影与偏移同步 p50 从 263.367 µs 降到 6.200 µs，p95 从 269.216 µs 降到 6.996 µs。可用 `cargo test --locked --release -p plico-runtime --lib profile_vertical_sticky_scroll_projection -- --ignored --nocapture` 复测。[固定约束实现](../crates/plico-runtime/src/adapter/sticky.rs) · [回归与基准](../crates/plico-runtime/src/adapter/layout/sticky_tests.rs)
- 延续 MyGO `e577a4d7` 的 `flowOrigin` 按父链组合各层滚动偏移，Plico 在内外滚动区同帧改变且位于同一子树时，从最外侧发生变化的滚动区一次投影。真实滚轮回归覆盖内层先移动、触边后外层接续和反向接续，并对照偏移、裁剪、位置及命中。旁栏有 2,048 条静止内容时，Release 对照计时 160 次，CPU 投影与偏移同步的 p50 从 260.757 µs 降到 3.253 µs，p95 从 267.100 µs 降到 4.652 µs。可用 `cargo test --locked --release -p plico-runtime --lib profile_nested_scroll_projection -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/adapter/layout.rs) · [回归与基准](../crates/plico-runtime/src/adapter/layout/nested_scroll_tests.rs)
- 延续 MyGO `e577a4d7` 按节点保留独立布局的做法，Plico 在同一帧分别投影多个不相交的滚动子树。所有子树通过校验后才更新槽位，共用一次命中索引刷新，Scene 继续复用静止分支的片段。GPU 的单滚动区像素复制提示只在单分支时保留。真实滚轮回归对照全量路径的几何、命中与绘制命令，第二帧起验证第三栏 Scene 片段复用。双栏滚动、第三栏有 2,048 条静止内容的 Release 对照计时 160 次，CPU 投影与偏移同步 p50 从 235.477 µs 降到 8.979 µs，p95 从 243.540 µs 降到 10.387 µs。可用 `cargo test --locked --release -p plico-runtime --lib profile_disjoint_scroll_projection -- --ignored --nocapture` 复测。[回归与基准](../crates/plico-runtime/src/adapter/layout/disjoint_scroll_tests.rs)
- 对照 MyGO `e577a4d7` 的 `overScrollbar` 使用指针命中路径，Plico 将命中结果与上一帧显隐状态比较，记录需要处理的滚动条。多次指针事件以帧前最后结果为准，拖动在同一轨道上释放时恢复悬停。真实指针回归中 41 个滚动区只访问状态改变的 1 到 2 个，所有滚动条状态与全量采样一致。2,048 个滚动区之间切换指针的 Release 对照计时 160 次，状态采样 p50 从 47.474 µs 降到 303 ns，p95 从 48.053 µs 降到 389 ns。计时从指针命中检查结束开始。可用 `cargo test --locked --release -p plico-runtime --lib profile_scrollbar_pointer_sampling -- --ignored --nocapture` 复测。[实现](../crates/plico-runtime/src/scrollbar_visibility.rs) · [回归与基准](../crates/plico-runtime/src/scrollbar_visibility/pointer_tests.rs)
- 延续 MyGO 的分区重绘思路，Plico 将已有的实验性 GPU 滚动像素复用扩展到横向。移动内容通过精确平移校验后，复制已提交帧的重叠区域，独立重画新露出的条带和滚动条。LTR、RTL 及三种 DPI 逐像素对照完整重绘。1280×800 密集卡片的 Release 离屏 A/B 中，Intel ARL 的 GPU p50 从约 8.6 ms 降到 0.47 ms，RTX 5080 从约 0.35 ms 降到 0.036 ms。[实验限制与复测](experiments/wgpu-scroll-tiles.md#wgpu-窗口路径验证)
- 实验性 GPU 滚动像素复用进一步支持单个滚动区双轴位移。两条滚动条分别限定重绘带，复制区域与各重绘带互不重叠。逐像素回归覆盖 LTR、RTL、反向滚动和三种 DPI。1280×800 密集卡片的 Release 离屏 A/B 中，Intel ARL 的 GPU p50 从约 7.9 ms 降到 0.47 ms，RTX 5080 从约 0.335 ms 降到 0.035–0.036 ms。[实验限制与复测](experiments/wgpu-scroll-tiles.md#wgpu-窗口路径验证)

- 对照 MyGO `d331ca52`，终端按位置复用 Rio 标记为未变化的行。滚动或编辑时，变化行仍可按完整内容复用上一帧的片段。读取 `snapshot_frame` 后，变化行保留标记直到绘制消费。100 列、48 行的 Release 对照固定在同一逻辑 CPU，两个版本各运行两次，每轮计时 300 帧。CPU 绘制及场景展开的 p50 在光标移动时从 359–366 µs 降到 257 µs，编辑一行时从 370–372 µs 降到 298–301 µs，逐行输出滚动时从 370–379 µs 降到 339–342 µs。计时始于 Rio 快照之后，GPU 与呈现另计。复测可运行 `cargo test --locked --release -p plico-terminal --lib profile_terminal_row_updates -- --ignored --nocapture`。[回归与基准](../crates/plico-terminal/src/widget/row_cache/tests.rs)


  参考 MyGO `e577a4d7` 的终端行键，Plico 只在样式变化的列记录已解析的样式。样式回到默认时也记录边界。光标移动且行和选区未变化时，直接重放已有片段。100 列、48 行的 Release ABBA 每版四轮、每轮 300 帧，滚动绘制及场景展开 p50 从 196–197 µs 降到 180–181 µs，单独计时的滚动片段录制从 59–60 µs 降到 42–43 µs。光标样本的中位数区间重叠，单行编辑从 155–156 µs 变为 157–158 µs。样式顺序回归覆盖文字相同、样式边界不同的两行。[实现](../crates/plico-terminal/src/widget/row_cache.rs) · [基准](../crates/plico-terminal/src/widget/row_cache/tests.rs)

  行键和实际绘制共用 MyGO 行键中的默认空白裁剪规则。未选中的行跳过末尾默认单元格，带样式或选区的尾部空格仍会绘制。100 列、48 行的 Release ABBA 每版四轮、每轮 160 次全量 CPU 录制。短行样本的 p50 从 103–104 µs 降到 78–79 µs，两版都录制 384 条命令。密集文本样本的耗时区间重叠。用 `cargo test --locked --release -p plico-terminal --lib profile_terminal_repaint_columns -- --ignored --nocapture` 复测。[实现](../crates/plico-terminal/src/widget.rs) · [基准与回归](../crates/plico-terminal/src/widget/row_cache/tests.rs)
  MyGO `9da1a8e0` 将画布重绘的临时存储移出逐画布路径。Plico 在展开共享命令时借用源缓冲，按已知数量分配平面命令，并直接在写入目标后应用变换。100 列、48 行终端以 2× 缩放滚动，展开后共有 3,149 条命令。每版两轮 Release，每轮 300 帧，终端片段录制 p50 从 63.7–64.0 µs 降到 59.8–60.0 µs，随后 `PreparedCommands` 展开 p50 从 121.1–129.1 µs 降到 101.3–105.3 µs。计时覆盖两段 CPU 工作。复测可运行 `cargo test --locked --release -p plico-terminal --lib profile_terminal_scene_expansion -- --ignored --nocapture`。[展开实现](../crates/plico-renderer/src/paint.rs) · [滚动基准](../crates/plico-terminal/src/widget/row_cache/tests.rs)

  对照 MyGO `e577a4d7` 的 `Painter.Glyphs`，wgpu 将小型、像素对齐的定位字形放进可复用的图集，按原绘制顺序提交。100 列、48 行、2× 缩放的终端样本中，82 张字形纹理合成一张，纹理驻留由约 37 KiB 增至 64 KiB。每帧绘制调用从 3,087 次降到 3 次。每个 Vulkan 适配器按 ABBA 运行 Release，每轮预热 25 帧、计时 120 帧。场景准备之后，从开始编码到 GPU 完成的 p50 在 Intel ARL 上由 5.88–5.92 ms 降到 2.96–3.36 ms，在 RTX 5080 上由 1.06–1.07 ms 降到 0.49–0.50 ms。RTX 的 p95 有一次升至 3.49 ms。两块 GPU 各自的前后像素哈希一致，剪裁、半透明和小数位置的单独回归逐像素比较。复测可运行 `PLICO_GPU_TIMER=layers cargo run --locked --release -p plico-terminal --example profile_gpu`。该基准使用离屏全量绘制。[基准](../crates/plico-terminal/examples/profile_gpu.rs) · [像素回归](../crates/plico-wgpu/tests/glyph_atlas.rs)

  同版本 MyGO 的 Metal `drawBuilt` 仅在相邻批次改变纹理时更新绑定。Plico 将这一做法用于编码前的纹理查找。连续图像使用相同来源和采样请求时，复用当次编码已分配的槽位。沿用上面的 ABBA 基准，145 帧的纹理缓存命中从 455,523 次降为 144 次。Intel ARL 的 CPU 编码到队列提交 p50 从 0.471–0.481 ms 降到 0.401–0.427 ms，RTX 5080 从 0.406–0.410 ms 降到 0.343–0.346 ms。逐像素回归覆盖同一图集内的不同字形，以及邻接绘制在原尺寸、缩小过滤和最近邻采样之间切换。[编码实现](../crates/plico-wgpu/src/renderer/batch.rs) · [采样回归](../crates/plico-wgpu/tests/image_mip_demand.rs)

  对照 MyGO `e577a4d7` 的字形驻留方式，Plico 保留定位字形的图集位置，合并并提交新增区域的上传。页面从 128 KiB 起步，按需增长到 512 KiB，当前帧溢出的字形使用独立纹理。页面已满且至少三分之一的存量条目在上一编码帧未使用时，可以重建页面。用 `PLICO_GPU_TIMER=layers cargo run --locked --release -p plico-terminal --example profile_gpu -- --changing-glyphs` 给每条滚动输出追加一个不同的字符。ABBA 比较中，Intel ARL 场景准备 p50 从 0.704–0.708 ms 降到 0.654–0.664 ms，RTX 5080 从 0.644–0.655 ms 降到 0.608–0.629 ms。RTX 5080 的编码到 GPU 完成时间中位数区间重叠，有一轮 p95 达 3.55 ms。旧走法 145 次整页上传，新走法计入扩容和溢出共 216 次纹理区域上传。稳定字符样本的纹理驻留从 64 KiB 增到 128 KiB。两块 GPU 的相应前后像素哈希一致。[图集实现及容量回归](../crates/plico-wgpu/src/positioned_glyph_atlas.rs) · [字形变化像素回归](../crates/plico-wgpu/tests/glyph_atlas.rs)

  上述 GPU 终端基准将文字按 2× DPI 编码，缺少将整个局部 Scene 映射到 2× 物理像素的变换。基准已补上这个变换。以下数据使用完整 2× 物理像素的 1600×1680 输出，每行加入 12 个新汉字。借鉴 MyGO 的字形工作集策略，Cairo 和 Swash 的定位字形栅格缓存从 256 条增加到 4,096 条，保留 64 MiB 字节上限并按实际条目分配表。Intel ARL 的场景准备 p50 从 10.80–10.87 ms 降到 9.38–9.40 ms。第二轮对照保留较大的 CPU 缓存，只将 GPU 图集的增长上限从 512 KiB 提到 4 MiB。每帧绘制调用从 558 次降到 3 次，145 帧的纹理上传有效字节从 178.2 MiB 降到 14.3 MiB。Intel ARL 从编码开始到离屏 GPU 完成的 p50 从 11.88–13.55 ms 降到 5.30–5.31 ms，RTX 5080 从 5.94–6.84 ms 降到 0.88–0.90 ms。扩容后样本的图像纹理驻留从约 1.24 MiB 增到 4.16 MiB。像素哈希在每块适配器的两版之间一致。新基准可用 `--changing-glyphs --glyphs-per-line 12` 复测，上传字节排除了暂存缓冲的行填充和 GPU 生成的 mipmap。[基准](../crates/plico-terminal/examples/profile_gpu.rs) · [缓存回归](../crates/plico-wgpu/src/glyphs/profile.rs)

  对照 MyGO `e577a4d7` 对灰度字形覆盖率和颜色的处理，Plico 在 Linux 上对符合条件的单个正体字形从 FreeType 直接取得覆盖率，再交由 Cairo 按原颜色合成。保留原有 Cairo 墨迹范围，运行时校验 Cairo 1.18 的四分之一像素合成行为。复杂轮廓和彩色字形沿用完整 Cairo 流程。终端样本的独立采样记录到 `FT_Load_Glyph` 从 12,383 次降到 5,325 次。Release ABBA 的场景准备 p50 在 Intel ARL 从 9.06–9.30 ms 降到 4.76–4.86 ms，在 RTX 5080 从 9.01–9.15 ms 降到 4.64–4.71 ms。两张卡的前后像素哈希一致。逐像素测试覆盖拉丁字形、已安装的 CJK 字形和半透明颜色。[灰度字形实现](../crates/plico-native/src/text/positioned/outline.rs) · [Cairo 源码](https://codegraph.jelmer.uk/cairo/1.18.4-3/src/cairo-image-compositor.c)

  同一 Linux 路径再复用每个字体的设计字号实例。符合条件的单字形直接测量设计字号下的墨迹，然后按目标字号换算。含固定位图的字体、复杂变换及可能影响像素取整的边界继续用原测量。固定 26 px 的诊断样本中，三种 Latin／CJK 字体的 702 组测量与原流程一致。以此前灰度路径为基线，145 帧的终端采样中 `FT_Load_Glyph` 从 5,325 次降到 3,556 次。Release ABBA 的场景准备 p50 在 Intel ARL 从 4.86–4.91 ms 降到 3.27–3.30 ms，在 RTX 5080 从 4.67–4.92 ms 降到 3.07–3.10 ms。两块 GPU 前后像素哈希一致。计时仍只覆盖场景准备。[测量实现](../crates/plico-native/src/text/positioned.rs) · [Cairo 字形测量源码](https://codegraph.jelmer.uk/cairo/1.18.4-3/src/cairo-ft-font.c)

  参考 MyGO `e577a4d7` 的 Metal 目标清屏，wgpu 将根场景开头覆盖整个视口的不透明实色矩形合入清屏。局部重绘使用同样的颜色清理损伤区域。1600×1680 终端滚动的 Release ABBA 对照中，每帧绘制调用由 3 次降为 2 次。Intel ARL 的 GPU p50 由 3.213–3.215 ms 降至 2.508 ms，从编码开始到离屏 GPU 完成的 p50 由 5.165–5.189 ms 降至 4.512–4.526 ms。RTX 5080 的 GPU p50 由 0.063 ms 降至 0.046 ms，离屏完成时间的两组区间有重叠。两块 GPU 前后像素哈希一致。GPU 回归比较全量和局部重绘，并检查半透明及未填满视口的背景。[编码实现](../crates/plico-wgpu/src/renderer/encode.rs) · [像素回归](../crates/plico-wgpu/tests/pixel_snap.rs)

  同版本 MyGO 的 Metal 字形合成直接采样图集第 0 层。Plico 复用已有的彩色字形管线来绘制对齐到物理像素的定位字形，绘制范围与位图大小相同，保留原裁剪和预乘 Alpha。以已合入背景清屏的版本为基线，1600×1680 终端滚动的 Release ABBA 对照中，Intel ARL 的 GPU p50 在字形不变的样本中从 2.112–2.114 ms 降到 1.604–1.608 ms，每行新增 12 个 CJK 字符时从 2.510–2.514 ms 降到 1.837–1.838 ms。后一个样本从编码开始到离屏 GPU 完成的 p50 由 4.515–4.660 ms 降到 3.744–3.883 ms。RTX 5080 的对应 GPU p50 从 0.038 ms 降到 0.025 ms，以及从 0.046 ms 降到 0.027 ms。四组前后像素哈希均一致。逐像素回归比较独立位图、通用管线和字形管线，覆盖半透明文字、彩色 emoji、圆角裁剪和局部重绘。[编码实现](../crates/plico-wgpu/src/renderer/batch.rs) · [像素回归](../crates/plico-wgpu/tests/glyph_atlas.rs)

  MyGO `e577a4d7` 的通用图集为过滤保留边缘像素。Plico 的定位字形图集使用最近邻采样，几何边界对齐到物理像素，因此可以按字形位图的原始宽高相邻摆放。每行新增 12 个 CJK 字符的 145 帧样本中，两块卡的纹理上传从 582 次降到 378 次，累计上传有效字节从 14.27 MiB 降到 11.48 MiB，末帧驻留纹理从 61 张降到 21 张。GPU 和离屏完成耗时的中位数变化较小，像素哈希一致。容量回归排列相邻的 128×128 色块，比对独立纹理的每个像素，并覆盖滑出视口后的图集回收。[图集实现及回归](../crates/plico-wgpu/src/positioned_glyph_atlas.rs)

  对照 MyGO `e577a4d7` 的 CPU 字形覆盖率整数混色，另测了两个 Linux 原型，分别直接计算预乘 RGBA 和按颜色复用覆盖率查表。两种方式的像素哈希均与 Cairo 合成基线一致。查表版本的 Release ABBA 场景准备 p50 在 Intel ARL 从 3.271 ms 变为 3.147–3.218 ms，但 p95 从 4.883–4.952 ms 增到 5.042–5.072 ms。RTX 5080 的 p50 和 p95 区间前后均有重叠。直接计算也无稳定收益，因此保留 Cairo 合成。另用同样的 145 帧终端样本单独采集调用耗时，1,782 次请求尺寸的 `FT_Load_Glyph` 共 272.1 ms，1,774 次设计字号测量加载共 46.1 ms。调用耗时为插桩数据，与未插桩的帧测量分开统计。

  借鉴 MyGO `e577a4d7` 独立保存灰度覆盖率的做法，Linux 定位字形按字体实例、字号、亚像素相位和位图边界复用 Cairo A8 遮罩。每个字体实例最多缓存 256 个遮罩及 256 KiB 像素。换色时仍用 Cairo 合成，复杂和固有彩色字形保留原路径。96 个 26 px 汉字交替使用两种颜色，20 轮预热后每版四次各计时 200 轮。Release 单轮栅格 p50 从 538.6–540.8 µs 降到 110.7–113.6 µs，p95 从 545.4–551.4 µs 降到 115.8–118.6 µs，像素摘要一致。单独插桩中，请求字号的 FreeType 加载从 21,121 次降到 97 次。每行新加汉字的终端样本仍以冷加载为主，Intel 两组合计准备 p50 从 3.14–3.27 ms 变为 3.22–3.30 ms，RTX 两组区间重叠。可运行 `cargo test --locked --release -p plico-native --features linux-text --lib profile_positioned_glyph_recolor -- --ignored --nocapture` 复测。[遮罩缓存](../crates/plico-native/src/text/positioned/outline.rs) · [像素测试与基准](../crates/plico-native/src/text/positioned/profile.rs)

  将 MyGO `ee3d4bd9` 的裁剪覆盖率快路径用于解析圆角内的像素对齐字形。只在完整字形位于圆角之间的横向或纵向区域时跳过覆盖率计算，保留抗锯齿余量。1600×1680 圆角终端离屏 Release ABBA，每行新增 12 个汉字时，Intel ARL 的 GPU p50 从 2.711–2.712 ms 降到 2.612–2.614 ms，编码到离屏完成从 4.695–4.734 ms 降到 4.560–4.620 ms。RTX 5080 的 GPU p50 从 0.046 ms 变成 0.045 ms。字形稳定和矩形裁剪的收益未稳定复现，各适配器前后像素哈希一致。用 `PLICO_GPU_TIMER=layers cargo run --locked --release -p plico-terminal --example profile_gpu -- --rounded-clip --changing-glyphs --glyphs-per-line 12` 复测。[像素回归](../crates/plico-wgpu/tests/glyph_atlas.rs)

- 对照 MyGO `a5300f2b` 和 `88d1f15e`，Plico 在一个矩形裁剪改变时保留重叠区像素，最多用四条不重叠的物理像素边带重画。此路径适用于静止实色填充与 SVG，遇到蒙版、隔离层、着色器或绘制内容更新时采用常规损伤计算。Intel ARL 上用正式提交路径做 600 个圆角块的 Release A/B。单边变化的损伤覆盖中位数从 67.0% 降到 1.06%，GPU 中位数从 0.813–0.814 ms 降到 0.515 ms。两边同时变化时，损伤覆盖从 65.4% 降到 1.42%，GPU 中位数从 0.813–0.815 ms 降到 0.517 ms。GPU 回归逐像素对照小数边界、多边扩缩与内容更新。[回归](../crates/plico-wgpu/tests/clip_strip.rs) · [基准](../crates/plico-wgpu/src/clip_reveal_profile.rs)
- 单个矩形裁剪跳到不重叠的位置时保留常规计算得到的新旧区域，避免重画中间的空白。对角跳转的 Release 基准中，启用边带优化与关闭时的重绘覆盖均为 8.67%。同帧最多可检查八个变化的矩形裁剪，并在边带总面积更小时采用边带。相接的边带保持独立，重叠的边带先合并，避免重复混合。Intel ARL 上两个窗格同帧变化时，重绘覆盖从 66.60% 降到 0.93%，GPU 中位数从 1.069–1.070 ms 降到 0.514 ms。GPU 回归覆盖并列和嵌套裁剪、半透明内容、不重叠跳转以及部分移出窗口。[回归](../crates/plico-wgpu/tests/clip_strip.rs) · [基准](../crates/plico-wgpu/src/clip_reveal_profile.rs)
- 裁剪边带也适用于静止的轴对齐位图，包括解析圆角图片、染色和灰度位图。复杂遮罩或位图更换走完整损伤计算。Intel ARL Release 下，1280×800 视口里 600 张半透明封面的裁剪边界每帧移动 4 px。三轮共 189 个计时帧，边带路径使覆盖率从 67.026% 降到 1.058%，GPU 中位耗时从 1.038–1.047 ms 降到 0.536–0.537 ms，CPU 到离屏提交从 0.214–0.226 ms 降到 0.147–0.150 ms。[像素回归](../crates/plico-wgpu/tests/clip_strip.rs) · [基准](../crates/plico-wgpu/src/clip_reveal_profile.rs)
- 借鉴 MyGO `88d1f15e` 按批次检查损伤矩形，Plico 对重复用于局部重绘的大型绘制快照按 64 条命令缓存边界，跳过整块不可见命令。遮罩切换和片段插入仍按绘制顺序处理。32,768 条准备后命令、两个小损伤区的 Release CPU 基准中，筛选中位耗时从 219.313 µs 降到 2.053 µs，建索引一次约 480.269 µs，占 20 KiB。此计时覆盖命令筛选。GPU 回归比对带遮罩的保留片段与全量回放。[基准](../crates/plico-wgpu/src/scene/damage_selection.rs) · [回归](../crates/plico-wgpu/src/scene.rs)
- 对照 MyGO `9560d804` 复用矩形裁剪范围的做法，Plico 在建索引时对块内连续共享裁剪的四边形先合并边界，再应用裁剪。出现不同裁剪或遮罩命令时，从该命令继续逐条处理。相同 32,768 条命令重复交替建索引时，共享裁剪样本的 Release 中位耗时从 138.956 µs 降到 103.272 µs，每块最后一条使用不同裁剪的样本从 149.252 µs 降到 124.051 µs。索引仍占 20 KiB，基准确保边界覆盖旧算法选中的命令。[构建基准](../crates/plico-wgpu/src/scene/damage_selection.rs)
- 预热后的同一份 30,720 条命令快照，在 1280×800 视口以移动标记产生约 0.047% 的损伤。Release 交替 A/B 依次走正式 Scene 准备、损伤计算、编码和队列提交，每轮 141 帧。在 Intel ARL 上，CPU 到提交的中位耗时从 0.251–0.298 ms 降到 0.064–0.070 ms，在 RTX 5080 上从 0.158–0.240 ms 降到 0.022–0.023 ms。两个模式均与全量重绘逐帧比对；计时未含索引首次构建、GPU 完成等待或屏幕呈现。用 `cargo test --locked --release -p plico-wgpu --lib profile_retained_damage_submission -- --ignored --nocapture` 复测。[基准与回归](../crates/plico-wgpu/src/scene/damage_selection.rs)
- 借鉴 MyGO `a5300f2b` 对静态绘制的复用，包含普通 SVG、染色或旋转 SVG 和实色填充的顶层片段现在可整体回放。平衡裁剪、资源快照和准备视口随片段保留。混有特效或隔离合成的命令流继续走原有路径。Intel ARL 上，含 1,560 个 SVG 图标和对应卡片的 1280×800 视口每轮计时 141 帧。预先展开的基线与保留版本的 CPU 到提交中位数分别为 0.500–0.627 ms 和 0.081–0.090 ms，重绘覆盖均为 0.041%。GPU 测试逐帧比较普通／旋转 SVG、圆角遮罩与视口尺寸变化。[回归与基准](../crates/plico-wgpu/tests/svg_visibility.rs)
- 同一回放路径也支持不可变位图，包括普通图片、染色和灰度图片。GPU 回归逐帧比对平铺全量重绘，检查圆角裁剪、封面替换和视口缩放。Intel ARL 的 Release 基准在 1280×800 视口内用 16 张小图重复构成 2,304 个位图绘制，每轮计时 141 帧。重绘覆盖率均为 0.036%，预先展开的基线 CPU 到提交中位数为 0.328–0.380 ms，复用后为 0.069–0.081 ms。计时截至离屏提交，图片已解码。[回归与基准](../crates/plico-wgpu/tests/bitmap_replay.rs)
- MyGO `14929e8d2` 的资源遍历按身份去重画布。Plico 将同样的思路用于图片缓存保活。含大量重复来源的准备快照，在再次使用时保留去重后的本地资源 ID，遮罩、路径覆盖和子图层仍一起计入。用上面的位图场景交替运行两版，已启用片段回放的 CPU 到提交中位数从 0.066–0.088 ms 降到 0.051–0.070 ms，四组重绘覆盖率均为 0.036%。[资源遍历与回归](../crates/plico-wgpu/src/scene/resources.rs)
- 参考 MyGO `03871f9b7` 按采样需求生成位图低分辨率层。支持 GPU mipmap 生成时，Plico 对明确放大的轴对齐完整位图先绑定原始层，同一位图首次缩小显示时再用已上传的原始层生成低分辨率层。用 896×896 位图放大到 1024×1024 并反复上传新来源，Intel ARL Release 交替基准每轮 41 帧，CPU 到离屏提交的中位数从 0.573–0.589 ms 降到 0.231–0.290 ms，等到 GPU 完成从 2.804–2.857 ms 降到 1.969–2.066 ms。测试覆盖先放大再缩小并逐像素比较。[回归与基准](../crates/plico-wgpu/tests/image_mip_demand.rs)
- 对照 MyGO `01769a2b` 和 `3021dee3` 将纹理生命周期检查移出绘制热路径的做法，Plico 用当帧绘制流持有的资源判定存活，缓存逐帧整理时省去这批资源的弱引用升级。离开场景且失去持有者的纹理仍即时回收，有持有者但未使用的纹理仍按 240 帧期限回收。256 张活动纹理的 Release 对照每轮 4,096 帧，缓存整理中位耗时从 2.732–2.743 µs 降到 0.846–1.394 µs。此计时仅覆盖缓存整理。[回归与基准](../crates/plico-wgpu/src/renderer/image_liveness_tests.rs)
- 对照 MyGO `7c453ff0`，同一事件循环里的兼容窗口共享 wgpu Instance、Device、Queue、默认四边形管线和后台预编译的专用管线。交换链、帧缓存及自定义材质归各窗口所有。最后一个窗口关闭后池不再持有设备，后续窗口跳过已报告丢失的设备。Linux Xvfb、RTX 5080、Vulkan 下做 Release 对照，每种方案交替采样 12 次，96×64 第二窗口从原生窗口创建后到交换链配置完成的中位数分别为独立设备 96.035 ms、共享设备 7.719 ms、共享设备和管线 3.426 ms。回归验证双窗口独立呈现、自定义材质隔离、默认叠加和擦除管线复用及设备重建。[设备池](../crates/plico-wgpu/src/window_gpu.rs) · [回归和基准](../crates/plico-wgpu/src/window_gpu/tests.rs)
- 共享设备按目标格式缓存呈现用的全屏拷贝管线。RGBA、BGRA 及其 sRGB 变体各自按需创建一次，每个窗口独立绑定当前帧纹理。Intel ARL 上的 Vulkan Release 微基准交替测量 48 次，独立创建管线的中位数为 114.704 µs，复用为 25 ns。计时只覆盖管线准备，像素回归覆盖两个渲染器交替使用这四种格式、改变帧内容和缩放尺寸，以及 Vulkan 的直接纹理复制路径。[缓存与基准](../crates/plico-wgpu/src/blit.rs) · [像素回归](../crates/plico-wgpu/src/renderer/tests.rs)
- 借鉴 MyGO `6a9ae286` 中按当前裁剪范围生成遮罩的做法，Plico 将嵌套路径和隔离组的合成遮罩限制在父级可见范围内，保留抗锯齿余量和滤镜源采样范围。2400×1500 视口内逐帧移动椭圆的 Release CPU 基准中，每次栅格化产生的遮罩从 1,734,089 字节降到 29,177 字节，40 次采样的中位耗时从 170.678 µs 降到 15.644 µs。可运行 `cargo test --locked --release -p plico-wgpu --lib profile_nested_clip_raster_viewport -- --ignored --nocapture` 复测。GPU 回归覆盖小数边界、嵌套遮罩、隔离组透明度及局部重绘。[遮罩实现](../crates/plico-wgpu/src/scene.rs) · [GPU 回归](../crates/plico-wgpu/tests/scene.rs)
- 对照 MyGO `21a7519b` 的实心像素段优化，嵌套遮罩中一侧完全不透明的宽行可直接复制另一侧的覆盖值。CPU 测试验证了 Alpha 的 65,536 种组合以及不同的行跨度和起始偏移。200 次 Release 采样中，1200×800 的模拟圆角父遮罩合成中位数从 63.582 µs 降到 39.032 µs，高密度半透明样本保持在约 63 µs。可用 `cargo test --locked --release -p plico-wgpu --lib profile_clip_mask_intersection -- --ignored --nocapture` 复测合成阶段。[合成与基准](../crates/plico-wgpu/src/coverage_pixels.rs)
- 借鉴 MyGO `d41f1ee2` 的视口剔除，wgpu 在调用 resvg 前使用像素对齐后、含旋转和抗锯齿余量的绘制范围判断 SVG 是否可见。96 个独立 SVG 的 Release 冷缓存基准中，完整视口需要 96 次栅格化，窄视口只需 5 次。两种视口下准备阶段的 40 次采样中位数分别为 592.244 µs 和 34.522 µs。GPU 回归比对滚动的局部重绘像素，覆盖普通 SVG、旋转后部分露出的 SVG 和重新进入视口的 SVG。[实测与回归](../crates/plico-wgpu/tests/svg_visibility.rs)
- 同一视口剔除覆盖位图。轴对齐位图跳过绘制条目，仿射位图在栅格化遮罩前退出，两条路径均校验视口外的图片来源。192 个位图命令各半使用轴对齐和旋转变换，Release 冷缓存样本中，全部可见和仅 10 个位图可见时分别生成 384 和 20 个绘制条目，含遮罩设置与恢复。40 次准备耗时中位数分别为 37.003 µs 和 23.950 µs。回归把滚动时重新露出的像素与完整视口的对应像素逐行比对。[实测与回归](../crates/plico-wgpu/tests/bitmap_visibility.rs)
- 同样的视口剔除覆盖普通实体路径、可复用的旋转路径和无虚线实体描边。可见路径继续按原有栅格网格绘制，裁剪时计算描边外扩与抗锯齿余量。96 个独立路径的 Release 冷缓存对照中，完整视口和仅显示 5 个路径的窄视口的 CPU 准备中位数分别是 761.106 µs 和 52.633 µs。GPU 回归逐像素检查滚动中的局部重绘和进入可见区的路径，并验证中心线在裁剪区外的描边仍可绘制。[实测与回归](../crates/plico-wgpu/tests/path_visibility.rs)
- 渐变和虚线描边在视口外仍校验参数，但跳过遮罩生成和像素采样。可复用的旋转渐变按变换后的遮罩范围判定可见性。包含线性渐变、旋转扫掠渐变和虚线描边的 96 个路径中，完整视口和仅显示 5 个路径的窄视口准备中位数分别是 2.055 ms 和 143.261 µs。像素回归覆盖滚动出入视口，错误回归检查不可见路径的非法渐变和虚线参数。[实测与回归](../crates/plico-wgpu/tests/path_visibility.rs)
- 隔离图层先算合成输出的裁剪范围。完全不可见的图层跳过子场景准备，重新可见时才准备和校验子命令。可见图层保留滤镜的采样范围。96 个图层的 Release 冷缓存对照中，完整视口准备 96 个子场景，窄视口准备 5 个，中位耗时分别为 173.661 µs 和 10.702 µs。GPU 回归检查视口外源内容产生的可见模糊光晕、局部重绘，以及空遮罩图层后方的普通绘制。[实测与回归](../crates/plico-wgpu/tests/layer_visibility.rs)
- 设备丢失通知会唤醒受影响的窗口。桌面宿主在重绘前为原窗口绑定新设备，清掉旧帧缓存，重新安装文字后端并向 UI 发布新 GPU 上下文。Xvfb 回归主动销毁共享设备，验证两个已打开的窗口恢复并共用新设备，窗口及各自的表面保持原身份。[窗口恢复](../crates/plico-wgpu/src/window.rs) · [宿主回归](../crates/plico-shell/src/app/tests/gpu_recovery.rs) 设备暂时无法重建时，可见窗口按 MyGO 的 1、2、4、8、16、30 秒退避重试。动画在等待期间不触发设备重建，隐藏窗口不为此额外唤醒。稳定运行一分钟后，后续失效从一秒重新开始。[退避调度](../crates/plico-shell/src/app/gpu_recovery.rs)
- Linux 托盘订阅 D-Bus 的 StatusNotifier watcher 注册和退出事件，替代固定三秒轮询。借鉴 MyGO `79450a1d`，连续请求在下次宿主轮询前合并为一次唤醒。隔离 D-Bus 测试覆盖 watcher 晚上线、托盘宿主变化以及 watcher 交接。[监听器回归](../crates/plico-shell/src/desktop/tray_host/tests.rs)
- 参考 MyGO `79450a1d` 的 Metal 清理计时器，Plico 允许两秒 GPU 空闲清理复用此后 200 ms 内已安排的事件循环唤醒。合并覆盖同一事件循环内的多个窗口，UI、HUD 和弹出窗口的截止时间保持精确。单独的清理仍在原时间唤醒。确定性测试覆盖边界、提早的 UI 截止时间和不同的窗口遍历顺序。[Plico 调度](../crates/plico-shell/src/app/event_translate.rs) · [GPU 空闲回收](../crates/plico-wgpu/src/window.rs)
- 富文本对照 MyGO `1cda950d`，在段落排版后保存行内附件的位置，绘制时只提交与视口相交的对象。无附件的段落跳过对象扫描。可访问性使用同一组位置，段落内滚动回归验证了视口两端的不同图片。[排版实现](../crates/plico-editor/src/richtext/editor/layout.rs) · [滚动回归](../crates/plico-editor/tests/richtext_view.rs)
- 附件较多的段落按视觉顺序为每 32 个附件缓存一组垂直范围。绘制先二分查找候选组，再逐项检查实际矩形。段落重新换行时同时重建索引。32,768 个附件的 Release 对照每轮交替采样 600 次，四轮的候选数中位数均由 32,768 降到 96，CPU 查询中位数从 12.25–12.47 µs 降到 0.119–0.120 µs。计时从查询开始到完成精确的垂直筛选。回归对比不同高度、乱序边界和小数滚动偏移下的候选结果，并验证 74 个附件的真实编辑器场景。用 `cargo test --locked --release -p plico-editor --lib profile_attachment_windows -- --ignored --nocapture` 复测。[索引](../crates/plico-editor/src/richtext/editor/attachment_windows.rs) · [基准与对照](../crates/plico-editor/src/richtext/editor/attachment_windows_tests.rs)
- 富文本选区、背景和 IME 下划线按视口查询 Parley 的行范围。文字选区包含双向排版、组合字符、硬换行和行内附件时，逐项比对完整 Parley 选区几何。11,112 行混合文字样本的选区几何中位数从 19.435 µs 降到 7.473 µs。可运行 `cargo test --locked --release -p plico-editor --lib benchmark_viewport_selection -- --ignored --nocapture` 复测。[选区实现与基准](../crates/plico-editor/src/richtext/editor/selection_paint.rs)
- 借鉴 MyGO `e577a4d7` 的段落窗口筛选，Plico 用可见行及相邻行的字节范围二分筛选背景区间，候选继续使用同一套 Parley 几何。8,192 个背景区间的长段落在 240 px 视口内，Release 交替计时 120 个位置，候选中位数为 21，背景几何 p50 从 24.37 ms 降到 66.27 µs。计时从筛选到遍历输出矩形。回归逐项对比双向文字、自动换行、硬换行和行内附件的矩形及绘制顺序。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_background_culling -- --ignored --nocapture` 复测。[可见范围筛选](../crates/plico-editor/src/richtext/editor/selection_paint.rs) · [基准与回归](../crates/plico-editor/src/richtext/editor/selection_paint/background_tests.rs)
- 对照 MyGO `e577a4d7` 中 `linkAt` 对段落分块的筛选，Plico 的指针命中按行筛选链接区间，再用 Parley 的选区矩形确定最终链接。定位段落时直接查询高度索引，省去光标位置计算。含 8,192 个链接的长段落在 Release 下交替测量 120 个链接位置，候选中位数为 7。段落内命中 p50 从 13.42 ms 降到 12.01 µs，p95 从 22.24 ms 降到 17.33 µs。回归比对了重排后双向文字、硬换行和行内附件附近的链接边界。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_link_hit -- --ignored --nocapture` 复测。[链接实现](../crates/plico-editor/src/richtext/editor/paint.rs) · [基准与回归](../crates/plico-editor/src/richtext/editor/paint/link_tests.rs)
- 对照 MyGO `e577a4d7` 在段落排版中保留文字位置表的做法，Plico 在长非 ASCII 段落每 64 个 Unicode 标量保存一个 UTF-8 检查点，供选区、光标和点击定位共用。ASCII 直接换算，短段落线性扫描，改宽换行复用同一个索引。228,000 字节的中英混合段落包含双向文字、组合字符和 emoji。Release 交替测试每条路径计时 100 批，每批完成 192 对双向位置转换，p50 从 6.51 ms 降到 7.28 µs。计时只覆盖位置转换。回归逐项比对原位置并检查重排后的光标几何。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_position_lookup -- --ignored --nocapture` 复测。[索引与基准](../crates/plico-editor/src/richtext/editor/text_positions.rs) · [布局回归](../crates/plico-editor/src/richtext/editor/layout_tests.rs)
- 参考 MyGO `e577a4d7` 的 `units` 和 `runeOfUnits`，Plico 复用持久段落树的 UTF-16 长度。只含基本多文种平面字符的子树直接换算，含补充字符的长段落按需生成每 64 个标量的检查点。64 位段落树节点从 56 增至 64 字节，仅索引过的长段落另外存储检查点。232,000 字节的混合文本在 Release 下交替计时 65 批，每批 128 对双向查询，p50 从 11.963 ms 降到 13.049 µs，p95 从 12.051 ms 降到 13.676 µs。测量覆盖暖位置换算，首次建索引及原生调用后的切片、坐标处理另计。回归检查样式跨段、编辑、代理对中点向前对齐及原生文字范围和点坐标查询。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_utf16_boundaries -- --ignored --nocapture` 复测。[检查点实现](../crates/plico-editor/src/richtext/sequence/positions.rs) · [原生查询回归](../crates/plico-editor/tests/richtext_view/ime_geometry.rs)
- 参考 MyGO `e577a4d7` 的 rope 范围读取，Plico 直接按段落树和共享位置检查点提取文字串，输入法查询、光标上下文和纯文本编辑命令无需创建带格式的文档片段。段落间换行和附件替代字符沿用原有结果。232,000 字节样本在 Release 下交替计时 80 次，每次读取光标前后各 1,024 个 Unicode 标量。p50 从 232.871 µs 降到 370 ns，p95 从 277.994 µs 降到 583 ns。计时覆盖返回字符串的分配和复制，检查点已预热。回归逐字节比对多段、不同样式、行内附件和空范围。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_range_reads -- --ignored --nocapture` 复测。[位置索引与范围读取](../crates/plico-editor/src/richtext/sequence/positions.rs) · [回归和基准](../crates/plico-editor/src/richtext/text/slice_tests.rs)
- 借鉴 MyGO `e577a4d7` 的持久 rope 切片，Plico 的带格式选区直接共享中间的完整段落，只重新构建需要裁剪的首尾。8,192 段文档内，Release 对照交替计时 60 次，每次截取 4,096 段并裁剪两端。片段构造 p50 从 949.1 µs 降到 3.34 µs，p95 从 1.209 ms 降到 4.09 µs。计时只覆盖构造片段，剪贴板格式编码另计。回归与原实现比对样式、末尾属性、空段、换行边界和行内附件，并核对内部段落的身份。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_attributed_slice -- --ignored --nocapture` 复测。[切片实现](../crates/plico-editor/src/richtext/text.rs) · [回归与基准](../crates/plico-editor/src/richtext/text/slice_tests.rs)
- 对照 MyGO `e577a4d7` 的持久 rope 替换，Plico 粘贴带格式片段时共享内部无 ID 的段落，只合并首尾及清除来源 ID；段落树记录子树是否含 ID。4,096 段的 Release 对照每种数据交替计时 60 次，无 ID 片段的树拼接 p50 从 840.0 µs 降到 1.80 µs，每 97 段有一个来源 ID 时从 846.7 µs 降到 19.50 µs。计时使用预先算好的首尾，不含剪贴板解码及自定义 ID 生成器。回归逐段比对内容和属性，并验证重复粘贴后只修改目标副本。用 `cargo test --locked --release -p plico-editor --lib profile_richtext_fragment_paste -- --ignored --nocapture` 复测。[替换实现](../crates/plico-editor/src/richtext/text/replace.rs) · [回归与基准](../crates/plico-editor/src/richtext/sequence/paste_tests.rs)
- 控件文字引用已缓存的字形片段，滚动只更新片段变换。Release 下，包含约 12.7 万条字形命令的混合文字长段落，120 次滚动的控件绘制记录中位数从 52.49 ms 降到 0.33 ms。含场景展开仍需 27.51 ms，首次整段排版、字形编码及绘制准备仍有窗口化空间。1.5× 缩放下的 GPU 回归验证了圆角裁剪内滚动像素与展开后全量重绘一致。可运行 `cargo test --locked --release -p plico-editor --test richtext_view benchmark_wrapped_paragraph_scroll -- --ignored --nocapture` 复测 CPU 路径。[滚动基准](../crates/plico-editor/tests/richtext_view/scroll_profile.rs) · [GPU 像素测试](../crates/plico-wgpu/tests/glyphs.rs)
- wgpu 使用实际墨迹边界跳过裁剪区外的字形位图。Linux 在 Cairo 分配位图前剔除，便携后端在合成整条字形位图前剔除。同样亚像素相位的字形段可跨行复用位图。Linux Release 下，同一份 110 行样本从全部可见切到 160 px 高的视口，绘制条目从 329 降到 17，准备中位数从 1.093 ms 降到 0.252 ms。可运行 `cargo test --locked --release -p plico-wgpu --test glyphs profile_positioned_glyph_viewport -- --ignored --nocapture` 复测。[绘制准备和像素回归](../crates/plico-wgpu/tests/glyphs.rs)
- 参考 MyGO `e577a4d7` 的 `textForeground` 复用字形排布缓冲，Plico 的 Cairo 和 Swash 字形缓存查找借用同一临时坐标缓冲和原字形轴数据，插入缓存时才复制。同时使用渲染器已有的 FxHasher，命中后仍逐项比较完整键。每组 128 个暖缓存运行，两版各四轮、每轮 500 次查找组，Release p50 在 Linux Cairo 从 90.8–96.2 µs 降到 40.5–40.9 µs，同机 Swash 从 77.0–82.1 µs 降到 44.3–44.5 µs。计时覆盖缓存查找，不含首次栅格化、纹理上传或 GPU 提交。复测命令为 `cargo test --locked --release -p plico-wgpu --lib positioned_glyph_cache_hits -- --ignored --nocapture`。[基准](../crates/plico-wgpu/src/glyphs/profile.rs)
- 参考 MyGO `e577a4d7` 将字号和字形位置分开处理的方式，Plico 的 Cairo 和 Swash 字形栅格直接从轴对齐变换取字号，正向等比缩放且无字形局部变换时使用单位轮廓矩阵。通用变换保留原计算。3,072 个热缓存终端字形的 Linux Release ABBA，每版四轮、每轮 160 次，Cairo 查找 p50 从 203–206 µs 降到 146–147 µs。实际 2× 终端滚动在 RTX 5080 上的场景准备 p50 从 0.484–0.485 ms 降到 0.421–0.435 ms，Intel ARL 的区间重叠。两块 GPU 的像素哈希一致。可运行 `cargo test --locked --release -p plico-wgpu --lib profile_cairo_terminal_glyph_cache_hits -- --ignored --nocapture` 复测。[实现](../crates/plico-wgpu/src/glyph_transform.rs) · [基准](../crates/plico-wgpu/src/glyphs/profile.rs)
- 对照 MyGO `e577a4d7` 的 `scaledFont`，Linux 定位字形按字面、字体矩阵和 hinting 复用 Cairo 缩放字体。每个字面最多保留八种配置。测墨迹直接调用缩放字体，省掉临时画布，之后绘制也用同一字体。Release 各四轮、每轮 500 组，每组 24 个字形运行，p50 的跨轮中位数从 15.8 µs 降到 8.1 µs（仅测量），从 297.6 µs 降到 285.5 µs（测量和实际栅格化）。84 次绘制样本的尺寸、原点与 RGBA 像素摘要一致。复测命令为 `cargo test --locked --release -p plico-native --features linux-text --lib profile_positioned_scaled_font -- --ignored --nocapture`。[实现](../crates/plico-native/src/text/positioned.rs) · [基准](../crates/plico-native/src/text/positioned/profile.rs)
- 对照 MyGO `e577a4d7` 的 Cairo 像素行复制，Linux 字形图集逐行复制预乘 RGBA，并复用单字形的 Pango 缓冲。全透明输出跳过黑底颜色探测，仍能区分有墨迹的固有灰度字形和普通遮罩。混合拉丁、中文和 emoji 以三个字号、四种亚像素相位产生 828 个图集未命中。在 Release 各四轮、每轮 50 组，p50 从 2.54–2.58 ms 降到 2.32–2.36 ms。两版图集像素、分配矩形、原点和颜色分类的摘要一致。复测命令为 `cargo test --locked --release -p plico-native --features linux-text --lib profile_cold_glyph_atlas -- --ignored --nocapture`。[实现](../crates/plico-native/src/text/atlas.rs) · [基准](../crates/plico-native/src/text/atlas/profile.rs)
- 对照 MyGO `8c9f7d31`，Linux 和 Windows 的原生段落在 UI 变换缩放时绘制无网格拟合字形。仅设备 DPI 或平移保留常规字形。段落测量和编辑几何不接收该绘制标记，字形位图按是否拟合分别缓存。Linux GPU 回归覆盖 1.5× DPI、两个相近缩放和恢复静止。Windows 已交叉编译，实机像素验证待完成。[绘制标记](../crates/plico-renderer/src/scene.rs) · [回归](../crates/plico-wgpu/tests/scaled_text.rs)
- 富文本将 Parley 排好的字形按 16 行分组，在场景展开前排除离开视口的分组。Linux 的墨迹范围来自 Cairo。非平移变换及无法测量的分组走完整绘制。240 px 视口内，混合文字样本首屏展开的字形命令从 129,546 条降到 302 条，暖滚动的绘制记录加场景展开中位数从 23.893 ms 降到 32.360 µs。首次编码与展开从 71.015 ms 增到 88.524 ms，这组数字均从排版结束后计时。GPU 回归覆盖 1.5× 像素密度、部分露出的组合附标、圆角裁剪、双向文字和删除线。可运行 `cargo test --locked --release -p plico-wgpu --test glyph_windows profile_glyph_window_scene_expansion -- --ignored --nocapture` 复测。[字形分组](../crates/plico-renderer/src/text/glyph_windows.rs) · [像素回归和基准](../crates/plico-wgpu/tests/glyph_windows.rs)
- macOS、Windows 和 Web 接入同一套分组。便携后端用 Swash 的轮廓与彩色位图位置计算保守墨迹范围，按字形缓存测量。Linux 上执行同一份 Swash 代码验证了小数位移后的实际栅格像素覆盖。Release CPU 基准从 129,548 条命令降到 304 条，暖滚动的记录加展开中位数从 27.448 ms 降到 34.872 µs。三个目标均通过编译检查。可运行 `cargo test --locked --release -p plico-wgpu --lib profile_portable_glyph_windows -- --ignored --nocapture` 复测。[Swash 墨迹测量](../crates/plico-wgpu/src/portable_glyphs/ink.rs) · [测试与基准](../crates/plico-wgpu/src/portable_glyphs/tests.rs)
- 富文本宽度变化时保留已塑形段落，只重新断行、对齐、调整行内图片尺寸和索引。样本包含中日韩文字、双向文字及彩色字形，Release 下重排中位数从完整塑形的 310.770 ms 降到 2.909 ms。与冷排版逐项比对断行、行指标、光标几何、图片位置和绘制命令。可运行 `cargo test --locked --release -p plico-editor --lib profile_rich_text_rewrap -- --ignored --nocapture` 复测。[重排测试与基准](../crates/plico-editor/src/richtext/editor/layout_tests.rs)
- 参考 MyGO `e577a4d7` 的 `view.replaced`，Plico 对段落数不变的编辑更新受影响的高度条目。富文本树跳过共享子树，代码块样式变化额外检查相邻段落。本条基准使用固定段落数和固定视口宽度。16,384 个已测段落的 Release 对照交替计时 120 次单段落编辑，测量缓存刷新加总高度查询的 p50 从 3.830 ms 降到 6.292 µs，p95 从 3.968 ms 降到 10.288 µs。回归逐段比对高度、边界命中和布局缓存，覆盖代码块拆分、反向编辑和段落数恢复后的树结构变化。可运行 `cargo test --locked --release -p plico-editor --lib profile_richtext_paragraph_edits -- --ignored --nocapture` 复测。[测量缓存](../crates/plico-editor/src/richtext/editor/measurements.rs) · [回归与基准](../crates/plico-editor/src/richtext/editor/measured_tests.rs)
- 沿用 MyGO `e577a4d7` 的段落插删后缀迁移，Plico 从持久树两端识别可复用段落，搬移后缀测量和布局，在新位置重建高度索引。视口内共享段落保留像素偏移，代码块接缝和首段标题按上下文重新验证。128 段、视口锚点包含 256 组混合文字的 Release 对照交替计时 60 次。在前方插入一段后，刷新缓存并确保锚点有布局的 p50 从 6.914 ms 降到 1.270 µs，p95 从 6.955 ms 降到 1.619 µs。基准预先排好原锚点，只测缓存更新及锚点布局。可运行 `cargo test --locked --release -p plico-editor --lib profile_richtext_paragraph_splice -- --ignored --nocapture` 复测。[缓存迁移](../crates/plico-editor/src/richtext/editor/measurements.rs) · [回归和基准](../crates/plico-editor/src/richtext/editor/measured_tests.rs)
- 参考 MyGO `e577a4d7` 在滚动时复用有序列表编号的做法，Plico 将编号所需的缩进和计数存入段落树。查询按子树跳过前方的同级及更深条目，遇到编号边界即停止。64 位节点增加 8 字节，编辑和撤销随持久树复用摘要。32,768 项的嵌套列表在 Release 下交替计时 72 批，每批计算连续 16 个编号。p50 从 5.048 ms 降到 2.397 µs，p95 从 6.712 ms 降到 3.758 µs。计时覆盖编号查询，文字排版和绘制另计。回归将嵌套、混合列表、插删和修改缩进后的编号与原扫描逐项比对。可运行 `cargo test --locked --release -p plico-editor --lib profile_richtext_list_numbers -- --ignored --nocapture` 复测。[段落树](../crates/plico-editor/src/richtext/sequence.rs) · [回归与基准](../crates/plico-editor/src/richtext/sequence/list_tests.rs)
- 对照 MyGO `e577a4d7` 将无障碍格式区间与窗口位置分别生成的做法，Plico 让无障碍快照共享可见段落的行内文字和局部字符几何。滚动只更新段落偏移，AccessKit 适配时再应用位移与缩放。重排时替换几何，离开视口时释放缓存。含 4,800 个无障碍文字片段的混合双向长段落在 Release 下交替计时 80 次，编辑器快照生成的 p50 从 7.095 ms 降到 264 ns，p95 从 8.279 ms 降到 648 ns。对照组保留相同的逻辑文本缓存，每次重新生成可见几何。计时止于编辑器快照，桌面 AccessKit 节点更新另计。可运行 `cargo test --locked --release -p plico-editor --lib profile_richtext_accessible_scroll -- --ignored --nocapture` 复测。[快照缓存](../crates/plico-editor/src/richtext/editor/accessibility.rs) · [桌面转换](../crates/plico-shell/src/accessibility/text.rs)
- 对照 MyGO `4139cefe`，已知内容宽度的原生文本叶子跳过固有宽度探测，基线复用同一宽度的排版指标。两段带内边距的小数宽度文本在 Taffy 基线对齐回归中，原生排版请求从 18 次降至 12 次，文字高度与基线位置一致。[布局回归](../crates/plico-renderer/src/layout/native_text/tests.rs)
- 参考 MyGO `e577a4d7` 编辑器直接用共享样式区间作为排版缓存键的方式，Plico 的 Parley 排版、宽度测量和省略缓存直接持有传入的样式区间。独立创建的区间仍按值、浮点值仍按位匹配。Release ABBA 每版四轮，每轮计时 200 批、每批 256 次热缓存查找。3 个样式区间的 p50 从 25.3–25.9 µs 降到 15.6–15.9 µs，128 个区间从 280.6–283.0 µs 降到 201.3–201.5 µs。单独插桩的整个基准测试进程中，分配调用从 380,423 降到 155,138。用 `cargo test --locked --release -p plico-renderer --lib profile_styled_text_cache_hits -- --ignored --nocapture` 复测。[缓存键](../crates/plico-renderer/src/text/run_key.rs) · [基准与回归](../crates/plico-renderer/src/text/cache_profile.rs)
- 参考 MyGO `6ef21918`，富文本 Markdown 的往返校验每个文本片段只解析一次标记和链接。导出使用可重走的标记迭代器，文本、附件名称和链接直接转义到同一个输出缓冲。含中英文、链接、附件、代码和嵌套行内样式的 19,294 字节样本中，Release ABBA 两组各预热 40 次、计时 400 次。导出 p50 从 560.8–562.5 µs 降到 425.9–427.9 µs，p95 从 587.1–593.8 µs 降到 432.5–440.0 µs。输出字节一致，重新解析得到原文档。单独插桩的整个测试进程中，分配调用由 324 万降至 184 万，重新分配调用由约 27.1 万降至 1.7 万。可运行 `cargo test --locked --release -p plico-editor --lib profile_richtext_markdown_export -- --ignored --nocapture` 复测。[导出实现](../crates/plico-editor/src/richtext/markdown/export.rs) · [基准和转义测试](../crates/plico-editor/src/richtext/markdown/export/profile.rs)
- 参考 MyGO `966b2823` 在折线中复用逐段绘制工作的做法，Plico 的图表直接向路径写入阶梯线段和单调三次曲线，投影点、斜率和段不再分别收集。面积图反向写入下沿时保留曲线控制点和阶梯方向。4,096 个样本含缺失值和相同 x 坐标，两版各四轮 Release，每轮预热 40 次、计时 400 次。构建一条线和一个填充面积的 p50 在单调模式从 103.6–104.7 µs 降到 78.5–79.4 µs，阶梯模式从 232.3–236.4 µs 降到 180.7–184.1 µs。两版路径摘要一致。单独插桩的整个测试进程中，分配调用从 53,553 降到 1,515，重新分配调用从 33,655 降到 10,723。复测可运行 `cargo test --locked --release -p plico --test chart_path profile_chart_curve_construction -- --ignored --nocapture`。[实现](../crates/plico/src/chart/shape.rs) · [基准与几何回归](../crates/plico/tests/chart_path.rs)
- 参考 MyGO `f30b4d38` 对 Outline 每帧分配的优化，Plico 的 Outline 和 OutlineTable 共用只保存行号的哈希索引。行数据持有业务键，查找时核对完整键；叶子跳过展开集合查询。相同哈希、重复键和循环不会混淆行身份。8,256 行展开树的 Release 对照两版各四轮，每轮预热 20 次、计时 300 次，整数键重建 p50 从 205.1–208.8 µs 降到 64.6–67.2 µs，字符串键从 767.1–770.6 µs 降到 275.6–278.2 µs。计时覆盖树行和索引重建。单独插桩的测试进程里，分配调用从 529 万降到 265 万。使用锁文件已有的 hashbrown 版本。复测可运行 `cargo test --locked --release -p plico --lib profile_outline_tree_refresh -- --ignored --nocapture`。[索引实现](../crates/plico/src/widgets/outline.rs) · [回归和基准](../crates/plico/src/widgets/outline/profile.rs)
- 对照 MyGO `671b8c97` 的 TableLayout.arrange 将列身份与几何分开，Plico 的 Table 和 OutlineTable 在默认顺序下直接使用声明顺序；单元格选择只读取列顺序，列宽在几何准备阶段统一解析。96 列的 Release 对照每轮计时 100 组、每组 240 次准备。折算单次 p50，默认配置从 7.06–8.02 µs 降至 0.26–0.31 µs，保存了重排和宽度的配置从 15.12–17.48 µs 降至 5.21–6.47 µs。单独插桩的 6 列及 96 列测试进程中，分配调用从 172.9 万降到 57.7 万。计时覆盖列宽与选择所需列顺序的计算，控件声明和渲染另计。复测可运行 `cargo test --locked --release -p plico --lib profile_table_column_preparation -- --ignored --nocapture`。[列几何和回归](../crates/plico/src/widgets/table.rs) · [基准](../crates/plico/src/widgets/table/profile.rs)
- 在 MyGO `6bd276dd` 的可变行高稀疏分块基础上，Plico 只从最早变动的块重建测量前缀，并将同一块的一批测量合并到查询时求和。未测行的估计仍使用全部有效测量的平均数。262,144 行、4,096 个已测块的 Release ABBA 对照，每轮预热 40 帧、计时 400 帧，每帧更新同一块内的 32 行，随后查询行顶、命中行及总高度。首块更新的 p50 从 9.18–9.24 µs 降到 6.05–6.18 µs，倒数第八块更新从 9.19–9.30 µs 降到 0.785–0.798 µs。两组索引结果摘要均一致。回归覆盖插入测量块、缩短和扩展列表、定位及锚点保持。复测可运行 `cargo test --locked --release -p plico --lib profile_variable_list_height_updates -- --ignored --nocapture`。[实现](../crates/plico/src/virtual_list.rs) · [基准与单元测试](../crates/plico/src/virtual_list/variable_height_tests.rs) · [运行时回归](../crates/plico-runtime/tests/variable_list.rs)
- 在 MyGO 的头部插入锚点机制上，Plico 将已测行高按块搬到新位置。跨块偏移最多将一个源块拆成两段，按顺序合并到目标块。32,768 个已测值分布于 1,024 块的 Release ABBA 对照，每轮预热 20 次、计时 200 次，交替正负移动并查询中间行及总高度。一行移动的 p50 从 311.3–313.7 µs 降至 26.1–26.6 µs，64 行移动从 310.3–316.3 µs 降至 26.0–26.2 µs。两版高度查询摘要均一致。单元测试将正负移位逐行与参考比对，运行时测试核对头部插入的滚动锚点。复测可运行 `cargo test --locked --release -p plico --lib profile_variable_list_height_shifts -- --ignored --nocapture`。[实现](../crates/plico/src/virtual_list.rs) · [基准和回归](../crates/plico/src/virtual_list/variable_height_tests.rs)
- 沿用 MyGO 的稀疏行高块，Plico 的行命中查询只计算一次未测行高估计，并在定位到候选块后直接读取块内高度。块内按原顺序累加，保留浮点边界的命中行为。1,048,593 行、4,096 个测量块的 Release ABBA 对照中，每轮预热 40 次，再计时 400 次，每次查询 1,024 个位置。批次 p50 从 545.4–552.6 µs 降到 365.0–366.6 µs，全部查询点逐项核对预期行。局部边界回归覆盖有测量和纯估计的块。复测可运行 `cargo test --locked --release -p plico --lib profile_variable_list_row_lookup -- --ignored --nocapture`。[实现](../crates/plico/src/virtual_list.rs) · [基准与回归](../crates/plico/src/virtual_list/variable_height_tests.rs)
- PNG 缩略图已有逐行解码。Markdown 表格直接消费解析器事件，已避免上游修复的二次拆分。MyGO 的近期 flex 快路径由自有排版引擎内部实现，Plico 继续用 Taffy 的布局契约。[PNG 实现](../crates/plico-renderer/src/image/png_thumbnail.rs) · [表格解析](../crates/plico-markdown/src/table.rs)

- 对照 MyGO `e577a4d7` 的 `videoEngine.advance` 把解码图片交给保留的位图节点，Plico 的原生 `SurfaceSource` 在纯绘制更新时保留宿主声明。GStreamer 独立播放器让进度控件每前进 100 ms 刷新，画面继续逐帧提交。RTX 5080 和 Intel ARL 上的 4K60 NV12 Release 对照均连续提交 90 张图片，宿主声明由 90 次降到 15 次。测试验证了绘制片段更新、宿主状态变更及手动快照三条路径。[接口与测量](video.md#video-frames-and-host-view-updates)

- 继续对照 MyGO `e577a4d7` 的 `repaintParts` 使用已有绘制位置的做法，Plico 在宿主呈现版本相同时复用一份布局快照。每帧插入当前原生控件片段，编码后还原槽位。2,048 行静态内容和一张逐帧变化的图片，比对了有无快照缓存时的绘制命令。每帧节点克隆从 4,099 个降到 0，Release 下 CPU 构帧到 Scene 编码的 p50 从 450–452 µs 降到 147–148 µs。[测量和复测命令](video.md#video-frames-and-host-view-updates)

- 延续 MyGO `e577a4d7` 的 `repaintParts`，大型且布局稳定的原生宿主帧现在只重新编码控件及其父链，复用同级的场景片段。与仅复用布局快照对照，2,048 行样本的 CPU 构帧到编码 p50 从 144–145 µs 降到 74–75 µs。Vulkan 回归逐像素核对了 1.5× DPI、圆角裁剪和半透明内容。有可移动滚动区的场景沿用完整编码，保留滚动复制提示。[测量与验证](video.md#video-frames-and-host-view-updates)

- 对照 MyGO `e577a4d7` 的 `repaintParts` 按绘制顺序保留静态命令段，Plico 将原生宿主控件及其父链两侧连续的同级静态子树按最多 32 项成组缓存。父级统一描边的控件保留独立绘制位置。2,048 行的 Release 暖帧对照中，每帧复用片段从 2,048 个降到 64 个，CPU 构帧到编码 p50 从 72.4–75.8 µs 降到 9.8–10.0 µs。像素回归把变化画面放在静态组之间，三种 Vulkan 实现均与完整重绘一致。[测量细节](video.md#video-frames-and-host-view-updates)

- 在 MyGO `e577a4d7` 的局部绘制思路下，带单个滚动区的原生宿主也能复用区外片段。滚动区和父级裁剪留在主命令流，wgpu 按有序填充命令比较区外内容，所以静态片段的分组变化仍可通过滚动复制校验。2,048 行和一个静止滚动区的 Release 暖帧对照中，CPU 构帧至编码 p50 从 144.8–145.2 µs 降到 10.9–11.0 µs。滚动时的像素复制另有回归。[测量与测试](video.md#video-frames-and-host-view-updates)
- 同级和嵌套的多个滚动区也能与区外片段复用同时工作。滚动复制提示继续按原绘制顺序选取最后一个符合条件的滚动区。两个静止滚动区和 2,048 行的 Release 暖帧对照中，CPU 构帧至编码 p50 从 147.27–147.30 µs 降到 12.78–12.80 µs。运行时逐项比对滚动后的提示和绘制命令，Vulkan 回归核对双栏场景的像素。[测量与测试](video.md#video-frames-and-host-view-updates)

- 继续对照 MyGO `e577a4d7` 的局部重绘，原生宿主在确认本次只发生局部滚动投影后，只刷新移动子树的布局快照，跨帧保留区外场景片段。2,048 行、两个持续滚动的区域和逐帧变化的原生图片在 Release 下做 ABBA 对照，每帧布局克隆由 4,165 个降到 66 个，CPU 构帧至编码 p50 从 459–463 µs 降到 26.3–26.7 µs。运行时验证连续滚动和区外插入触发的重新编码，三种 Vulkan 实现逐像素核对了双栏滚动和半透明画面。[测量与复测](video.md#video-frames-and-host-view-updates)

- 延续 MyGO `e577a4d7` 的按绘制范围替换思路，局部颜色变化时，Plico 只更新脏布局条目并重编其所在的同级组和父链。2,048 行样本交替高亮两组中的行，同时更新原生图片。Release 对照每帧克隆数由 4,099 个降到 2 个，CPU 场景编码 p50 由 135.6–137.3 µs 降到 19.1–19.3 µs。含声明和同步的 CPU 帧 p50 从 1.52–1.54 ms 降到约 1.08 ms。运行时和 Vulkan 回归核对颜色切换、旧高亮清除和后续滚动。[测量与复测](video.md#video-frames-and-host-view-updates)

- 延续 MyGO `e577a4d7` 按滚动区更新偏移的做法，Plico 同帧局部投影两个滚动区并刷新独立分支中的高亮。两组 Release 测量都启用布局局部投影，启用宿主场景复用后，2,048 行样本每帧布局克隆从 4,165 个降到 68 个。含声明、同步和场景编码的 CPU 帧 p50 从 1.56–1.58 ms 降到 1.11 ms。回归覆盖同帧换色和滚动，以及移动区自身换色触发的回退。[测量与验证](video.md#video-frames-and-host-view-updates)

- 对照 MyGO `e577a4d7` 保留上一帧元素结构的做法，Plico 的 `cx.memo` 命中时按已提交顺序保活后代，只在 memo 边界检查同级顺序。Release ABBA 对照更新 memo 外的文字，10,000 行内的 30,001 个保留节点每帧分配量从 480,032 字节降到 0，CPU 声明加提交的 p50 从 835–878 µs 降到 750–759 µs。回归覆盖相邻节点卸载后保留子树的顺序和身份。[测量和复测](memo-experiments.md#8-显式-retained-memo)

- 对照 MyGO `e577a4d7` 的 GStreamer 重复图片检查，Plico 在进入播放态时复用已经发布的预载帧。真实 WebM 回归中，首个时间戳的位图从两张减到一张，后续帧继续更新，跳回首帧仍发布新的图片。[实现与验证](video.md#desktop-gstreamer)

- 对照 MyGO `e577a4d7` 以匿名文件提供可跳转内嵌视频的做法，Plico 用 GStreamer 的可跳转内存源直接读取已有字节。64 MiB 的 Linux Release 对照中，从调用到返回播放器的 p50 从 17.71–17.86 ms 降到 4.50–4.82 µs。真实 WebM 与 MP4 测试覆盖暂停跳转和输入释放。[接口与测量](video.md#desktop-gstreamer)

- 对照 MyGO `e577a4d7` 的 YUV 位图更新，Plico 在 GStreamer 到 wgpu 之间直接读取紧密排列的亮度平面与 NV12 色度平面。I420 的色度仍交织，带行填充的平面仍打包。解码缓冲映射以三帧为上限，保留更多帧的读者继续收到独立的像素。4K Release 基准中，I420 的 CPU 帧交接 p50 从约 1.06 ms 降到 167 µs，紧密 NV12 从约 0.98 ms 降到 0.47 µs。GPU 上传另计。[测量与复测](video.md#nv12-scene-rendering)

- 对照 MyGO `5a65a685` 按住进度条时保留拖动位置的做法，Plico 为 `Slider` 增加 `retain_value_while_pressed()`。视频进度条使用它来保留上一次显示值，直到指针产生新输入或松开。回归用真实指针事件覆盖停住时播放头推进、相同位置重复移动、取消和键盘输入。[运行时回归](../crates/plico-runtime/tests/range_slider.rs)

### 滚动与图片列表的整帧对照

用相同的 1280×800 场景对照 `223d9ae2` 与当前实现。滚动场景包含 56 个隔离图层行及 SVG、渐变和虚线。图片列表包含 864 张封面、圆角卡片和 SVG 徽标，分别测试裁剪边界移动及高亮移动。两个版本在每块 GPU 上以 ABBA 顺序运行，每场景每轮计时 240 帧。表中单位为毫秒，区间取两轮各自的中位数。[滚动与采样代码](../crates/plico-wgpu/src/scroll_visibility_profile.rs) · [图片列表](../crates/plico-wgpu/src/bitmap_board_profile.rs)

| Vulkan 适配器 | 场景 | CPU 到离屏提交 | GPU 执行 | GPU 完成并回收计时 |
| --- | --- | --- | --- | --- |
| Intel ARL | 裁剪边界移动 | 1.445–1.626 → 0.392–0.449 | 2.314–2.316 → 0.479–0.481 | 4.465–4.550 → 1.238–1.266 |
| Intel ARL | 高亮移动 | 0.345–0.350 → 0.079–0.092 | 0.465 → 0.466–0.467 | 1.159–1.196 → 0.883–0.899 |
| Intel ARL | 隔离图层滚动 | 0.824–0.850 → 0.608–0.621 | 2.158–2.159 → 1.726–2.160 | 3.619–3.633 → 2.907–3.381 |
| RTX 5080 | 裁剪边界移动 | 0.711–0.728 → 0.320–0.323 | 0.043 → 0.012 | 0.807–0.827 → 0.376–0.378 |
| RTX 5080 | 高亮移动 | 0.265–0.272 → 0.025 | 0.011 → 0.012 | 0.319–0.329 → 0.071–0.072 |
| RTX 5080 | 隔离图层滚动 | 0.418–0.424 → 0.304–0.343 | 0.060–0.061 → 0.061 | 0.549–0.551 → 0.434–0.509 |

裁剪边界移动的重绘覆盖率从 83.210% 降到 1.079%。高亮移动约为 0.425%，滚动约为 65.021%，两组在各自的两版间一致。滚动的 RTX 5080 整帧 p95 仍有波动，基线为 1.959–1.993 ms，当前为 1.704–2.196 ms。

各版的局部重绘逐帧等于全量重绘，同一适配器上两版的 48 帧像素哈希也一致。计时走正式提交路径，目标是离屏纹理，系统合成与物理屏幕呈现另计。复测可执行 `cargo test --locked --release -p plico-wgpu --lib profile_bitmap_board -- --ignored --nocapture --test-threads=1`，以及将测试筛选改为 `profile_scroll_visibility_end_to_end`。基线对照在 `223d9ae2` 的工作树复制两个测试文件，在 `damage_profile.rs` 注册模块，并用独立的 Cargo target 目录构建，以免共用构建产物。

同一滚动场景也实测了原生 Wayland 窗口。使用独立 KWin 虚拟输出，窗口为 1280×800，Intel ARL Vulkan，每轮预热 24 帧并采样后续 144 次成功提交。基线和当前构建各跑两轮，按 ABBA 顺序交替。下表单位为毫秒，由窗口渲染器的分段 trace 统计。

| 阶段 | 基线 p50 | 当前 p50 | 基线 p95 | 当前 p95 |
| --- | ---: | ---: | ---: | ---: |
| Scene 准备 | 0.358–0.359 | 0.138–0.141 | 0.476–0.492 | 0.292–0.295 |
| 绘制编码 | 0.181–0.183 | 0.182–0.184 | 0.238–0.240 | 0.268–0.278 |
| 交换链 acquire | 0.032–0.033 | 0.032–0.034 | 0.043 | 0.042–0.043 |
| 交换链 present 调用 | 0.055 | 0.054–0.055 | 0.078 | 0.067–0.071 |

包含上述阶段的 `present()` 调用 p95 从 1.465–1.576 ms 降到 1.262–1.283 ms。应用提交间隔 p95 约 18 ms，基线和当前两轮的提交速率区间重叠。探针由 Wayland 重绘事件驱动，计数为应用成功提交次数。物理桌面锁屏，本次无法测量屏幕实际呈现。RTX 5080 在此虚拟输出上无法创建 Vulkan surface。可在未锁屏的 Wayland 会话运行 `RUST_LOG=plico::perf::surface=trace cargo test --locked --release -p plico-wgpu --features window --lib profile_native_wayland_scroll -- --ignored --nocapture --test-threads=1`。[窗口探针](../crates/plico-wgpu/src/window_scroll_profile.rs)

## plugins/game

`plico_game::Camera` 将世界坐标映射到视口，提供指针逆变换、可见世界范围及裁切绘制。`integer_fit` 按物理像素计算画布放大倍数，视口小于画布时保留一倍像素并裁切。在 2× 密度下，通过 wgpu 实际读回验证了移动视角的 96×96 像素色块没有半覆盖边缘，旋转视角保持视口裁切。[摄像机与像素回归](../crates/plico-game/tests/camera.rs)

Gallery 的 `game-view` 展示固定频率模拟和逐显示帧插值。Linux GPU 测试检查两次模拟更新之间的飞船像素；Chromium 使用真实鼠标与键盘事件验证点击开火、持续移动和空格开火。`bun run test:browser-gallery` 复用同一份 WASM 构建运行游戏与视频控件回归。

## plugins/permissionflow

`plico-permissionflow` 提供权限检查、请求、打开系统设置与可取消的等待。Windows 检查摄像头和麦克风的设备、用户与桌面应用三级 ConsentStore 开关，Linux 桌面遵循上游未设门禁的语义。等待使用 250 ms 间隔，取消会唤醒工作线程并返回最后状态。Windows 已交叉编译，真实设置跳转待 Windows 宿主验收。Gallery 的 Permissions 页使用相同 API，控件按状态显示 Request、Guide，工作线程完成后唤醒页面，卸载时取消等待。已用真实指针点击验证已获授权和等待中的按钮会禁用。macOS 已接入辅助功能、录屏、输入监测、完全磁盘访问、音视频、日历、提醒与蓝牙的系统检查和授权，按系统可用的 API 返回状态；请求媒体与个人数据前检查 Info.plist 用途说明。macOS 的非激活面板跟随设置窗口，支持拖拽 App 文件、关闭、替换旧引导与失焦隐藏；多显示器定位、中文和日文文案与强调区间在 Linux 上执行确定性回归。AppKit 代码已在 Apple Silicon 目标交叉编译，真实系统授权和拖放仍待 macOS 宿主验收，iOS 与 Android 权限桥接尚未接入。[权限 API](../crates/plico-permissionflow/src/lib.rs)

Android 宿主按系统版本映射移动端的八类权限。应用将需要的系统授权写入自身 AndroidManifest.xml，通过宿主 worker 调用 `request`。同一 Activity 按序处理弹窗；系统回调重新查询授权，Activity 销毁会唤醒等待中的请求。连接 x86_64 模拟器后，运行 `ANDROID_SERIAL=emulator-5554 scripts/test-android-permissions.sh` 验证系统弹窗的拒绝、允许、打开应用详情和销毁。

iOS 按 MyGO `PermissionFlowPlugin.swift` 支持相机、麦克风、照片、通讯录与通知。应用在 Info.plist 声明要请求的隐私用途，通知使用标准提醒、声音、角标选项；系统授权弹窗关闭后重新读取最终状态。有限照片或通讯录访问计为已授权，设置入口打开本应用的系统页面。

## plugins/watch

`plico_desktop::watch::Service` 为原生应用提供命名目录与文件订阅，变更路径相对订阅位置，支持过滤、递归、配额和主动关闭。Linux 实际文件操作覆盖原子替换、目录改名、符号链接与消费积压时的关闭。精确写入通知只检查命名条目，目录提示只列举直接子项，通知丢失时重新扫描。64 个目录各含 64 个文件的回归分别检查 1、65、4160 个候选条目。macOS 与 Windows 的真实文件通知仍需各自宿主验收，WebView 页面绑定尚未接入。[API 和示例](../crates/plico-shell/src/watch.rs)

原生端可用 `watch_with_mode` 选取 `HintsOnly`、强制轮询或原生服务不受支持时的后备轮询。轻量模式只保留已登记的目录，返回覆盖变化的目录提示，系统丢失通知时返回 `.`。强制轮询使用精确快照比较，订阅关闭会直接中断等待。Linux 真实文件测试覆盖目录数量限制、权限过滤、符号链接替换、独立订阅与轮询改名。[订阅模式回归](../crates/plico-shell/src/watch/tests/modes.rs)

## plugins/render

`plico-render` 提供逐帧组合、序列、颜色插值、静帧、图片序列与视频输出。组合录制和场景录制共用快门采样；GPU 回归逐像素验证了跨输入事件的预乘 RGBA 混合。图片序列在真实 GPU 上导出后重新解码，覆盖带透明通道的 PNG、JPEG 黑底合成、画质和出错后的文件状态。MP4 的 AAC 与 WebM 的 Opus 音轨均经实际导出并解码，验证了局部序列的起止静音、双声道音量和 48 kHz 采样率。按区间导出时，前置帧推进布局和声明，GPU 读回从首个输出帧开始。Linux GStreamer 已实际导出并解码 H.264、HEVC 和 VP9。Windows 与 macOS 系统编码器仍待实机验证。调用方可取消预滚、帧采样和视频发布；回归测试覆盖在最后一帧进度回调内取消并保留原文件。[组合与导出](render.md) · [场景录制](preview.md#程序化录制)

## plugins/loading

Gallery 的 `loading-indicators` 预览包含固定版本的全部 29 种指示器。框架统一处理暂停、恢复、降低动态效果和主题色。GPU 回归验证实际像素、两周期复现，以及 Comet 和 Orbit 的渐变方向。[组件接口与验证范围](mygo-ports.md#loadingdev-加载动画)

与固定版本 MyGO 的像素对照使用 40 DIP 尺寸和一秒周期，分别截取 0 ms、300 ms 的帧，每种像素密度共 58 帧。按 Gallery 行位置对齐并平滑后，1× 的相对墨量误差中位数为 1.83%，4× 为 0.40%；4× 最大值为 Ripple 在 300 ms 的 1.72%。该测量只覆盖这两个相位。[复现命令和误差定义](../scripts/loading-parity/README.md)

## plugins/preferences

原生应用可通过 `plico_desktop::Preferences` 保存可序列化的设置。它在 `AppDirectories::data_dir` 下创建 `preferences.json`。多个线程共享同一实例的读缓存，各写入者在替换文件前加锁合并最新数据。首次读取遇到 I/O 错误会在下次访问时重试。无窗口应用可以直接启用 `plico-platform/preferences`。

```rust
use plico_desktop::{AppDirectories, AppDirectoryConfig, Preferences};

let app = AppDirectoryConfig::new("dev", "Example", "Reader");
if let Some(dirs) = AppDirectories::resolve(&app, "resources") {
    let settings = Preferences::new(&dirs);
    let mut recent = settings.get::<Vec<String>>("recent").unwrap_or_default();
    recent.push("chapter-1".to_owned());
    settings.set("recent", &recent)?;
}
```

## ui/netimage

- 原生 `plico-netimage` 负责有界 HTTP 下载、条件请求、磁盘缓存和离线回退。已解码图片由宿主的 `ImageLoader` 在窗口间复用。最多六个工作线程优先取最近入队的图片，跳过离屏超时任务。系统发出内存警告时，Gallery 宿主按最近使用顺序将缓存缩减到原字节数的四分之一。[HTTP 用例](../crates/plico-netimage/tests/http.rs)
- `net_image` 接收宿主提供的图像字节和到达时间。占位图与完成图共享语义节点；默认 Cover，淡入 180 毫秒。图库动画页沿用 WebP/GIF 多帧播放，依据实际下载来源和等待时间决定是否淡入。组件预览用虚拟时钟控制到图、缓存命中和缩略图尺寸。[组件交互](../apps/gallery-bun-tests/tests/net-image.test.ts) · [GPU 回归](../apps/gallery-bun-tests/gpu/net-image.test.ts)
- 宿主可用 `ImageLoader::preload(&cache, urls)` 预取编码文件，与可见图片共用工作线程。预取完成后，首次展示才解码。离屏超时只影响展示请求。[预取测试](../crates/plico-netimage/tests/preload.rs)
- `ImageLoader::forget` 可同时移除同一 URL 的磁盘文件及各尺寸解码结果。`clear` 清空两级缓存。在途任务通过显式加载上下文识别失效，避免清理后重新写入旧图。[失效测试](../crates/plico-netimage/tests/invalidation.rs)
- Gallery 的 `net-image--vector` 展示网络 SVG 的 Cover、Contain 和淡入。矢量图保留固有尺寸，解析器支持几何图元、渐变、裁剪与本地图元引用，并限制输入大小、画布与树的复杂度。文本、样式表、滤镜、蒙版、图案及嵌入图片暂未支持。

## audio

- PCM WAVE 支持 8/16/24/32 位整数与 32/64 位浮点、扩展格式、按帧定位和 16 位 PCM 导出。波形分析逐批读取前两个声道，并保留最后一段不足整组的帧。Gallery 的 `audio-waveform` 可切换三种分辨率。[WAVE 契约](../crates/plico-audio/tests/wav.rs) · [展示页测试](../apps/gallery-bun-tests/tests/audio-waveform.test.ts)
- 对照 MyGO `e577a4d7` 的 `ReadPeaks`，Plico 按波形分组累计极值，在分组结束时统一限幅。单声道和双声道直接遍历连续样本，多声道仍取前两路。Linux Release ABBA 对照读取 60 秒、48 kHz 的内存 PCM，每轮预热 4 次并计时 32 次。每 64 帧一个峰值时，双声道 p50 从 11.78–11.82 ms 降到 1.74–1.76 ms。每 4,097 帧一个峰值时，p50 从 12.82–12.83 ms 降到 1.69–1.71 ms。计时覆盖 PCM 批次读取和峰值归约，压缩音频解码另计。可运行 `cargo test --locked --release -p plico-audio --lib profile_waveform_reduction -- --ignored --nocapture --test-threads=1` 复测。[实现与回归](../crates/plico-audio/src/peaks.rs)
- 沿用 MyGO `e577a4d7` 的 `ReadSound`，Plico 在读到第一批样本后根据已知帧数做有上限的预留，读取尾段时释放多余容量。读取内存 PCM 的 Release 对照耗时重叠。本地 WAVE 的批次读取进一步把格式分派移到样本循环外。60 秒、48 kHz 双声道内存 WAVE 的 Release ABBA 对照中，32-bit PCM 的 p50 从 2.15–2.24 ms 降到 1.22–1.31 ms，24-bit 从 2.48–2.59 ms 降到 2.12–2.37 ms，16-bit 的区间重叠。每轮预热 4 次并计时 24 次。计时覆盖读取与转为 `f32`，磁盘 I/O 和播放另计。可运行 `cargo test --locked --release -p plico-audio --test wav profile_wav_pcm_read -- --ignored --nocapture --test-threads=1` 复测。[PCM 转换](../crates/plico-audio/src/wav.rs) · [容量回归](../crates/plico-audio/src/memory.rs)
- 启用 `codecs` 后，`open_decoder` 可根据文件内容识别 MP3、FLAC、Ogg/Vorbis、ADTS AAC 和 MP4 音频。用项目自制的双声道样本验证了 AAC-LC、FLAC、ALAC 的 MP4 封装和分片 AAC MP4。已验证六声道 FLAC 的源声道顺序、定位，以及播放与波形只使用前两路。明确声明 HE-AAC 或 HE-AAC v2 的 MP4 音轨不参与选轨，ADTS 中隐式 SBR 未验证。[编码夹具与定位测试](../crates/plico-audio/tests/codecs.rs)
- 参考 MyGO `a770edf3`，可定位的原生 FLAC 在打开时跳过 ID3 和可选 FLAC 元数据，长距离跳转直接定位到编码帧，再解码到准确的样本。定位失败会回退到顺序解码。Release 基准用已读入内存的 180 秒、48 kHz 双声道 FLAC 执行四次非单调跳转，取 11 轮中位数。正弦波从 103.924 ms 降到 0.112 ms，粉红噪声从 131.597 ms 降到 0.223 ms。设定 `PLICO_FLAC_BENCH_INPUT` 后可运行 `cargo test --locked --release -p plico-audio --features codecs --lib benchmark_flac_seek -- --ignored --nocapture` 复测。[解码路径与基准](../crates/plico-audio/src/codecs.rs) · [元数据跳读测试](../crates/plico-audio/tests/codecs.rs)
- 应用可用 `register_format` 注册自己的文件签名与解码器。`open_decoder_with_format` 返回匹配名，`Sound::decode` 和 `Stream::open` 使用同一探测路径。支持单字节通配符、非零起始偏移和 ID3 标签后匹配，且自定义解码器仍从原始标签处读取。[注册与解码测试](../crates/plico-audio/tests/formats.rs)
- `Stream` 在后台解码。混音器读取时能区分暂时缺数据和播放结束。跳转会丢弃过期的解码结果，选区循环保留一次前奏。[流式测试](../crates/plico-audio/tests/stream.rs)
- `Player` 将内存音频或流混成 48 kHz 立体声。每个播放器独立控制速度、音量、左右平衡和循环。降采样使用有界 Kaiser 窗 sinc 滤波器；启动、暂停和增益变化按上游规则处理。块边界、声道能量、频率响应与采样精度都有离线测试。[混音](../crates/plico-audio/tests/mixer.rs) · [重采样](../crates/plico-audio/tests/resample.rs)
- 可选的 WSOLA 保持音高模式使用约 16 毫秒的重叠窗；不同速度、运行中切换和流式恢复均用实际 PCM 样本验证。[变速测试](../crates/plico-audio/tests/stretch.rs)
- 桌面宿主可启用 `plico-audio/output`，调用 `AudioOutput::start`、`stop` 并用 `take_error` 观察设备错误。切换默认设备后，`reopen_default` 保留播放器并重新打开输出。优先使用 48 kHz 双声道，其他设备采样率经过重采样。单声道取左右均值，多声道输出使用前两路，其余静音。Linux 已从 PipeWire 虚拟输出回录示例音调，ALSA null 已验证停止和恢复；Windows GNU 和 macOS arm64 已交叉编译。输出空闲五秒后释放设备，再次播放时重新打开。设备不可用时以静音时钟推进播放，每两秒重试。播放器根据设备提供的回调与呈现时间估算已听位置，支持订阅自然播放结束。移动和浏览器的输出仍待迁移。[播放进度与结束事件测试](../crates/plico-audio/tests/position.rs) [播放示例](../crates/plico-audio/examples/play-tone.rs) · [设备生命周期测试](../crates/plico-audio/tests/output.rs)

## plugins/sqlite

原生宿主可用 `plico-sqlite` 的独立连接执行参数化查询、原子批处理和只读访问。等待同一连接、SQL 执行中和跨连接锁竞争均支持取消。已验证 SQLite 扩展错误码、回滚、关闭、FTS5、RTree 和 JSON；Linux 运行测试，Windows GNU 交叉编译链接。捆绑 SQLite 3.53.2，上游固定 3.53.4。WebView IPC 绑定尚未迁移。[数据库行为](../crates/plico-sqlite/tests/database.rs) · [取消测试](../crates/plico-sqlite/tests/cancellation.rs)

## i18n/plural

`plico_i18n::match_locale(&preferred, &supported)` 以 MyGO 的高置信度门槛匹配可读的语言和书写系统，返回应用提供的原始拼写。Gallery 日历用它在现有目录中选择日期格式。`base(tag)` 提取基础语言。246 组 Go／CLDR 输入已与 MyGO 返回值逐项对照，另有 POSIX 区域、历史别名和热缓存零分配回归。[语言匹配](../crates/plico-i18n/src/matching.rs) · [对照用例](../crates/plico-i18n/tests/language_match.rs)

`plico_i18n::plural_rules(locale, kind)` 提供 CLDR 基数和序数规则，支持查询该语言使用的类别。应用可以直接传整数，或用 `plural_operands("1.00")` 保留小数末尾的零。紧凑写法 `1.2c6` 会保留指数。规则数据为 7,082 字节，独立于应用安装的消息语言。回归复用上游 ICU 对照数据，每次执行 65,670 次分类比较。[接口和十进制解析](../crates/plico-i18n/src/plural.rs) · [对照测试](../crates/plico-i18n/tests/locale/plurals.rs)

## ui/access_live

桌面 AccessKit 宿主与 Bun 测试驱动共用窗口级播报历史。读屏器接入时，已有内容保持安静。之后按帧合并日志新增分支，读出状态区的新文本，并将新出现或文本发生变化的警告送到高优先级通道。模态窗口只暴露其可访问子树。Linux 已在隔离会话中验证 AT-SPI 事件的文本、优先级及重复告警去重。[桌面复验与 Bun API](testing.md#linux-screen-reader-announcements)

### SF Symbols

`plico-sf-symbols` 对照 MyGO `2b2ff53d` 的 `plugins/sfsymbols` 实现。应用通过 `names()` 查询本机目录，通过 `image()` 获取共享 RGBA 位图，或直接用 `symbol()` 声明带语义名称的控件。macOS 11 及以上由 AppKit 绘制，支持九档笔画粗细、填充变体和自然比例。其他平台及本机缺少指定符号时使用调用方提供的 SVG，也可保留空白图标位。Gallery 的 Icons → SF Symbols 同时展示三种配置。Linux 可通过 `bun run test:rust -- -p plico-sf-symbols` 验证回退与缓存，macOS 原生笔画、居中及透明度检查已接入 `bun run test:macos`。

### Gamepad

`plico-gamepad` 对照 MyGO `2b2ff53d` 的 `plugins/game/gamepad`，提供 17 个标准按钮和 4 个摇杆轴。每帧调用 `Gamepads::poll()` 更新连接与快照，保留上一帧的 `State` 可用 `just_pressed` 和 `just_released` 获取边沿。原始轴保留摇杆中心附近的细微运动，`left_stick()` 和 `right_stick()` 应用 0.15 径向死区。断连的 `Pad` 句柄会回到中性状态，再次连接会产生新句柄。

桌面后端使用 gilrs 的 evdev、XInput 和 macOS IOKit。Linux 构建需要 libudev 开发文件，读取控制器需要当前会话的输入设备访问权限。浏览器使用 W3C Gamepad API，按浏览器暴露的槽位与硬件名称管理身份。安全上下文、用户交互和浏览器权限会影响可见设备。运行 `bun run test:browser-gamepad` 可在 Chromium 验证可控设备快照和断连；Linux 主机具备可写的 `/dev/uinput` 时，用 `bun run test:rust -- -p plico-gamepad --test uinput -- --ignored` 验证真实内核热插拔。
