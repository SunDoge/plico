# 默认桌面后端的平台依赖

默认桌面渲染器现为 wgpu，文字使用系统排版/光栅化接口。Linux 构建需要
Pango/Cairo、Fontconfig 的开发包，运行时也需要相应动态库。Ubuntu/Debian：

```sh
sudo apt-get install pkg-config libpango1.0-dev libfontconfig1-dev libwayland-dev libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev
```

Windows 使用 DirectWrite，macOS 使用 CoreText/CoreGraphics。桌面窗口使用 wgpu
呈现，需要可用的 GPU 设备。开发时由 Plico CLI 监听源码，静态编译成功后重启应用。

## 默认与可选能力

`plico-desktop` 默认启用 `wgpu`、`clipboard` 和 `open-url`。只需要声明和布局的代码
可直接依赖 `plico-tree`。下表按应用选择的能力列出主要依赖。

| 依赖 | 用途 |
|---|---|
| plico-window-wayland / plico-window-x11 | Linux 原生窗口和输入 |
| plico-window-win32 / plico-window-appkit | Windows 和 macOS 原生窗口和输入 |
| wgpu | GPU 呈现。Linux 默认的 `wgpu` 组合启用 Wayland、X11 和 `linux-dbus` |
| Taffy / plico-text | 保留树布局、系统段落与文字度量。可移植排版和部分编辑功能仍会用到 Parley |
| usvg / image | SVG 图标与图像资源 |
| arboard / clipboard-win / clipboard-rs | `clipboard` 按平台选择系统剪贴板实现 |
| open | `open-url` 通过系统打开外部链接 |
| rfd | `dialogs` 请求原生文件或消息对话框 |
| notify-rust / objc2-user-notifications | `notifications` 提供桌面通知。`desktop-integration` 同时启用通知和托盘 |
| notify | 应用用 `file-watch` 订阅文件变化。CLI 的源码监听独立于应用 |
| webkit2gtk / webview2-com / objc2-web-kit | 分别由 `linux-webview`、`windows-webview`、`macos-webview` 启用 |

桌面主线直接使用各平台的窗口驱动。其他目标的兼容实现和 Bevy 示例仍可能引入
Winit。终端的 rio-vt、teletypewriter 和 rio-graphics 由终端 crate 引入。

## 分开验证依赖图与实际链接

逐个选择消费方，避免工作区其他应用统一启用 feature。`cargo tree` 显示参与构建的包，
独立链接检查则验证未请求的功能有没有进入最终可执行文件。

```sh
python3 scripts/check-dependencies.py
python3 scripts/check-ui-dependencies.py
cargo tree --locked -p plico-desktop --edges normal,build
cargo tree --locked -p gallery --no-default-features --edges normal,build,dev
python3 scripts/check-widget-linkage.py
python3 scripts/check-desktop-services.py
```

第一条命令需要安装 `cargo-machete`。默认依赖预算和独立链接检查在 Linux 上运行。
