# LVGL 最小后端实验

`crates/plico-lvgl` 是验证 API 可替换后端的小实验，不是完整 LVGL 产品后端。
`plico-tree` 的 owned builder 声明保留树，`TreeAdapter` 按 `NodeId` 更新 LVGL 原生对象。SDL Counter 和 ESP32-P4 固件使用这条路径，由 LVGL 负责布局、文字和绘制。

## 运行

使用 lightvgl-sys **9.5.5**（vendored LVGL 9.5.0，与 oxivgl 时代同版本）。绑定是
纯 bindgen 产物，无 heapless/nightly 依赖：`native` feature 直接在 stable 工具链上构建
和验证。oxivgl 安全封装层已移除，widget/样式/事件封装由本 crate 内部实现。
LVGL C 源码随该 crate 打包，不需要另行下载源码；首次构建仍需要获取 Cargo
依赖，以及系统的 C 编译器、libclang 和 SDL2 开发文件。

Debian/Ubuntu：

```sh
sudo apt-get install libclang-dev pkg-config libsdl2-dev
export DEP_LV_CONFIG_PATH="$PWD/crates/plico-lvgl/config"

# SDL2 窗口：鼠标点击，Tab 切换焦点，Enter 激活按钮
cargo run --locked -p plico-lvgl --features native --example counter

# 无窗口模式：执行断言并通过 LVGL 截图
cargo run --locked -p plico-lvgl --features native --example counter -- \
  --headless --out /tmp/plico-lvgl.png
```

这些命令在仓库根执行。lightvgl-sys 自带 LVGL 的 SDL 驱动源码，`native` 构建通过
pkg-config 链接系统 SDL2。窗口目前固定为 480×360；关闭事件先通知 Rust 主循环，
adapter 按子先父的顺序释放控件后程序退出，避免 LVGL 先删除 display 导致悬垂指针。
`--out` 也可用于交互模式，在关闭窗口时保存最后画面。
`config/lv_conf.h` 基于上游默认 host 配置，保留 MIT 许可和来源，
使用宿主 malloc 为离屏截图分配内存；它不是低内存的 MCU 配置。

## 验证内容

`TreeAdapter` 将容器、滚动区、文本、按钮、SVG 和输入框映射为原生对象。超出支持范围的控件会返回错误。
支持基本尺寸、百分比、间距、内边距、颜色、圆角、边框和禁用状态。使用原生 flex，排版细节不保证与 Taffy 相同。
适配器只从 Tree 控件投影 LVGL 能使用的样式属性。更新时比较解析后的本机属性，只写入实际变化的值。

- 普通 Rust 状态在按钮事件后改变，通过新的保留树重新声明。
- LVGL callback 只通过弱引用队列提交带世代的 NodeId，不捕获应用状态或借用声明上下文。
- 文本变化更新原生 label，未变化的节点复用 LVGL 对象；重复 sync 不写样式/文本。
- 树结构稳定时，验证遍历筛出需要更新的节点，第二遍只处理这些节点。原生编辑器和 SVG 资源仍会检查自身状态。可用 `visited_nodes` 和 `applied_nodes` 分别观察两遍的节点数。
- `TreeAdapter::sync` 同步更新几何。`sync_deferred` 仍提交原生属性，让 LVGL 在下一次刷新时统一布局，同一次刷新前可以合并多次更新。需要立即读取几何时使用 `sync`。
- if 控制原生对象挂载/卸载；带业务 key 的 for 列表重排保留对象身份并移动原生兄弟顺序。
- 卸载按子先父后的顺序释放对象和 callback 路由；迟到事件不会击中地址复用后的新节点。
- 在创建或修改原生对象前，适配器先检查不支持的控件和包含 NUL 的文本。

headless counter 会执行以上核心断言。程序注入的是 LVGL `CLICKED` 事件，实际经过
LVGL callback，再由适配器投递给保留树；这不是物理触摸或鼠标驱动的自动化测试。
交互模式的鼠标与键盘由 LVGL SDL 驱动处理。一个进程只能初始化一次 LVGL，所有调用都在同一线程。

Linux 上还可用独立的 Xvfb 显示验证真实 SDL 输入和关闭流程（先编译上述示例）：

```sh
sudo apt-get install xvfb xauth xdotool
xvfb-run -a python3 scripts/check-lvgl-sdl.py
```

该测试点击 Increment，再用 Enter 激活，发送窗口管理器关闭消息，断言计数为 2、
进程正常退出且生成 PNG；不会操作当前桌面的窗口。

## 未实现

字体只选内置 16/24 两档，不承诺富文本、字体 fallback、Grid、
虚拟列表、shader、motion、IME、无障碍或热重载。没有新增通用 Backend trait，
也不要求应用实现另一套 widget trait。Plico 仍持有自己的声明树，LVGL 持有原生对象树，
本实验尚未测量双份树的内存与更新成本。

ESP32-P4 采用 ESP-IDF + std 路线，入口与构建说明见
[`apps/lvgl-esp32p4`](../apps/lvgl-esp32p4/README.md)。它输出由 BSP 调用的 Rust
静态库，绑定复用 IDF 工程的真实 LVGL 配置，避免第二份 LVGL；显示、触摸、DMA、
tick 和事件循环由 BSP 管理。宿主跑通或交叉编译成功都不能当作 MCU 已运行的证明。

## SVG 与输入框

`plico_tree::widgets::svg`、`svg_source` 和按钮的 `.icon(&asset)` 使用 LVGL 原生图像。
SVG 使用固定像素尺寸，`currentColor` 从主题前景色解析，显式颜色保留。源文件、尺寸或解析后的颜色变化时重新栅格化，卸载时释放像素和缓存。
`Stats::svg_rasterizations` 统计当次更新的栅格化次数，`TreeAdapter::svg_cache_bytes()` 统计保留的像素缓冲区大小。

`plico_tree::widgets::text_input` 将原生编辑和提交事件交给保留树，在下次声明时更新调用方的字符串。
`plico_lvgl::text_field(&TextBuffer)` 直接使用应用持有的缓冲区，支持密码遮罩和显隐切换。
聚焦输入框会打开 LVGL 软键盘，提交、取消、失焦或卸载时关闭。

桌面配置启用 LVGL 的 SVG、矢量绘图、ThorVG 和截图功能。外部 ESP-IDF 工程需要
启用对应选项并配置绘制线程栈大小。桌面 build script 从 Cargo 解析的 lightvgl-sys 版本编译
ThorVG C++ 源码；使用自定义 LVGL 源码目录时可设置 `PLICO_LVGL_SOURCE`。
