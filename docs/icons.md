# 应用按需生成 Lucide 图标

Plico 的核心只内置控件所需的图标。
应用通过 CLI 选择自己的图标，生成独立 Rust 常量；不再编译完整图标集合。
当前 Lucide 来源固定为提交 `02eb9161b57917ccaa262f1bf070507cddde3b08`，
目录中的 1,899 个 canonical 图标均可选择，品牌 logo 仍由应用自行维护。

## 使用

在应用目录执行（不要求当前目录是 Cargo workspace）：

```sh
plico icons add lucide:save lucide:search lucide:settings

# 主线 immediate 应用直接依赖 plico 时：
plico icons add lucide:save --rust-crate plico

# 同一个输出再次 add 会合并已有集合，重复添加不会改变输出。
plico icons add lucide:folder

# 离线验证，不访问网络、不调用 Cargo、不要求下载缓存。
plico icons check
```

默认生成并提交以下文件：

- `src/icons.rs`：每个图标一个 SvgAsset 常量。生成器用 `svg_asset! { lucide; ... }` 引用共享的 Lucide 外层标记，
  由 Rust 在编译时拼接，保留完整的上游 SVG 字节。
- `src/icons.rs.json`：来源版本、所选图标及内容哈希、Rust 文件哈希。
- `src/icons.rs.LICENSE`：上游完整许可证。

首次生成会下载所选图标和许可证；新增图标时保留已有常量，从生成结果复用已有 SVG。
普通 Cargo 构建只使用生成 Rust，不要求 CLI、Bun、网络或 SVG 文件。
SHA-256 校验会拒绝与固定来源不符的下载内容。生成器拒绝覆盖手写文件或被手改的输出，
且会在下载和写文件前验证全部输入名称。不要手改生成内容，应再次使用 add。
不同上游 pin 的集合不会被静默合并。

在 crate 根添加模块，然后正常使用：

```rust
mod icons;

// 组件内部：
icon(&icons::SEARCH).color(Color::Muted).show(ui);
button("Save").icon(&icons::SAVE).primary().show(ui);
```

`--output path/to/icons.rs` 可以生成多个独立模块；`--rust-crate NAME` 指定提供
SvgAsset 的 Rust 依赖名，默认 plico，支持依赖重命名。仅在生成核心内部模块时使用 crate。
输出名为 kebab-case 图标名的 SCREAMING_SNAKE_CASE；数字开头加 ICON_。
不提供全量 registry、名称运行时查找或预加载，也不通过扫描 Rust 推测使用集合。

工作区内的示例和测试从 `plico-example-icons` 共用重复的 Lucide 资产。应用的
`icons.rs` 保留原来的常量名，独有图标由 CLI 生成到 `icons_local.rs`，
例如 `cargo plico icons add lucide:bell --output apps/gallery/src/icons_local.rs`。
共享资产的清单和许可证随 `crates/plico-example-icons/src/lib.rs` 一起提交。

## 离线与维护

有本地下载缓存时可以直接生成，不需要网络：

```sh
plico icons add lucide:save --source /path/to/lucide
```

缓存根包含 `icons/save.svg` 和 `LICENSE`，字节必须匹配 CLI 内嵌的来源目录哈希。
框架的目录元数据位于 crates/plico/assets/lucide/SOURCE.json；原始 SVG 只作本地
缓存，不提交。应用生成的 Rust、选择清单和许可证才是构建输入。

框架维护者从仓库根目录执行以下任务。生成和校验直接使用 Rust CLI。
只有下载上游目录需要 Bun 和网络。更换上游 pin 需要显式迁移已有清单。

```sh
mise run icons:check
mise run icons:generate
mise run icons:fetch 02eb9161b57917ccaa262f1bf070507cddde3b08
```

`icons:fetch` 使用完整提交 SHA 下载目录、更新来源元数据和缓存，然后调用
`icons:generate`。旧 Python 入口将原有参数转发给相同的 mise 任务。

## 验证边界

CLI 测试覆盖离线生成、增量合并、无缓存校验、未知名称、路径输入、错误哈希、
手写输出保护和许可证/清单篡改。后端测试解析核心和测试用到的图标，普通测试不再遍历
上游全部图标。Gallery、Launcher、services demo、Terminal 和 Web UI
各自提交使用到的集合。按需链接仍受具体链接选项影响，不承诺所有配置的最终体积。

2026-10-23 验证：CLI、core、后端 lib/tests 共 277 项通过，workspace all-targets
编译与 CLI 严格 Clippy 通过；移走 SVG 缓存后，workspace 离线编译、维护脚本和全部
生成集合的离线校验仍通过。真实网络路径已验证单独下载 SAVE 并生成可校验的集合。

## 外观与生命周期

icon 返回 Svg builder，是 Context 首参函数；component 为它生成静态身份。图标按继承字号等比测量，可用 `.font_size(20)` 或 `.size(w, h)` 覆盖。所有形状按 SVG 的透明度绘制为文字前景色，`.color(...)` 可覆盖颜色。多色 logo 使用 `svg(cx, &asset)` 保留原有填充和描边。图标默认为装饰，`.aria_label("保存")` 可将它作为具名图片提供给辅助技术。

图标跨前景色共享同一份 SVG 和栅格缓存，`.rotate(degrees)` 以中心旋转，栅格缓存使用 1/16 度精度。彩色 SVG 按源文与解析颜色共享 Arc；固定色资源只按源文共享。卸载后，解析结果保留最多 30 次资源清理周期，供重新挂载时复用。诊断只显示当前挂载的无效资源。普通无变化帧继续复用场景。

全量可选资产与全量打包是两件事。按需链接已经有最小样本证据；热重载协议中重复 SVG XML 的传输去重仍未完成。

## Generated SVG markup

For runtime data graphics use `svg_source(cx, markup: String)` instead of an
embedded `SvgAsset`. It has the same size/color/motion builder and supports
`.width_percent(100.)`. Cache generated markup when data changes; source strings
are still owned by declarations, while the renderer retains unchanged SVGs.
This does not embed a WebView or require leaking strings as static assets.


## 应用中的彩色图标

backend-settings 和 gallery 的导航使用 Fluent System Icons 的 Color SVG，普通
操作按钮继续使用 Lucide。显式 fill/gradient 保持资源原色，currentColor 才使用主题色。
每个应用只包含实际用到的资源，位于 assets/fluent，附 MIT LICENSE 和来源 revision。
`python3 scripts/update-fluent-icons.py` 从固定 revision 更新选择集合；普通构建不联网，
不引入 NPM、字体图标或全量图标注册表。该脚本独立于 Lucide 的 plico icons 命令。
