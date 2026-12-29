> 当前开发路径已迁移：桌面热重载、动态 ABI 与模块加载器已移除。使用 [JSON 场景预览与编译重启](preview.md)。下文旧实验中的热重载结论仅作历史记录。

# 实现状态与边界

## Linux 原生窗口

Linux 的 wgpu 宿主在设置了非空 `WAYLAND_DISPLAY` 或 `WAYLAND_SOCKET` 时选择
`plico-window-wayland`。单窗口、多窗口、窗口工厂和扩展共用事件循环。宿主接入
HUD、录屏、帧记录、AccessKit、剪贴板和嵌入视图生命周期。原生菜单使用
xdg_popup。合成器可翻转、平移或缩小菜单，滚动和键盘导航仍可到达全部条目。原生菜单按滚动方向逐行移动，半格滚轮和小幅触控板滚动会累积。即使菜单没有输入抓取，键盘焦点离开菜单及其宿主时也会关闭。
Wayland 菜单使用显式输入抓取时，只转发该席位的输入，并以该席位的焦点决定何时关闭。其他席位对父窗口的操作可照常投递。
Wayland 剪贴板可读取带 charset 参数的纯文本和 HTML，支持 UTF-8 和 ISO-8859-1，优先选择显式声明 UTF-8 的格式。
Wayland 剪贴板可将 PNG、JPEG 或 WebP 解码为 RGBA。显式请求 JPEG 或 WebP 时也可读取原始字节。
输入法优先使用 text-input-v3，也支持 Weston 14 提供的 text-input-v1。两个协议都缺失时，仍可使用普通键盘输入和 Compose。
两种协议的预编辑、删除和提交仅投递给原输入会话。切换输入框或重启会话后，已排队的旧编辑会被丢弃。 WebView 的输入法编辑切换到 GTK 线程后会再次校验原输入客户端。
键盘 dead key 和 Compose 由每个席位的 XKB 组合状态处理，键盘焦点离开窗口后清除未完成的序列。
Wayland 修饰键事件可以先于键盘焦点到达。宿主在新窗口接收焦点后转发该席位的修饰键，确保首个按键能识别已按住的 Shift 等组合键。
键盘连发按席位处理。改变连发设置、移走键盘焦点或移除设备时，旧的连发及时停止。支持 wl_keyboard v10 的合成器可直接提供连发事件。客户端生成的连发按当前修饰键计算，事件循环暂时繁忙时跳过错过的节拍。
启动与热接入的席位都按合成器能力绑定到 wl_seat v10。协议测试覆盖无席位启动、两次热接入、合成器键盘连发、半格滚轮和拔除后的焦点清理。
文件打开、保存和目录选择通过 xdg-foreign 绑定到发起请求的窗口。优先使用 v2，只公布 v1 的合成器走 v1。两条路径都会在窗口隐藏时撤销旧标识，并在表面重建时重新导出。
如果文件选择门户不可用，宿主按需加载 GTK 文件选择器，沿用发起窗口的标识。父窗口隐藏或关闭时，请求会取消。用 `bash scripts/wayland-dialog-smoke.sh --without-file-portal` 验证回退。
门户和 GTK 同时不可用时，宿主使用 Plico 文件选择器，支持打开、多选、保存和选择目录。目录读取在后台执行。保存到已有文件需要明确确认。用 `bash scripts/wayland-dialog-smoke.sh --builtin-file-chooser` 验证。
合成器没有导出协议时，文件门户和消息框仍可使用，窗口堆叠由合成器决定。发起窗口释放时，宿主取消待处理的请求。对话框集成测试会悬置一个文件选择请求，释放窗口并确认门户请求的 D-Bus 连接在应用退出前已断开。用 `WAYLAND_DIALOG_COMPOSITOR=weston bash scripts/wayland-dialog-smoke.sh` 验证无父句柄的流程。
系统消息框在首次调用时优先动态加载 GTK 4，找不到库或缺少所需符号时回退到 GTK 3，并导入同一个 Wayland 父窗口标识。应用已链接 GTK 时沿用同一主版本。默认 Linux 构建无需链接 GTK。启用 Linux WebView 或 X11 剪贴板时，对话框复用现有 GTK 3 线程。父窗口关闭时，尚在队列中的消息框会直接取消。
GTK 不可用时，Plico 用自己的 Wayland 窗口展示消息框。子窗口在首次提交前绑定发起窗口，并在合成器支持 xdg-dialog-v1 时同时发送模态提示。消息框打开时，宿主拦截父窗口的交互。父窗口隐藏或关闭时，当前和排队中的请求都会取消。用 `bash scripts/wayland-dialog-smoke.sh --without-gtk` 实测回退、父窗口绑定、键盘确认与取消。
用 `bash scripts/wayland-dialog-smoke.sh` 验证 KWin 导出的窗口标识、门户参数、选择结果和 GTK 消息框的确认。
合成器提供 PRIMARY 协议时，选中文本可用中键粘贴，独立于普通剪贴板。密码、分格验证码和预编辑文本不会发布。
宿主遵循桌面门户提供的 `gtk-enable-primary-paste` 设置。
窗口可通过 `TreeView::pointer_constraint` 请求限制或锁定指针，锁定后通过 `on_relative_motion` 接收相对位移。
仅在窗口同时具有键盘和指针焦点时申请，合成器不支持时保留普通光标。
每个 Wayland 席位独立管理键盘、指针、触屏、数位笔、输入法、拖放和剪贴板。最后一个键盘离开时窗口才失焦。每个窗口的 Tree 仍共用一个控件焦点。
窗口的 `WindowMetrics::focused` 使用真实的键盘焦点。xdg-toplevel 的 activated 状态仅用于合成器要求的装饰外观，不能让无键盘焦点的窗口误报为聚焦。
当最后发布修饰键的键盘离开时，窗口恢复仍聚焦的键盘的修饰键状态。各按键事件始终携带各自席位的修饰键。
控件的主键和次键按压归属于发起它的指针，另一设备的松手或取消不会触发或结束这次点击。多点触控仍由控件的手势捕获处理。
同一席位上的鼠标、触屏和数位笔各自保留有效按压。输入事件记录收到时的按压序列号，快速重新按下时，之前排队的移动事件不会启动新的窗口拖动或拖放。
支持 wl_touch v6 时，触屏可通过 `PointerProperties::touch_geometry` 报告接触椭圆的逻辑直径和方向。触点的位置与几何数据按协议帧合并，复用触点 ID 时不会沿用旧数据。
数位板事件通过 `PointerProperties::tablet_tool` 提供笔尖、橡皮擦等工具类型。协议测试验证工具移到另一块数位板后仍保留该类型。
数位笔滚轮在当前笔尖位置发送行滚动事件，使用合成器提供的整格计数。协议测试覆盖正反方向和未满一格的输入。
数位板本体的快捷键、触控环、触控条和模式切换通过 `TreeView::on_tablet_pad` 或 `TreeServiceApp::on_tablet_pad` 交给合成器指定的窗口。支持 tablet-v2 版本 2 时也会转发旋钮。触控环和触控条失去焦点或设备拔除时取消接触，测试覆盖切换窗口时丢弃旧窗口的未完成采样。
模态对话框和原生菜单打开期间会拦截发往其父窗口的数位板操作。期间松开的按键和触控会转成取消事件，以便应用清除按住状态。带输入抓取的菜单按席位拦截。
窗口绝对位置与堆叠由合成器管理。启用 `linux-webview` 后，WebKitGTK 4.1 在独立 GTK 线程离屏绘制，Tree 在网页槽位内合成最近一帧。此路径使用 CPU 像素传输，WebKit 的硬件合成已关闭。
不透明的呈现表面向合成器声明完整不透明区域。使用透明合成的窗口保留实际像素的 Alpha，包括自绘圆角和背景模糊。
`WindowOptions::floating_overlay()` 在支持 layer-shell 的合成器上使用 overlay 层，鼠标穿透且不会获取键盘焦点。合成器提供显示器逻辑坐标时，可以按初始位置选择显示器并放置窗口。其余合成器沿用普通 Wayland 窗口路径，堆叠由合成器管理。
支持 layer-shell v2 时，这类浮窗可以在运行时切换置顶和置底。窗口隐藏后重新显示时会恢复请求的层级。普通 xdg-shell 窗口的堆叠仍由合成器管理。
独立性能 HUD 在支持 layer-shell 的合成器上使用不透明、鼠标穿透的右上角窗口。扩展也可用 `place_window_top_right` 给这种窗口设置逻辑边距。

