# 默认桌面后端的平台依赖

默认桌面渲染器现为 wgpu，文字使用系统排版/光栅化接口。Linux 构建需要
Pango/Cairo、Fontconfig 的开发包，运行时也需要相应动态库。Ubuntu/Debian：

```sh
sudo apt-get install pkg-config libpango1.0-dev libfontconfig1-dev libwayland-dev libxkbcommon-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev libxinerama-dev
```

Windows 使用 DirectWrite，macOS 使用 CoreText/CoreGraphics。桌面窗口使用 wgpu
呈现，需要可用的 GPU 设备。开发时由 Plico CLI 监听源码，静态编译成功后重启应用。

以下原生功能正在使用，不能直接删掉而保持现有能力：

| 依赖 | 用途 |
|---|---|
| winit / wgpu | 窗口、输入与 GPU 呈现 |
| Taffy / Parley | 布局与文字排版 |
| usvg / image | SVG 图标与图像资源 |
| arboard | 系统剪贴板；终端也使用 |
| rfd | typed effects 的原生文件/消息对话框 |
| notify-rust | Linux 和 Windows 桌面通知 |
| objc2-user-notifications | macOS 系统通知、授权和点击回调 |
| open / url | 安全解析与打开外部链接 |
| notify | 开发模式下监听源码变化 |

下一轮值得考虑将对话框、桌面通知、外部链接等平台 capability 做成可选 feature，
保留默认功能并让不使用这些能力的应用退出相应依赖图。此次没有静默删除这些能力。
终端的 rio-vt / teletypewriter / rio-graphics 单独放在终端 crate，不进入普通 Plico/gallery。

重复检查：

```sh
cargo machete
cargo tree -p gallery --edges normal
cargo tree -p terminal --edges normal
```

扫描没有未解释的闲置直接依赖，不表示每个已使用依赖都无法进一步替换或 feature 化。
