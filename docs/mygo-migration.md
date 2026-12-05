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

- Linux 托盘订阅 D-Bus 的 StatusNotifier watcher 注册和退出事件，替代固定三秒轮询。借鉴 MyGO `79450a1d`，连续请求在下次宿主轮询前合并为一次唤醒。隔离 D-Bus 测试覆盖 watcher 晚上线、托盘宿主变化以及 watcher 交接。[监听器回归](../crates/plico-shell/src/desktop/tray_host/tests.rs)
- 参考 MyGO `79450a1d` 的 Metal 清理计时器，Plico 允许两秒 GPU 空闲清理复用此后 200 ms 内已安排的事件循环唤醒。合并覆盖同一事件循环内的多个窗口，UI、HUD 和弹出窗口的截止时间保持精确。单独的清理仍在原时间唤醒。确定性测试覆盖边界、提早的 UI 截止时间和不同的窗口遍历顺序。[Plico 调度](../crates/plico-shell/src/app/event_translate.rs) · [GPU 空闲回收](../crates/plico-wgpu/src/window.rs)
- 富文本对照 MyGO `1cda950d`，在段落排版后保存行内附件的位置，绘制时只提交与视口相交的对象。无附件的段落跳过对象扫描。可访问性使用同一组位置，段落内滚动回归验证了视口两端的不同图片。[排版实现](../crates/plico-editor/src/richtext/editor/layout.rs) · [滚动回归](../crates/plico-editor/tests/richtext_view.rs)
- 富文本选区、背景和 IME 下划线按视口查询 Parley 的行范围。文字选区包含双向排版、组合字符、硬换行和行内附件时，逐项比对完整 Parley 选区几何。11,112 行混合文字样本的选区几何中位数从 19.435 µs 降到 7.473 µs。可运行 `cargo test --locked --release -p plico-editor --lib benchmark_viewport_selection -- --ignored --nocapture` 复测。[选区实现与基准](../crates/plico-editor/src/richtext/editor/selection_paint.rs)
- 控件文字引用已缓存的字形片段，滚动只更新片段变换。Release 下，包含约 12.7 万条字形命令的混合文字长段落，120 次滚动的控件绘制记录中位数从 52.49 ms 降到 0.33 ms。含场景展开仍需 27.51 ms，首次整段排版、字形编码及绘制准备仍有窗口化空间。1.5× 缩放下的 GPU 回归验证了圆角裁剪内滚动像素与展开后全量重绘一致。可运行 `cargo test --locked --release -p plico-editor --test richtext_view benchmark_wrapped_paragraph_scroll -- --ignored --nocapture` 复测 CPU 路径。[滚动基准](../crates/plico-editor/tests/richtext_view/scroll_profile.rs) · [GPU 像素测试](../crates/plico-wgpu/tests/glyphs.rs)
- wgpu 使用实际墨迹边界跳过裁剪区外的字形位图。Linux 在 Cairo 分配位图前剔除，便携后端在合成整条字形位图前剔除。同样亚像素相位的字形段可跨行复用位图。Linux Release 下，同一份 110 行样本从全部可见切到 160 px 高的视口，绘制条目从 329 降到 17，准备中位数从 1.093 ms 降到 0.252 ms。可运行 `cargo test --locked --release -p plico-wgpu --test glyphs profile_positioned_glyph_viewport -- --ignored --nocapture` 复测。[绘制准备和像素回归](../crates/plico-wgpu/tests/glyphs.rs)
- 富文本将 Parley 排好的字形按 16 行分组，在场景展开前排除离开视口的分组。Linux 的墨迹范围来自 Cairo。非平移变换及无法测量的分组走完整绘制。240 px 视口内，混合文字样本首屏展开的字形命令从 129,546 条降到 302 条，暖滚动的绘制记录加场景展开中位数从 23.893 ms 降到 32.360 µs。首次编码与展开从 71.015 ms 增到 88.524 ms，这组数字均从排版结束后计时。GPU 回归覆盖 1.5× 像素密度、部分露出的组合附标、圆角裁剪、双向文字和删除线。可运行 `cargo test --locked --release -p plico-wgpu --test glyph_windows profile_glyph_window_scene_expansion -- --ignored --nocapture` 复测。[字形分组](../crates/plico-renderer/src/text/glyph_windows.rs) · [像素回归和基准](../crates/plico-wgpu/tests/glyph_windows.rs)
- macOS、Windows 和 Web 接入同一套分组。便携后端用 Swash 的轮廓与彩色位图位置计算保守墨迹范围，按字形缓存测量。Linux 上执行同一份 Swash 代码验证了小数位移后的实际栅格像素覆盖。Release CPU 基准从 129,548 条命令降到 304 条，暖滚动的记录加展开中位数从 27.448 ms 降到 34.872 µs。三个目标均通过编译检查。可运行 `cargo test --locked --release -p plico-wgpu --lib profile_portable_glyph_windows -- --ignored --nocapture` 复测。[Swash 墨迹测量](../crates/plico-wgpu/src/portable_glyphs/ink.rs) · [测试与基准](../crates/plico-wgpu/src/portable_glyphs/tests.rs)
- 富文本宽度变化时保留已塑形段落，只重新断行、对齐、调整行内图片尺寸和索引。样本包含中日韩文字、双向文字及彩色字形，Release 下重排中位数从完整塑形的 310.770 ms 降到 2.909 ms。与冷排版逐项比对断行、行指标、光标几何、图片位置和绘制命令。可运行 `cargo test --locked --release -p plico-editor --lib profile_rich_text_rewrap -- --ignored --nocapture` 复测。[重排测试与基准](../crates/plico-editor/src/richtext/editor/layout_tests.rs)
- 对照 MyGO `4139cefe`，已知内容宽度的原生文本叶子跳过固有宽度探测，基线复用同一宽度的排版指标。两段带内边距的小数宽度文本在 Taffy 基线对齐回归中，原生排版请求从 18 次降至 12 次，文字高度与基线位置一致。[布局回归](../crates/plico-renderer/src/layout/native_text/tests.rs)
- PNG 缩略图已有逐行解码。Markdown 表格直接消费解析器事件，已避免上游修复的二次拆分。MyGO 的近期 flex 快路径由自有排版引擎内部实现，Plico 继续用 Taffy 的布局契约。[PNG 实现](../crates/plico-renderer/src/image/png_thumbnail.rs) · [表格解析](../crates/plico-markdown/src/table.rs)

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
