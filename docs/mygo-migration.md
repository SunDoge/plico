# MyGO 全功能迁移

本轮固定上游版本为 `2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc`。以该版本的源码、测试和平台行为为验收依据。旧批次保留自己的来源版本，升级上游时单独核对差异。

## 范围基线

在该版本的 Git 树中，排除 internal、示例、测试数据、基准、脚本、模板和网站后，有 55 个包含生产 Go 源文件的目录。下表也纳入 JS 包、CLI 模板和分发工具。包数只用于检查遗漏；一个包可能包含许多独立功能。上游 docs 下的 127 篇 Markdown 是另一份交叉检查索引。

| 上游范围 | 本地证据与待办 |
|---|---|
| 根包、native、netproxy | 涵盖窗口、WebView、菜单、系统服务、文档生命周期、自动更新、网络代理等。按上游 docs/windows、app、documents、updates 和 native 逐项核对各平台。已有窗口或相同名称的 API 不能直接证明行为覆盖。 |
| ui 及 chart、command、editor、golden、markdown/parser、mobile、netimage、richtext、shader、video | [已有组件和差异](mygo-ports.md)。逐族验证布局、输入、焦点、动效、渲染和无障碍；另外核对专项包与主包的集成。 |
| transfer | 数据模型已有实现和回归，见下节。系统剪贴板与原生拖放尚未全面接入。 |
| audio 及 aac、flac、mp3、mp4、vorbis | 待核对解码、流、音频输出及平台行为。 |
| i18n、locales/ja、locales/zh-Hans、locales/zh-Hant | plico-i18n 已随库提供英语、日语、简体及繁体中文的 Plico 控件消息和裁剪后的 ICU 数据。日历预览可切换四种语言，Bun 验证月份导航与星期名。MyGO 编辑器等专用词条、消息格式、地区规则与工具链仍需逐项核对。 |
| ffi、JS bridge/runtime、绑定生成 | 待核对动态库、类型生成、IPC、权限及生命周期。 |
| cmd/mygo、packages/cli、项目模板、打包与分发 | 待按产物和目标平台核对创建、开发、构建、签名、打包与发布。 |
| plugins | 按 automation（含 CLI）、background、biometrics、camera、fetch、game（含 gamepad）、glass、imagepicker、loading、location、maps、permissionflow、preferences、purchases、push、render、sensors、sfsymbols、sqlite、terminal、updater（含 native）、videoplayer、watch、websocket 分开验证。已有同类控件的插件仍需核对宿主、权限、事件与清理。 |

## transfer

- 已实现有序数据项、同一项的多种格式、按接收方顺序选择格式、按需生成、每个快照独立缓存成功和失败、按格式物化、跨数据项读取，以及 URL 和本地文件转换。[实现](../crates/plico-platform/src/transfer/mod.rs) · [并发和边界测试](../crates/plico-platform/src/transfer/tests.rs)
- 原生拖放的接收方可在悬停时选择格式，并将收到的系统数据转成独立的 transfer 数据。[拖放接入](../crates/plico/src/native_drag/transfer.rs)
- 拖出端通过 `UiContext::native_drag_transfer(&data, options)` 注册数据。越过拖动阈值后建立独立快照；桌面宿主按目的应用的请求读取 text/plain、text/html、image/png 或 text/uri-list。仅枚举或直接取消不会执行提供函数。重复读取共用结果，新的拖动重新取值。[运行时回归](../crates/plico-runtime/tests/native_drag.rs) · [宿主回归](../crates/plico-shell/src/app/native_drag/formats.rs)
- 桌面宿主支持单独枚举剪贴板格式，查询不读取数据。Linux X11 已用独立剪贴板验证；Windows 和 macOS 的格式别名已做单元测试，仍待实机验证。
- 待接入宿主级剪贴板所有权、保密标记、延迟读取、释放回调、失去所有权时的错误、Flush 及各平台的多项写入；拖放仍需接入自定义原生 MIME／UTI、各平台多数据项语义，并做跨应用实机验收。

## device.haptics

七种反馈已接入平台效果协议。Android 宿主调用系统触觉 API，桌面宿主按 MyGO 行为忽略该效果。运行时测试覆盖开关和滚轮的实际输入与去重。Android 已通过编译与协议测试，真机振感仍待验收，iOS 尚无对应宿主。

## ui/golden

Rust 端可用 `CapturedFrame::match_golden` 验证参考 PNG，Bun 的 GPU addon 暴露相同的比较。覆盖通道容差、超差像素占比、不同尺寸、半透明像素、显式更新和失败图。Gallery 的 Skeleton 有固定时钟、无文字的参考图。[用法与测试](testing.md)