`plico-window` 共享宿主、帧调度和 GPU 绘制契约。Linux 上检测到 `WAYLAND_DISPLAY` 或 `WAYLAND_SOCKET` 时使用原生 Wayland，否则使用基于 x11rb 的原生 X11。无需额外 feature。Windows 默认使用原生 Win32 驱动，macOS 默认使用原生 AppKit 驱动。

[AppKit 驱动](../crates/plico-window-appkit/README.md) 通过 Intel 和 Apple Silicon 交叉检查。Intel macOS 虚拟机验证了双窗口创建、隐藏重开、线程唤醒、调整大小、中文预编辑与提交。该环境无 Metal 设备，尚未验证 GPU 呈现和跨屏刷新率切换。
X11 支持 XIM 预编辑和提交（行内预编辑取决于输入法设置）、XDND 双向拖放、主题光标、RandR 显示器信息和对话框父窗口。拖出暂不显示拖动预览图。
`bash scripts/x11-windows-smoke.sh` 验证多窗口生命周期，`bash scripts/x11-input-smoke.sh` 使用隔离的 Xvfb 和 Fcitx5 拼音验证中文输入和窗口间拖放。后者需要 xdotool、dbus-run-session 和可用的 Vulkan 驱动。
Linux、Windows 和 macOS 桌面宿主的正常依赖树不再包含 Winit。wgpu 的 Wayland 交换链回归测试通过直接连接合成器创建测试窗口。
独立构建的 `plico-window-wayland` 也启用 wgpu 的 Wayland 呈现反馈与 Vulkan 交换链支持，无需引入 Winit。

