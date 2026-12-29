# Plico 运行时缓存审查

范围为工作区 `crates/*/src` 和 `apps/*/src` 中的运行时状态、派生资源和后端复用。检查了缓存、资源池、记忆化、只初始化一次的资源以及挂载、失效和回收路径。编译缓存、生成文件和驱动内部实现不在范围内。结果基于源码审查和 Linux 回归测试，未测量各平台整帧耗时或峰值常驻内存。

## 归属规则

1. 只供当前挂载节点使用的结果随节点保存。输入变化时更新，卸载时释放。子树变换尽量复用局部坐标中的内容。节点 ID 只表达挂载身份，同一节点可以显示新内容。
2. 多处同时使用、卸载后仍值得复用的派生资源，由对应字体上下文、树或设备持有。键应覆盖内容或版本，以及影响结果的尺寸、比例、字体、着色等参数。只在命中时仍能确认资源存活的场合使用地址作为索引。
3. 普通 CPU 派生资源按条目和字节共同限制时，使用 [ByteLru](../crates/plico-cache/src/lib.rs)。每类资源独立预算，统计的是已登记的负载字节。外部强引用、系统字体分配和 GPU 驻留量另计。
4. GPU 分配、在途资源和异步加载按各自生命周期回收。不同设备、窗口、用户目录之间不共享全局资源表。

参考 MyGO 492277acc 的 `ui/text.go` 中节点持有排版结果的做法，以及 `internal/gpu/replay.go` 对视口、图集和绘制参数的检查。Plico 的保留树、排版后端和 GPU 编码仍分别负责各自的有效性判断。

## 本轮改动与验证

| 路径 | 原先的工作 | 当前行为 |
|---|---|---|
| [TextWidget](../crates/plico-tree/src/widgets/text.rs) | 首次探测只留几何，正式布局再请求一次段落 | 节点最多持有一个段落。宽度匹配时直接把探测结果用于正式布局。试探尺寸不覆盖已落位结果，也不提前发布基线和选区 |
| 同一控件的 Parley 绘制 | 已有排版结果仍重新构造请求 | 纯文字、画刷相同且无链接时直接从已排版结果取字形场景。富文本、换色和透明度导致画刷变化时走完整路径。原生后端仍带测量结果绘制 |
| [表单、开关、复选框和按钮](../crates/plico-tree/src/widgets/control_label.rs) | 只留字符串，列宽测量、布局和绘制分别请求排版 | 持有一个最近的段落。比较文字、字体代次、字号、字重、颜色与换行方式。自然宽度只在普通 ASCII 单行按钮足够宽时替代省略布局。截断结果不会反向用于自然宽度 |
| [按钮](../crates/plico-tree/src/widgets/button.rs) 与 [SVG](../crates/plico-tree/src/widgets/svg.rs) | 每个按钮独立解析，纯换色时可能继续使用旧图 | 共享树内解析结果，节点保留当前颜色变体及解析失败。源换掉即清理，纯换色在绘制时生效 |
| [Linux 字形遮罩](../crates/plico-text/src/text/positioned/outline.rs)、三端原生段落与 wgpu CPU 光栅结果 | 重复字节记账，两套写入策略对满表替换和超预算行为不同 | 保留各自容量。统一先替换再按剩余预算淘汰，超大条目绕过存储，预算收缩仍执行。新旧权重相加前先腾出空间 |

[闭环测试](../crates/plico-tree/tests/closed_loop.rs) 使用文字后端请求计数。单个不换行标签从探测到落位由 2 次降至 1 次，画刷不变时绘制不再发起显式便携排版。一个字段加一个复选框原先在绘制阶段又请求 2 次，修复后为 0 次。最终用例增加一个宽按钮，三个控件绘制仍为 0 次，换色为 3 次，相同颜色再次重绘恢复为 0 次。[图标测试](../crates/plico-tree/tests/alignment.rs) 比较文档对象身份，验证同色共享、换色更新、切回原色复用。请求计数包含原本可能命中下层缓存的调用，不能换算成 FPS。

## 保留与后续检查

下表路径以各 crate 的 `src/` 为起点。