Windows 可用 `cargo run --locked -p plico-window-win32 --example win32-counter` 运行原生 Win32 示例。直接依赖 `plico-window-win32` 并调用 `run_source(TreeSource::for_window(view, &options), options)` 即可使用不依赖 Winit 的单窗口路径。多窗口宿主可通过 `Win32Loop` 实现的 `Driver` 接口分别管理窗口、模态对话框和弹出窗口。

Windows 应用可以直接使用 `plico_desktop::run_tree`，无需额外 feature。它与 Linux 共用多窗口宿主。默认配置自动注册剪贴板和无障碍服务，WebView2 需启用 `windows-webview`。低层 `plico_desktop::win32::run_source` 只处理单窗口和窗口控制请求。

在交互式 Windows 11 桌面上运行 `mise run test:rust -- -p plico-window-win32 --lib -- --include-ignored --test-threads=1`，再运行 `mise run test:rust -- -p plico-shell --test native_windows -- --ignored --test-threads=1`。GNU 工具链需将 x64 WebView2Loader.dll 放在测试程序旁或加入搜索路径。透明弹窗依赖 DirectComposition。

在带桌面和图形驱动的 Windows 上执行 `mise run test:rust -- -p plico-window-win32 --lib -- --include-ignored --test-threads=1`。Wine 下的 Vulkan 测试覆盖消息、输入、窗口生命周期和 Tree 呈现，不验证 Windows 11 的 DWM 材质、真实输入法或多屏 DPI 切换。