| 子系统 | 继续保留的内容与失效边界 |
|---|---|
| plico-tree 的 tree、ui、local_state | 节点的场景片段、memo 子树和局部状态随挂载存活。绘制失效向父级传播，位置变化可重用节点局部场景。弹窗、焦点、可见性、动画侧表承担行为语义，不能按内存压力淘汰 |
| shared_layout、layout_measurements、widgets/text | Taffy 记录不同布局输入与运行模式。自定义控件最多保留四组约束探测，文字另走 intrinsic 接口，分别保存最小、最大、有限宽度的几何。布局失效和字体代次变化清理对应结果，不能只记最后一个宽度 |
| widgets/scroll/fragments、virtual_list | 滚动容器的定位块与节点本地场景坐标不同。视口裁剪优先，布局或滚动重置定位块。虚拟列表保留行高与锚点以支持随机定位，离屏节点可卸载 |
| widgets/input、plico-editor、plico-markdown | 光标命中、IME、选区、可访问性需要已显示文字的几何。编辑器按文档修订、预编辑和可见行更新，Markdown 保留已解析段落。禁止把密码内容提升到公共资源表 |
| plico-renderer 的 text、svg/cache、corner_shape、paint | 跨节点的字体、换行、省略、字形场景及 SVG 解析仍可复用。树内 SVG 最多 256 个源，每源 8 个颜色变体。连续圆角路径有线程内 128 项上限。不可变路径的几何信息随路径对象释放 |
| plico-text、plico-sf-symbols | 原生字体、段落、字形和符号形状跨节点共享。符号形状、着色图和查找失败分开保存。字体注册与缓存清理分离，已持有的段落须继续有效 |
| plico-wgpu 的 scene/prepared_cache、image | 上次成功提交给准备阶段的场景图和延迟建立的子树索引支持重排复用，索引上限 128。纹理按源身份与帧引用保护，避免仍在使用的资源被同帧回收 |
| plico-wgpu 的 path、mask、svg、glyphs、portable_glyphs、web_text | 不同尺寸、像素相位、描边或字体产生不同光栅结果。保留 CPU 侧有界存储，图集驱逐后允许重新上传。相同 SVG 文档仍可能需要多种物理尺寸 |
| plico-wgpu 的 atlas、backdrop_pool、shader、window | 图集有分配位置和页面依赖，背景读取依赖下方内容，离屏池有提交与丢弃阶段，管线与窗口目标归设备持有。继续用专用回收和空闲裁剪 |
| plico-terminal 的 row_cache、graphics | 终端滚动时行号不能标识内容。保留当前与上一轮的不同内容行，字形按字体、缩放等条件更新。终端图形遵循协议删除事件 |
| plico-netimage、Gallery images、widgets/image | 网络层跨请求去重、条件验证和磁盘预算独立于 UI 挂载。图片控件持有当前解码结果，设备上传另算。Gallery 的加载器复用同一网络服务 |
| plico-desktop 的 capture、plico-shell、Android、Web、Bevy、LVGL | 录制只留最后一次可安全复用的读回，排除外部表面和非局部特效。宿主负责内存压力及设备生命周期。LVGL 原生图片描述符销毁前须通知后端 |
| plico-platform、plico-i18n、plico-render | 延迟传输按表示保存读取结果及错误，语言匹配限制前 256 组输入。编码器探测与 UI 生命周期无关 |

优先继续查三处。自动尺寸的 `icon().show(ui)` 声明时仍按源查宽高比，可在保持 Taffy 首次尺寸一致的前提下移到挂载和换源阶段。便携文字在换色后仍可能反复请求带色布局，需先验证能否安全分离字形与画刷。GStreamer 的 `output/gstreamer/encoders.rs` 在全局锁内按编码器与尺寸探测，表无显式上限且失败也被保存，应单独验证并发、失败重试和尺寸数量。以上未计入本轮收益。

## 复查命令

```sh
mise run test:rust -- -p plico-tree -p plico-renderer -p plico-cache -p plico-text --features plico-text/linux-text
mise run test:rust -- -p plico-wgpu --lib -- --include-ignored --test-threads=1
mise run test:gallery
```

第一条适用于 Linux。涉及系统字体、GPU 适配器和时间戳查询的测试要求相应设备能力。独立核对 macOS 和 Windows 的原生字体路径时应在目标系统运行。