`bash scripts/wayland-webview-smoke.sh 1.5` 在不设置 DISPLAY 的独立会话验证网页输入、Tab、点击、滚动、隐藏恢复和缩放，需要 Fakeland、WebKitGTK 4.1 和 Tesseract 英文模型。
网页脚本对话框和文件选择器使用宿主的 Wayland 父窗口标识。隐藏和恢复窗口后，网页保留状态，后续弹窗绑定重新创建的窗口。`bash scripts/wayland-webview-dialog-smoke.sh` 在 KWin 上验证两个弹窗导入宿主标识。
`bash scripts/wayland-resize-smoke.sh` 在独立 KWin 会话中验证无边框窗口最右一列可点击，内容区外的缩放热区遵守轴向限制。
最大化、全屏和贴边布局保留进入前的普通窗口尺寸。合成器退出这些布局时若未指定某一轴的尺寸，该轴恢复为原来的值。
Wayland 平铺时在 `WindowMetrics::tiled_edges` 中报告贴边方向。无标题栏的自绘窗口使用直角轮廓，并撤销贴边一侧的外置缩放热区。恢复浮动布局时恢复原先的轮廓与阴影。
连续切换最大化或全屏时，宿主先基于尚待处理的请求计算下一步，窗口尺寸和状态仍以合成器的配置为准。自绘标题栏和窗口命令共用这条路径。
普通可调窗口按应用的最小和最大尺寸处理合成器建议的浮动尺寸。未指定尺寸的轴会参考建议的工作区范围，同时保留原来偏好的普通窗口尺寸。
固定尺寸的普通窗口可由应用主动调整，Wayland 尺寸约束会同步计入自绘标题栏。
运行时标题在窗口隐藏后重建或切换系统装饰时仍然有效，`RestoreTitle` 恢复窗口初始标题。
窗口隐藏且释放表面后，最大化和全屏命令会更新下次显示的状态；关闭命令可直接释放逻辑窗口。
隐藏窗口时，宿主从 Wayland 驱动保存最新配置及尚在处理的最大化或全屏请求，避免在调整窗口后立即隐藏时恢复到旧模式。
隐藏窗口并释放表面时，鼠标按压、屏幕触点、数位笔接触、数位板操作、触控板手势和连续滚动会收到取消事件。已排队的指针松开事件也会转成取消，避免隐藏窗口时触发点击。恢复窗口后由新表面重新接收输入。
释放表面也会清除键盘焦点和修饰键，停止按键连发并结束输入法预编辑。text-input-v3 协议测试覆盖释放后丢弃旧提交，以及重建窗口后拒绝过期的输入法响应。
键盘离开窗口或被移除时，原窗口会收到该席位仍按住的键的合成释放。双席位测试覆盖一个键盘移走、另一个键盘仍保持窗口焦点的情况。合成释放会清除切换按钮的按住状态。
桌面宿主合并来自驱动的取消和宿主的焦点清理。应用在预编辑和按压结束后收到一次窗口失焦。
`bash scripts/wayland-input-smoke.sh` 验证分数缩放下的多点触控、捏合中心、旋转方向和滑动取消，以及触摸板按住手势的起点、手指数、结束与取消。合成器支持 pointer-gestures v3 时，Plico 会提供 `GestureEvent::Hold`；指针设备移除时也会取消进行中的按住手势。
触摸板滑动及捏合中的平移、旋转和缩放使用同一个起始坐标，并随应用缩放换算。光标在手势中途移到另一栏时，手势仍按起点投递。
高分辨率鼠标的半格滚动和整格滚动都保留滚轮的行模式，可继续使用控件的滚轮平滑滚动。触控板双指滚动使用像素模式。Fakeland 输入测试覆盖这两条路径。
Wayland 的连续轴滚动也使用像素模式，例如按住鼠标键滚动。双指和连续轴滚动沿用手势开始时的坐标，移动指针后仍按原坐标投递。两个轴全部停止才结束一次手势。合成器省略停止事件时，切换到滚轮、移除设备或隐藏窗口会取消旧手势。
鼠标的前进、后退侧键投递 `BrowserForward`、`BrowserBack` 导航键事件，沿用桌面应用的历史导航。其他标准鼠标按键有独立的状态位，移动时保留，松开或设备移除时清空。
鼠标松键后短暂保留打开菜单所需的点击序列号；离开内容表面或移除设备时立即清除。鼠标设备移除时，取消事件使用指针离开前的最后位置。
`mise run test:rust -- -p plico-window-wayland --lib` 用进程内合成器验证数位笔压力、倾角、侧键、光标、设备移除、双席位触点隔离和双键盘跨窗口焦点。
合成器缺少 cursor-shape 协议时，鼠标和数位笔使用系统 Xcursor 主题的共享内存缓冲区。 主题光标带有多帧时，即使指针静止也按主题延时播放，无需重绘窗口内容。主题也不可用时，回退到内置箭头。常规库测试覆盖这些路径的缩放、隐藏和恢复。
合成器改变鼠标光标的缓冲区缩放比例时，内容区和自绘装饰区都会立即重载当前光标。测试覆盖鼠标静止时从 1 倍切到 2 倍。
`bash scripts/wayland-hotkeys-smoke.sh` 在隔离的 KWin、用户目录和会话总线上连续启动两次示例，验证同一应用的两条快捷键共用一个 Portal 会话、重启后复用已保存的绑定和应用名，并检查窗口隐藏、恢复及键盘焦点。按下和松开信号按到达顺序处理。
用 `bash scripts/wayland-counter-smoke.sh 1.75` 检查分数缩放、输入、窗口调整和跨屏热插拔。
收到首个有效的分数缩放值前，窗口按合成器给出的整数缩放绘制。无 viewporter 时使用精确尺寸的整倍缓冲区，旧版合成器从输出事件读取整数缩放。
窗口只在逻辑尺寸、像素裁剪或缓冲区缩放变化时更新对应的 Wayland 属性。进程内测试核对重复呈现仍请求帧回调，并分别验证仅缩放和调整尺寸时发送的协议请求。
Wayland 窗口报告当前输出的物理分辨率和标称刷新率。跨多个输出时以最先进入且仍承载窗口的输出为准，竖屏尺寸按方向交换，输出改模式或拔除后会更新。帧统计优先使用呈现反馈，缺少有效反馈时显示标称刷新率。
呈现时钟支持 Linux 的单调时钟、原始单调时钟和启动时间。窗口停止重绘后仍会处理已提交帧的呈现反馈。`bash scripts/wayland-weston-smoke.sh` 在嵌套 Weston 14 中验证鼠标输入、自绘标题栏关闭和实际呈现记录，需要 Fakeland、Weston、Tesseract 和 jq。
原生 Wayland 复用窗口驱动已枚举的全局对象，在第一次缓冲区提交前绑定呈现反馈协议，无需同步往返。无头 Weston 测试覆盖 1× 静态窗口的一次提交及 2× 输出缩放。
`bash scripts/wayland-sway-smoke.sh` 在嵌套 Sway 中验证键盘导航、文字输入与退格、浮动窗口缩放、1.5 倍分数缩放和全屏恢复。加 `ime` 参数会在私有 D-Bus 会话中启动 Fcitx5，并验证 text-input-v3 拼音预编辑和提交。本次实测使用 Sway 1.10.1 与 wlroots 0.18。
`bash scripts/wayland-sway-smoke.sh outputs` 用 Sway 的两个嵌套输出验证停用和重新启用 1.5 倍输出。脚本断言 Sway 将工作区和窗口迁到剩余输出，切回迁移后的工作区后验证缩放回到 1 倍，再移动回重新启用的输出并验证 1.5 倍。
Wayland Vulkan 优先使用交换链支持的 Mailbox，缺少支持时使用 FIFO。Mutter 48.7 在 Xvfb 内搭配 Mesa 25.0.7 Lavapipe，使用框架默认配置运行 `bash scripts/wayland-mutter-smoke.sh` 时，键盘输入、退格、最大化、还原和关闭均通过。
加 `vulkan` 参数可用 Vulkan Tools 自带的 `vkcube` 独立复查 FIFO 和 Mailbox，无需构建 Plico。相同版本的 Mutter/Lavapipe 使用 Xvfb 和无头虚拟显示器均复现 FIFO 超时，Mailbox 均在时限内完成 120 次提交。
加 `presentation` 参数会在同一 Mutter 会话对比 `vkcube` 和 Plico。两种模式下 Plico 的小窗口均完成过缩放、重建和 120 帧连续反馈。强制 FIFO 的 Counter 复现过帧回调停滞，独立 `vkcube` 的 FIFO 也在 25 次缓冲区提交后超时。物理 GNOME 会话仍待验证。
同一 Xvfb 环境未公布 Linux DMA-BUF 协议。使用 Intel ARL Vulkan 驱动运行 `vkcube` 时，两种模式均在创建交换链时失败，硬件呈现需在提供该协议的会话另行验证。
用 `bash scripts/wayland-mutter-smoke.sh presentation-headless` 可在独立的 Mutter 无头会话验证硬件路径。它启动 120 Hz 虚拟显示器、记录 Wayland 协议，并对比 Plico 默认模式、强制 FIFO 和强制 Mailbox。本次用 Mutter 48.7、Mesa 25.0.7 和 Intel ARL，合成器提供 DMA-BUF 和显式同步。默认模式和强制 Mailbox 均通过缩放、表面重建和 120 次连续呈现反馈。强制 FIFO 通过缩放和重建，但连续呈现超时。独立 `vkcube` 的 FIFO 也超时，Mailbox 完成 120 次缓冲区提交。脚本会保留各模式的结果，任一模式失败时返回非零。
给 Weston 脚本加上 `ime` 参数可用 Weston 自带的虚拟键盘验证预编辑、分段样式、提交、退格、方向键移动光标和 Tab 切换焦点。分段样式通过 ImageMagick 校验实际像素。v1 支持删除与光标不相邻的 UTF‑8 范围，并在删除时调整选区两端。Plico 原生编辑器也支持在提交时直接设置选区。嵌入式 WebView 将分段转为 WebKit 下划线，用 `ime-web` 验证文字未变化时的错误标记。网页里的高亮背景和提交后的显式选区仍待补齐。
`bash scripts/wayland-suspend-smoke.sh` 验证挂起时停止动画呈现、显式更新和截图仍可用、恢复后继续绘制。
应用可用 `TreeView::inhibit_display_idle` 或 `TreeServiceApp::inhibit_display_idle` 让可见窗口请求防止屏幕因空闲变暗或关闭。Wayland 优先用合成器的 idle-inhibit 协议，缺少该协议时由桌面宿主调用 XDG Inhibit 门户。暂停播放、窗口挂起或表面释放时撤销请求，恢复后按应用状态重新请求。相同脚本检查协议对象的生命周期，`mise run test:linux`另在私有 D-Bus 上检查门户请求的关闭和取消。
`bash scripts/wayland-weston-smoke.sh idle` 在不提供 idle-inhibit 协议的 Weston 14 上运行原生窗口，并用私有 D-Bus 门户检查播放、暂停、隐藏期间释放和表面重建后重新申请。
`bash scripts/wayland-windows-smoke.sh` 与 `bash scripts/x11-windows-smoke.sh` 通过
Fakeland 和 Xvfb 执行同一套窗口、菜单、装饰切换和截图测试。Wayland 另检查启动和重开时激活令牌只发送一次。
托盘恢复等没有外部令牌的显示请求会向支持 xdg-activation 的合成器申请令牌，并携带目标应用标识。带有近期输入序列号的显示请求可替换尚未使用的后台令牌。收到的令牌等首个缓冲区提交后才使用，最终焦点由合成器决定。
`bash scripts/wayland-clipboard-smoke.sh` 验证两进程之间的文本、HTML、文件和自定义 MIME 传输及剪贴板所有权。
普通剪贴板支持旧应用使用的 Latin-1 文本格式。异步键盘粘贴在焦点离开原编辑器后失效，即使焦点随后返回。
剪贴板内容被替换时立即取消旧的读取，即使发送方还在等待或传输。普通剪贴板内容由席位持有，关闭复制来源窗口后，只要应用仍运行就可继续读取。
`bash scripts/wayland-accessibility-smoke.sh` 在独立总线上通过 AT-SPI 点击按钮，并验证窗口改名、表面重建和标题恢复时的无障碍窗口名称。
`bash scripts/wayland-orca-smoke.sh` 用 Orca 检查窗口标题和 Tab 导航时生成的按钮播报，关闭实际音频输出。
`bash scripts/wayland-pointer-smoke.sh` 验证指针限制、锁定、相对运动和释放。
`bash scripts/wayland-primary-smoke.sh` 验证选区中键粘贴与普通剪贴板隔离。
PRIMARY 选区变更或原编辑操作失效时，取消正在进行的中键粘贴并关闭传输管道。
中键粘贴和拖入文本与普通剪贴板共用 MIME 编码识别，支持 UTF-8 和旧应用提供的 Latin-1。
`bash scripts/wayland-touch-drag-smoke.sh` 在嵌套 KWin 中验证触屏跨进程拖放、触点序列号和多格式投递。
`bash scripts/wayland-drag-smoke.sh` 用两个独立进程验证拖放预览和多格式数据传输。
加参数 `move` 或 `reject-move` 可验证移动动作。只有目标接收完整数据并确认处理后，Plico 才向合成器确认成功，避免来源把被拒绝的移动当成完成。
新的拖入操作可以与上一笔放下后仍在读取的数据并存。每笔放下单独接收和确认。
合成器切换复制和移动动作时，即使指针静止也会更新当前目标。设备或窗口移除时，已经放下但尚未完成的操作会清除其接收预留，并且不会确认成功。
释放窗口表面会取消该窗口的拖放，并关闭正在读写或仍在等待生成数据的管道。延迟运行的数据提供器完成后，旧结果会被丢弃。协议测试同时覆盖拖入读取、拖出写入和延迟生成。
加参数 `sender` 或 `receiver` 可用 GTK 4 作为发送或接收端，在 `LC_ALL=C` 下验证中文传输。
`bash scripts/wayland-dolphin-smoke.sh` 从 Dolphin 拖入临时文件，验证中文、空格和井号的路径还原及复制语义。
`bash scripts/wayland-ime-smoke.sh` 在隔离的 KWin 和 Fcitx5 拼音环境验证预编辑、
候选窗截图、提交和 UTF-8 光标位置。数位笔的压力、倾角、旋转和侧键按协议帧合并。实体数位笔、触控板和各桌面的交互式授权仍需实机验证。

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
  使用标准背景效果协议时，宿主等合成器声明模糊能力再创建效果，并允许已打开的窗口随能力启停更新。Windows 11 22H2 及以上请求 DWM Desktop Acrylic，
  `Mica` 和 `MicaAlt` 分别选择主窗口和标签窗口材质。合成器及系统设置决定实际效果。
- macOS 使用同一个 `Blurred` 选项。AppKit 的 `NSVisualEffectView` 使用 `BehindWindow` 和
  `Sidebar` 材质，位于 Metal 画布和 WebView 下方，随窗口大小和激活状态变化。
  系统开启“降低透明度”时示例使用实色。macOS 目前仅做 Rust 交叉检查，尚未实机验收。
- `run_tree(view, options)` 自动接入系统时钟，非实色窗口保留清屏透明度。自行托管窗口时用
  `TreeSource::for_window(view, &options)`，自定义时钟时用
  `TreeSource::with_clock(view, clock).with_transparent_background()`。根容器使用透明或
  半透明背景；不透明的全窗填充会遮住系统材质。
- 面板使用 `.material(LiquidGlass::window())`。应用内的内容参与 WGSL 折射，
  透明区域保留系统背景，`frost` 和染色控制遮盖程度。桌面像素只由系统合成器处理。
  普通 `LiquidGlass::regular()` 保持原有的不透明面板输出。关闭透明效果时应同时给根容器绘制实色背景。

在 Wayland 桌面运行 `scripts/test-window-glass.sh`，用嵌套 KWin、独立的棋盘格窗口和 Spectacle
对比模糊开关前后的窗口像素。也可用 `bash scripts/test-window-glass.sh --fakeland`
在独立合成器中运行并直接截图，不依赖 Spectacle。每次测试使用新目录，缺失截图会失败。
脚本还依赖 qdbus6、ImageMagick 7、dbus-run-session，棋盘格由独立的 Python 3 进程用 PyGObject 和 GTK 4 的 Cairo 渲染器绘制。
KWin 6.3.6 下已验证带系统标题栏的窗口。透明度和应用内折射另有离屏像素测试。

原生调用位于 `plico-window-wayland` 和 `plico-shell::window_backdrop`，KDE 使用 `wayland-protocols-plasma`，macOS 使用 `objc2-app-kit`，Windows 使用 `windows-sys`。
绑定版本由 Cargo.lock 管理，Anvix 打包应用时无需额外生成绑定或复制系统动态库。

Windows 通过 MSVC 交叉编译。Windows 11 22H2 以上的交互式桌面可用下列命令检查
DWM 是否接受 Acrylic 及客户区扩展请求。开启系统透明效果，保持示例窗口在前台且无遮挡。
最后一个测试会在示例背后放置黑白条纹，检查粗略明暗对比仍在、细条纹对比衰减。
测试仅读取窗口上方一条带状区域内的采样点，不保存桌面截图。该检测尚未在 Windows 实机验证。

```sh
mise run test:rust -- -p plico-shell --no-default-features --lib -- native_acrylic_accepts --ignored --test-threads=1
cargo build --locked --profile ci --example window_glass
cargo test --locked --profile ci -p plico-shell --no-default-features --test window_glass -- --include-ignored --nocapture --test-threads=1
```

剪贴板在原有文本 effect 之外增加 `ClipboardReadContent` / `ClipboardWriteContent`：
读取时返回可用的文本、HTML、RGBA 图像与文件列表；写入按文件列表、图像、HTML（带纯文本
回退）、文本的顺序选择平台能承载的最丰富表示。

启用 `file-watch` 后，`FileWatcher` 封装 notify 的平台后端，在通知线程中入队并通过 `WakeCallback` 唤醒事件循环；
应用调用 `drain` 消费创建、修改、删除、重命名事件，不轮询文件系统。

`AppActivation` 从启动参数提取已声明的 URL scheme 与文件关联参数，
启用 `single-instance` 后，`SingleInstance::acquire` 使用按用户隔离的本地套接字：首个进程持有监听并在后台接收，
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
Gallery 的交互、GPU 像素测试和录制脚本由独立的 Rust 宿主执行 Tyle，复用
TreeTester 和虚拟时钟。用法见 [确定性应用测试](testing.md#tyle-component-tests)。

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

只读数值组件通过组合容器上的共享 `semantic_range` 写入名称和 `NumericRange`；`gauge` 与
`progress_bar` 因而向原生无障碍桥暴露 role、min/max/value，而视觉仍由普通 Rust children 组合。

原生输入的 find-navigation 模式把 Escape、Shift+Enter、Primary+G 与 F3 转成声明响应；
`find_bar` 复用它完成关闭和双向循环跳转，首次自动聚焦时全选旧查询，匹配计数使用 status 角色。

区间滑块保留共享轨道绘制，但结构上是命名 group 加 minimum/maximum 两个真实数值控件；
两个 thumb 分别参与 Tab、键盘和无障碍数值操作，轨道按最近距离选择并聚焦对应 thumb。

`plico-app-host` 通过 `TreeServiceApp` 和 `TreeServiceView` 把类型化宿主服务接到 Tree。
`plico-desktop` 仅在开启 `app-host` feature 时重新导出这些类型。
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
- [可选系统全局热键](global-hotkeys.md)由 plico-native 管理注册与状态，shell extension 负责唤醒和注销。已实测 X11 后台触发、冲突和释放，以及 KDE Wayland 的应用身份与快捷键分组。Windows 和 macOS 通过交叉编译。其他桌面环境的授权交互和 activation token 聚焦仍需分别验证。
- usage-rs CLI、plico fmt、应用目录选择与 dev/run 分离。
- plico icons add/check：应用拥有选择集合、生成 Rust、清单和许可证，核心仅内置四个控件图标。
- launcher、terminal、services-demo；编辑器和 WASM 入口保留。

- [历史 Skia / Vello 对照实验](skia.md)：仅保留已完成实验的测量与结论，不再对应可构建 package。

## 同步组件的 local state 与宿主任务

Tree 的 `Ui::local` 在声明时提供局部状态，随节点卸载而释放。
`Ui::persisted_state` 使用显式名称，跨卸载保留。宿主可导入或导出 MessagePack 检查点。
`plico_app_host::tasks::Task` 封装宿主 Future 的结果、唤醒、替换与取消；执行器及服务快照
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
cache recycling and a GPU-only window demo. It supports analytical shared paint and an optional `plico-desktop/wgpu` host path.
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
