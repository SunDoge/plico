# MyGO 组件移植覆盖

本文对照本机 MyGO `docs/ui` 的组件清单，记录 Plico 已移植的控件、已知的行为差异和
由既有子系统覆盖的项。完整对齐还需逐项验证键盘、辅助功能、过渡和平台呈现。
涉及 `UiContext` 和 `plico-runtime` 的段落记录早期移植行为，相关测试链接固定在移除旧运行时之前。
当前组件写法见[桌面控件](desktop-widgets.md)和[接口迁移表](backend-cleanup.md)。

全仓库范围与平台服务迁移见[全功能清单](mygo-migration.md)。

## Loading.dev 加载动画

`plico::widgets::loading` 按 MyGO `plugins/loading` 的 29 种指示器移植。用
`loading_indicator(kind, label).options(options).show(ui)` 创建有名称的未知进度控件。
`LoadingKind::ALL` 与上游顺序相同。`LoadingKind::paint` 可将动画居中绘制在自定义容器内。
默认高度为 20 个逻辑像素，颜色跟随主题前景。选项可指定周期、缓动、线帽和部分形状的方向。
暂停会保留当前姿势，系统请求减弱动态效果时会切换到各自的静止姿势。
指示器完全滚出裁剪区、被祖先隐藏或窗口不可见时停止请求动画帧，重新进入可见区后由宿主唤醒。

Gallery 的 `loading-indicators` 展示全部款式，可统一设为一秒周期并暂停。
Rust 确定性测试覆盖 29 项的周期、静止姿势、定时器与关键帧。Tyle 通过实际 GPU 像素
验证全部指示器随时间变化、两周期复现、暂停，以及 Comet／Orbit 渐变和部分静止图形。
来源为 MyGO `2b2ff53d`，原始 SVG、动画关键帧与时序来自 loading.dev。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [loading.dev 版权声明](../licenses/Loading-dev-MIT.md) · [GPU 回归](../apps/gallery-tyle-tests/gpu/loading.tyl)

## Retained 菜单与拆分按钮

`plico_tree::widgets::split_button(label, open).show(ui, items)` 将主操作和菜单箭头
放在同一个控件面内。下拉菜单以箭头为锚点，打开时不参与父布局。两个操作段共用一个
Tab 停靠点，方向键在两段之间移动，主操作获得焦点时可用 Alt+↓ 打开菜单。
绘制菜单支持 Unicode 前缀、连续按同一字母循环，以及输入中的空格与空闲时确认之间的区分。

行为参考 MyGO `e577a4d7` 的 `ui/splitbutton.go` 与 `ui/popovermenu.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [键盘与布局测试](../crates/plico-tree/tests/overlays.rs)

## Retained 多级菜单

`plico_tree::widgets::menu(label, open).show(ui, items)` 接收带稳定 ID 的菜单项，
支持普通命令、勾选、单选、分隔线、图标和嵌套子菜单。同级的勾选列和图标列独立对齐，
子菜单按自身内容决定留出哪些列。鼠标经过相邻行驶向子菜单时，框架沿用 MyGO 的
300 ms 判定窗口。方向键按阅读方向进出层级，Escape 关闭当前层，Tab 退出整组菜单。

行为参考 MyGO `e577a4d7` 的 `ui/menu.go` 和 `ui/popovermenu.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [键盘和指针测试](../crates/plico-tree/tests/menu.rs) · [Gallery 行布局测试](../apps/gallery-tyle-tests/tests/menu-driver.tyl)

## Retained 右键菜单

`context_menu(label).show(ui, target, items, children)` 使用与 `menu` 相同的
`MenuItem` 定义。鼠标右键以指针位置打开菜单，macOS 也支持 Control-click。
菜单键和 Shift+F10 从焦点所在的目标下方打开，关闭后恢复触发前的焦点。
菜单项的快捷键只在对应目标或其后代获得焦点时有效，禁用命令不会注册快捷键。

触发与定位参考 MyGO `e577a4d7` 的 `ui/popovermenu.go` 和 `ui/input.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [指针与焦点测试](../crates/plico-tree/tests/context_menu.rs) · [Gallery 卡片交互测试](../apps/gallery-tyle-tests/tests/menu-driver.tyl)

## Retained 工具栏

`plico_tree::widgets::toolbar().show(ui, |ui| …)` 根据控件的固有宽度保留能放下的
前缀，其余命令投影到工具栏末端的 More 菜单。操作仍交给原控件，缩放窗口时保留控件 ID
和绑定状态。普通操作、开关和分段选择可从 More 触发，隐藏的菜单按钮从 More 打开自己的菜单。
可以用 `.wrap(true)` 保留全部控件并换行。整个工具栏占一个 Tab 停靠点，方向键可以跨过
拆分按钮和控件组。

布局和键盘行为参考 MyGO `e577a4d7` 的 `ui/toolbar.go` 与 `ui/focusgroup.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [Gallery 交互测试](../apps/gallery-tyle-tests/tests/toolbar.tyl)

## Retained 折叠区与手风琴

`collapsible(label, open).show(ui, …)` 和 `accordion_item(label, open).show(ui, …)`
使用同一套 200 ms 展开动画。面板按完整内容测量，动画期间逐帧裁剪；反向切换继承当前高度，
减弱动态效果时直接落位。手风琴的方向键、Home 与 End 只在标题间移动，Tab 仍可进入已打开的面板。

参考 MyGO `e577a4d7` 的 `ui/collapsible.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [布局和焦点测试](../crates/plico-tree/tests/disclosure.rs)

## Retained 分栏与单选组

`split_pane(size).show(ui, first, second)` 在分隔线上方提供可拖动的手柄，
支持横向、纵向、RTL、固定尺寸、百分比和分别限制两栏。分隔线在两栏之间接收 Tab 焦点，
方向键和无障碍数值操作使用同一份实际容器尺寸。缩小窗口会限制显示尺寸，扩大后恢复应用原先请求的值。
旧版与新版共用尺寸计算。

`radio_group(value, labels)` 共用分段控件的键盘导航和禁用项处理，默认纵向。
独立的 `choice(label, value, option)` 则公开按钮的选中状态。

分栏和单选行为参考 MyGO `e577a4d7` 的 `ui/split.go`、`ui/toggle.go` 和 `ui/widgets.go`。
[MyGO 许可证](../licenses/MyGo-MIT.txt) · [分栏测试](../crates/plico-tree/tests/split_pane.rs) · [Gallery 交互测试](../apps/gallery-tyle-tests/tests/desktop.tyl)

## 已有实现

[反馈与数值控件规格](mygo-indicators.md)记录六个控件的 MyGO 源码契约和整批验收项。

| MyGO | Plico | 说明 |
|---|---|---|
| Gallery / Built on bases | Tabs → Period、Switch → Starred、Select → Checkmarks | 对照 MyGO Gallery 的三个自定义外观。水果选择器中，勾号跟随已提交值，高亮跟随当前选项；Escape 取消，Enter 或空格提交。Plico 的选择器还可按连续输入的前缀定位。 |
| Tabs | `tabs` / `tabs_base` / `liquid::tabs` | 共用选中、单一 Tab 焦点和 Tab/TabList 语义。默认版按 MyGO 的尺寸在底边画选中线，保留 Plico 的淡入淡出，切换字重时标签宽度稳定。玻璃版按松手坐标选中并聚焦目标，支持 RTL 和取消。四个方向键、Home、End 跳过禁用项。 |
| Toast | `ToastHost` / `toast_viewport` | 默认与 `toast_viewport_base` 共用出入场、计时与关闭回调。最近三条可见，隐藏条目继续计时；前台窗口内悬停或焦点暂停，焦点内 Escape 关闭当前条目。 |
| A list that moves | `UiContext::animated_list` | 按业务 ID 插入、删除、排序和打乱，可提供不等的行高。退出期间保留行的呈现，重新插入同一 ID 会从当前帧接续，减弱动态效果时直接就位。Gallery 的 Animated list 对照 MyGO 同名示例。 |
| Draggable | `DragMotion` / `nearest_snap` | 普通布局可复用移动控件的速度采样、弹性边界、释放吸附与取消归位。Gallery 的 Draggable 对应 MyGO 的 Flings that land，提供 Smooth、Snappy、Bouncy 三种落点动画。Free 变体支持双轴拖动，可保持释放位置，也可用 `nearest_snap_point` 按投影落点到候选点的欧氏距离吸附。 |
| InView / InViewMargin / InViewAmount | `UiContext::in_view` | 按变换后的面积观察可见比例，四边可独立扩大或缩小窗口和滚动区，普通裁剪保持原位。Scroll 的 Visibility thresholds 变体可同时观察预加载、露出、半可见和全可见四个阈值。 |
| Path.Trim / Counters, check marks and lifts | `drawing::trim_path` / `Drawing::stroke_trimmed` | 按总弧长截取多子路径，保留贝塞尔曲线；短于线宽时圆端按长度淡入。Numeric text 展示可逆勾选描边与四个悬停抬升色块。 |
| Icon / Image content transitions | `.content_transition()` | 同一节点更换图标时，新旧图标以中心为轴缩放并交叉淡化；照片只交叉淡化。减弱动态效果保留透明度过渡。运行时只更新该图片的绘制，不重建视图或布局。Gallery 提供 Icons → Replacement 和 Image → Crossfade。 |
| Numeric content transition | `numeric_text` / `numeric_text_with` | 单行格式化数字共用首尾字符，变化部分按增减方向滚动。可自定义缓动，减弱动态效果时只淡入淡出，辅助技术始终读取当前值。Gallery 提供计数器与带单位数值。 |
| Keyframe sequences | `UiContext::keyframes` | 支持逐段缓动、延迟、循环、往返、减弱动态效果与中断后连续重播。Gallery 展示四个关键帧的平移和缩放；MyGO 示例中的卡片旋转尚未对齐。 |
| Timeline | `UiContext::timeline` | Gallery 的 Timeline 和 Motion 页共用 MyGO 的 870 ms 入场示例。卡片滑入、缩放、标题淡入、三行错峰与往返缓动共用播放头，可暂停、恢复、反向、重播或拖动进度条。[交互测试](../apps/gallery-tyle-tests/tests/timeline.tyl) |
| CubicBezier | `Easing::cubic_bezier` | Rust 动效和脚本标量动画共用 CSS 三次贝塞尔求解器。Keyframes 的 Cubic Bézier 变体可切换运动方向，对比匀速与 MyGO Wind 的淡入缓动。 |
| Mobile PageView / PageDots | `page_view`, `page_dots` | 页宽变化保留选择，每次滑动最多跨一页，只构建可见页及相邻页。分页、滚轮、滑动行、抽屉和底部面板共享运行时拖动采样：位移按父布局坐标计算，抬起时的速度按输入事件记录。两帧之间完成的滑动和缩放容器中的翻页均有回归覆盖。 |
| Mobile SwipeRow | `swipe_row` | 双向操作、投影吸附、触摸取消。固定版本的实现通过点击操作按钮触发回调。 |
| Mobile Look | `mobile::with_look` / `mobile::current` | 对照 MyGO `ui/mobile/mobile.go`。在根视图设置可覆盖整页，也可局部切换；覆盖传入弹层。同进程两个窗口可选择不同外观。[Tyle 用例](../apps/gallery-tyle-tests/tests/mobile-controls.tyl) |
| Mobile Sheet / ActionSheet | `sheet`, `action_sheet` | 多段停靠、禁止关闭、旋转、Cupertino / Material 操作与取消。Tyle 触摸回归覆盖从子按钮起拖、横向滑块与面板分轴、纵向列表滚到边界及取消复位。移动真机上的嵌套滚动仍待验收。 |
| Mobile Wheel / TimePicker / DatePicker | `wheel`, `wheel_time_picker`, `wheel_date_picker` | 共享单轴拖动、局部行构建、停稳提交、地区小时制、独立月份名与日期边界。Android 上跨越选项时触发刻度反馈。 |
| Mobile Zoomable | `widgets::mobile::zoomable` | 支持以触点为中心的捏合缩放、放大后的平移、双击放大与复位。Tyle 覆盖双指输入，GPU 回归验证照片的过渡帧。任意内容旋转仍待渲染器支持。 |
| Mobile Switch | `widgets::mobile::mobile_switch` | 对照 MyGO `2b2ff53d` 的 `ui/mobile/controls.go`。复用 SwitchBase；180 ms 切换动画由虚拟时钟驱动。两种外观的滑块尺寸、位移与中间帧通过离屏 GPU 像素测试；Android 上手动切换时触发轻反馈。[像素回归](../apps/gallery-tyle-tests/gpu/mobile-switch.tyl) |
| Mobile ListRow / Section | `widgets::mobile::{list_row, section}` | 对照 MyGO `2b2ff53d` 的 `ui/mobile/list.go`。支持行首尾插槽、副标题、Cupertino 分组内边距与披露箭头、Material 按压水波。两种外观各用 320 和 480 DIP 视口验证布局与激活。[Tyle 用例](../apps/gallery-tyle-tests/tests/mobile-controls.tyl) |
| Mobile Drawer | `widgets::mobile::drawer` | 对照 MyGO `2b2ff53d` 的左右侧栏、默认宽度、遮罩与吸附。Gallery 的 Tyle 用例覆盖短甩关闭、同距离慢放回弹、取消后复位、打断打开动画、Escape、点遮罩和面板内关闭后重开。 |
| Mobile FloatingButton / Ink | `widgets::mobile::{floating_button, ink}` | 对照 MyGO `2b2ff53d` 的 `ui/mobile/{bars,ink}.go`。56 DIP 点击区域，24 DIP 图标；Material 水波从触点扩展 225 ms，释放后淡出 150 ms。Gallery 的 Mobile floating button 可切换两种外观，Mobile ink 可查看自定义表面的触点扩散和释放淡出。 |
| Mobile TopBar / BottomBar | `widgets::mobile::{top_bar, bottom_bar}` | 对照 MyGO `74c3f26d` 的 `ui/mobile/bars.go`。顶部操作栏在 Cupertino 为 44 DIP、Material 为 56 DIP，支持大标题。底部目的地等宽，复用 Tabs 的选择、焦点和键盘逻辑，支持角标。宿主传入底部安全区，超过 120 DIP 时收起。两个 Gallery 预览均可切换外观。[Tyle 回归](../apps/gallery-tyle-tests/tests/mobile-navigation.tyl) |
| Gallery / Card actions | `submenu` / `menu_panel_style` | 卡片右键、Shift+F10 和 More 按钮共享置顶、缩放子菜单和删除条件；缩放支持指针悬停与方向键展开。同级命令自动对齐勾选列和图标列，子菜单单独计算。Menu → Command icons 展示四种组合。图标可单独指定颜色，高亮和禁用时跟随行文字；危险操作按主题对比度决定高亮文字颜色。Tyle 右键操作按运行时的次键命中规则定位容器。 |
| 菜单键入定位 | 普通菜单、拆分按钮、上下文菜单和子菜单 | 依据命令的辅助名称累积前缀，支持 Shift 大写、重复首字母循环和词间空格。停顿一秒后，空格恢复为执行当前命令。 |
| Toolbar | `toolbar` / `toolbar_spacer` | 左右键导航、空间不足时收起到 More 菜单，可选多行布局。Gallery 的 Document 变体复现 MyGO 的新建菜单、样式、视图和检查器；收窄后可在 More 中切换原控件，放宽后保留选择。 |
| Drag and drop | `UiContext::drag` / `drop_target` / `drag_area` | 同窗支持类型化拖放、目标悬停、取消及未命中坐标。触屏可长按 500 ms 后拖动元素或一组已选表格行。原生数据源也可通过长按和移动请求系统拖放，默认预览热点取首次按下位置。应用也可提供自定义预览图和图内热点，宿主按窗口 DPI 缩放两者。原生 Wayland 后端保留主触点按下时的序列号，用于触屏启动系统拖放。轻点保留子按钮行为，提前滑动交给滚动容器。`drag_area` 提供按下期间的位移回调。 |
| BackButton / ForwardButton | `back_button` / `forward_button` | 在历史两端禁用对应按钮。主点击移动一项，右键按距离列出最多 15 个历史页面。菜单使用稳定的历史项 ID，每次访问可用 `Router::set_title` 命名；标题随历史保存和恢复，供页面无障碍名称、导航播报和前进后退菜单共用。箭头按阅读方向镜像。 |
| Breadcrumbs | `breadcrumbs`、`breadcrumbs_named` | 可命名的导航区域、当前页面语义、RTL 分隔符、窄幅省略。仅激活上级链接时写入索引并报告变化。路径缩短或清空时保留上次选择，空路径保留导航区域 |
| Meter | `gauge` / `.levels(...)` | 逻辑方向、阈值着色、自定义配色与原生数值语义 |
| Spinner | `spinner` / `.label(...).color(...)` | 可命名的 12 辐条指示器，只有可见时按 75 ms 绘制期限唤醒 |
| Rating | `rating` / `rating_labeled` | MyGO 矢量星形、逐星悬停预览、再次点击清除。RTL 镜像排列和横向按键，整组对外是一个整数滑块。 |
| Stepper | `stepper` | 吸附、夹取、按住 400 ms 后每 80 ms 重复 |
| Split | `split` / `split_vertical` / `split_percent` / `split_vertical_percent` | divider 拖动，像素或百分比 |
| Sidebar | `sidebar` / `sidebar_section` / `sidebar_item` | 单个 Tab 停靠点、分组折叠、方向键和前缀搜索。`sidebar_choice` 按业务 ID 绑定选择，`sidebar_choice_with` 可在标签后追加徽章。 |
| Search field | `search_field` | 放大镜、清空、Enter 提交 |
| Tree / TreeBase | `tree` / `tree_item`、`tree_base` / `tree_item_base` | 自定义行和分组，业务 key 稳定焦点，键盘和无障碍展开。 |
| Color picker | `color_picker` | 饱和度／亮度二维方块支持指针与方向键，色相、透明度、RGBA 十六进制编辑与色板 |
| Color well | `color_well` | 锚定浮层、Escape／外部点击关闭、归还焦点、十六进制语义值 |
| Form / Field / Fieldset | `form` / `field` / `fieldset` | 标签列跟随继承的布局方向。点击标题可聚焦自定义文本编辑器、切换开关或按压式按钮。集合标题优先聚焦已勾选的子控件。输入控件的校验错误由最近的 Field 显示，并关联到对应的编辑器。DecimalInput 的校验文案支持本地化、单复数和精确的十进制边界。 |
| Radio | `radio` / `radio_base` / `radio_group_layout` | 自定义 radio、分组命名与方向键选中 |
| Link | `link`、`link_url`、`route_link`、`link_base` | 悬停连续下划线、Enter 激活、空格滚动、宿主打开 URL、类型化路由跳转 |
| Navigation | `Router::view().show()` | 支持历史页焦点恢复、新页分组焦点、双向 Tab 和标题播报。按历史距离保留最多十个已构建的隐藏页面及其输入与滚动状态，跳过未显示过的记录。滑动沿阅读方向分层移动，使用最近祖先的背景；淡入只绘制新页。可通过 `Router::animation` 配置曲线或弹簧。 |
| Date input | `date_input(label, &mut date)` | 默认使用地区的数字日期格式和周首，可用 `.week_start(…)` 覆盖。确认或取消后归还焦点。 |
| Number input | `number_input` | 有界数字框、按钮与 Up/Down 步进、失焦格式化、边界禁用。数值框、小数框、滑块和分隔条将单次增减的步长传给桌面无障碍桥接层 |
| Range slider | `range_slider` | 双 thumb 单轨道；独立 Tab、命名、数值语义与操作 |
| Sticky | `Layout::sticky` / `sticky_bottom` / `sticky_inline_start` / `sticky_inline_end` | 四条边均支持按逻辑像素或百分比吸附，横向随阅读方向镜像。两侧约束无法同时满足时，纵向优先顶部，横向优先逻辑起始边。对应的 `_percent` 方法以该轴最近滚动容器边框内的尺寸为基准，容器尺寸变化时重新计算。吸附按布局后的外边距定位，并以父容器内容区限制移动距离。 |
| Time input | `time_input` / `TimeOfDay` | 小时、分钟和可选的上下午分段；方向键、数字连输、区域时制和 spinbutton 语义 |
| Find bar | `find_bar` | 匹配状态使用本地化的序号和总数。打开时从侧栏或文档移入焦点并全选旧查询；前后按钮和快捷键循环跳转，Escape 或完成按钮关闭。 |
| Alert dialog | `alert_dialog` | 末项默认聚焦，Enter 确认，Escape 单独报告关闭，焦点返回触发按钮。正文作为无障碍描述；面板按操作按钮定宽，窄窗口自动换行。 |
| Accordion / AccordionBase | `accordion` / `accordion_base` | 默认边框和无样式容器共用标题导航。上下、Home、End 跳过禁用标题及面板内容，Tab 可进入面板。 |
| AccordionItem / Collapsible / CollapsibleBase | `accordion_item` / `collapsible` / `collapsible_base` | 独立开合，Enter 和空格激活。主题版可通过 `accordion_item_with_response` 和 `collapsible_with_response` 读取本次标题激活及面板返回值，标题展开语义与输入同帧更新。自定义标题获得同一份 200 ms 开合进度。默认箭头按进度旋转并镜像 RTL，面板过渡时裁剪，退出时停止交互，减少动态效果时立即切换。 |
| Segmented | `segmented` / `segmented_control` / `segmented_base` | 单一 Tab 停靠点、方向键选择、等宽与省略、自定义分段 |
| Progress | `progress_bar` / `.heading(true)` | 确定进度带百分比和无障碍数值。未知进度使用 1.4 秒循环，在可见时驱动绘制。两种状态均支持 RTL、反向和自定义颜色。 |
| Badge / Avatar / Ruby text | `badge` / `badge_colored` / `avatar` / `ruby_text` | 徽章支持显式底色和字色。具名头像以全名作为图片的无障碍名称，按全名生成稳定底色，以首末词的首字符作为默认缩写；照片居中裁切。 |
| Calendar | `calendar(&mut state)` | 单一 Tab 停靠点、方向键和翻月、范围选择、当前日期语义。`.browse(true)` 在确认后才改变选择。自绘日期单元格可复用 `CalendarDate::month_grid`。 |
| Tooltip / Popover | `tooltip` / `popover` | 锚定面板按窗口余量限制尺寸，内层滚动可用。`tooltip_base` 按需构建自定义提示，与普通提示及行内链接共用悬停延迟、暖启动、键盘焦点和避让窗口边缘的定位。禁用控件也可解释原因，点击不可用的菜单项时保留提示。 |
| Overlay focus | `modal` / `popover` | 空弹层隔离背景输入，关闭时先归还焦点，再完成退出动画 |
| Select / Combobox / Autocomplete | `select` / `combobox` / `combobox_base` / `autocomplete` | 自定义组合框可绑定查询与展开状态，配置面板、输入框与选项外观，单独接收选择值。空结果可显示文字并在出现时播报一次。组合框、自动补全和绑定候选的标签输入共用方向键导航。没有匹配项时，第一次 Escape 结束候选交互，第二次可关闭父对话框。候选列表缩短时，高亮保留在有效范围内。主题组合框和自动补全可配置宽度、占位文字、首次聚焦和主动聚焦。 |
| Token field | `token_field` | 手输、粘贴和应用写入的绑定草稿共用逗号分词，保留末段继续编辑。输入法提交后才生成标签。可直接设置字段宽度，标签换行与建议浮层共用字段宽度。删除按钮的无障碍名称随语言切换 |
| Decimal input | `decimal_input` | 十进制文本编辑与提交格式化 |
| Outline | `outline(...).show` / `.show_cells` | 层级虚拟化、展开、列布局和行多选。Outline、OutlineTable 和 DataTable 支持组合键点击、范围伸缩及独立移动键盘焦点。翻页按实际视口与行高定位并跳过分组标题。Linux X11 已验证 Ctrl/Shift 点击后的 AT-SPI 选中集合。[跨控件回归](../apps/gallery-tyle-tests/tests/collections.tyl) |
| Command Palette | `command_palette` | 支持按标题和关键词多词模糊匹配，方向键和翻页键跳过禁用项。列表按视口构建。字号变化时选中行移到视口顶部，到达列表末尾时保持底部对齐。关闭后恢复触发控件焦点。[交互回归](../apps/gallery-tyle-tests/tests/command-palette.tyl) |
| Chart | `plico::chart` / `plot` | 标度、坐标轴、绘制命令、指针与键盘选择。`Time::nice` 按日历边界向外取整，支持倒序和本地时区。组件浏览器提供月销售柱图、实时曲线、堆叠面积、散点、圆环、延迟和对称对数七个独立入口，与 Gallery 图表页共用实现。[图表交互回归](../apps/gallery-tyle-tests/tests/charts.tyl)。Gallery 的三路实时波形按物理像素列保留极值，在缩放或跨屏时使用宿主的实际比例。[时间轴回归](../apps/gallery-tyle-tests/tests/charts.tyl) |
| Diff viewer | `plico_editor::retained_diff::diff_view` | 并排与统一视图、行内差异、批注、变更块审阅 |
| Menu / Context menu / Menu button | `menu`、`menu_base`、`submenu_base`、`context_menu_base`、`menu_button` | 自绘和平台菜单。自绘基础控件支持自定义内容、侧向子菜单、组合导航与命令语义。两种呈现都可用同一套 Tyle 测试选择、取消或检查菜单。Linux 独立菜单窗口已验证嵌套选择和 Escape 逐层关闭。[宿主回归](../apps/gallery-tyle-tests/tests/menu-driver.tyl) |
| Button / Toggle / Split button | `button` / `button_base`、`toggle_button` / `toggle_base` / `toggle_group`、`split_button` / `native_split_button` | 自定义按钮面可附原生菜单。拆分按钮共用单一 Tab 停靠点、RTL 定位和溢出命令。 |
| Dialog | `modal` | 模态、嵌套、Escape/backdrop 可配置 |
| Slider / StepSlider / SliderBase | `slider` / `step_slider` / `slider_base` | 单滑块与双滑块共用小数步进和可达端点规则。步进滑块最多显示 61 个刻度。共用数值绑定与输入派发。Base 用带 padding 的完整内容区映射指针，支持自定义内容和无障碍方向与范围。 |
| Switch / Checkbox / 三态 Checkbox | `switch` / `checkbox` / `checkbox_state`，以及各自的 `_base` | Base 只声明交互与语义，自定义内容读取同一帧处理完输入后的状态。 |
| Moving text | `translate(x, y)` | 相对布局位置做渲染位移，保留文字的栅格相位。手动采样和框架转场使用同一接口。静止位置由布局声明。 |
| Moving boxes | 布局像素对齐 / 渲染位移 | 参考 MyGO `74c3f26d` 的 `ui/paint.go`，盒子、边框和阴影在布局坐标中对齐，再应用小数位移。 |
| Text input / Text area | `text_input`、`text_area` | 原生编辑、IME、选择。文本区支持多行编辑和内部滚动。 |
| Hosted text input | `hosted` / `plico_renderer::Widget` | 编辑器持有文档、选区和绘制，Tree 通过宿主控件桥接文本提交、预编辑和范围查询。 |
| Table / Grid view / List | `table_header` / `table_row` / `each` | 固定表头；固定/可变行、稀疏测量、业务锚点、FollowEnd 和可打断的行位移动画 |
| Image / Icon / SVG | `image` / `svg` / `icon` | 位图与 SVG 共用五种适配模式、对象位置和圆角裁切。未指定尺寸时按图片固有尺寸参与布局，换图后重新测量；图标按继承字号等比测量，以文字前景色绘制 SVG 透明度蒙版。可命名或作为装饰，可绕中心旋转，旋转不改变布局。位图可显示 GIF 首帧和 BMP。三者均支持逐实例切换灰度，保留透明度并复用原纹理。 |
| Shader | `shader` | WGSL surface |
| Inspector | `widgets::inspector` | 可选的右侧元素树，支持展开、选择、检查文本、标签和阅读方向。展开的分支显示可点击的闭合标签，折叠时显示省略号；行内预览截断长属性和多行文本。元素树采用 20 逻辑像素行高、每级 14 像素缩进及明暗两套语法配色，等宽字号取 12（MyGO 为 11.5）。选中元素的路径横向滚动，可点击同名的任一祖先，树会展开并定位到对应节点。在面板内按 Ctrl+F（macOS 为 Cmd+F）或点 Find elements，按标签、文本、名称和键搜索折叠节点。Enter 与 Shift+Enter 循环选择并展开结果。在树内按 Ctrl+C（macOS 为 Cmd+C）或右键选择 Copy element，可复制包含折叠后代和完整文本的子树。Computed 页用实际排版结果展示盒模型、尺寸和计算值，右键 Copy computed 可导出 CSS。属性面板按 Element、State、Accessibility 分组显示声明和交互状态，右键 Copy properties 可复制这些行。内容变更时树同步更新。Gallery 以 `cargo run -p gallery --bin gallery --features inspector` 启动后按 F12 开关。有至少两个可见常规流子项的 flex 容器带有可切换的 flex 标记，点击后在页面上以斜线标出空隙，虚线标出内容边界。grid 标记按实际排版结果叠加行列边界、编号和间隙，空轨道和跨列内容同样可检查。指向元素树行或面包屑时，内容区以四色区分外边距、边框、内边距和内容，并显示元素信息；树持有焦点时会回到选中项。在任一标签页点击工具栏的 Pick element 可切回 Elements 并启动拾取。点击该按钮或按 Ctrl+Shift+C（macOS 为 Cmd+Shift+C）可在页面上预览并选中指针下最深的元素，元素树自动展开；拾取点击不会激活业务控件，Escape 取消拾取。默认打开 Styles 页，可查看和复制当前元素的尺寸、间距、边框、底色和溢出等规则，保留百分比和 auto 单位。Styles 和 Copy styles 按最近的声明来源列出字体族、字号、字重和前景色；子元素显式设置相同值也会遮蔽祖先规则。旧快照缺少声明来源时按父子值差异推断。Performance 页按最近 120 个宿主帧显示 CPU 构建、布局与绘制耗时，柱图从左到右排列。桌面宿主提供显示器刷新率时标出每帧预算。Issues 页保留最近 50 个不同的声明错误，按最新顺序显示，重新打开面板仍可查看。重复键错误仍会拒绝当前帧。工具栏的 RTL 按钮可翻转被检查内容的阅读方向，桌面检查器保持靠右。可拖动分隔线调整宽度，面板至少保留 260 像素，内容区至少保留 160 像素。窗口窄于 520 像素时桌面两栏等宽，iOS 和 Android 则将面板停靠在底部，占高度的 55%。交互式样式编辑仍待对齐。 |
| Spacer / Divider | `spacer` / `divider` | 弹性空白平分主轴余量。分隔线沿交叉轴拉伸，主轴占 1 DIP，支持反向排列。 |
| Layout / Grid / Scroll | `row` / `column` / `grid` / `scroll` | 用 `axis` 或 `both_axes` 选择滚动轴。通过 `scroll().scroll_to(offset)` 请求偏移，或用 `reveal_item`、`reveal_range` 显示内容。通过 `show_with_viewport(ui, \|ui, port\| ...)` 读取 `port.offset`、`port.max` 和 `port.moved_back`。 |

Split、SplitButton、GridView、Table、Outline 和 OutlineTable 默认继承父容器的阅读方向。切换父容器方向后，分隔条移动、网格选项位置和树节点展开按键随之更新。各控件仍可用 `.direction(...)` 覆盖父容器设置。

## 可自定义外观的选择控件

对照 MyGO `ui/base.go`、`ui/value_input.go`，revision
`74c3f26d8725e839a611e7ce0ef38388a906db20`。Base 的绘制顺序由应用声明的 children
决定。控件本身提供指针输入、键盘焦点环和语义，应用在 children 中绘制各数值或选中状态的外观。

| 入口 | 布局与交互 | 语义 |
|---|---|---|
| `switch_base` | 非收缩行，单击或 Space 切换，禁用时跳过输入 | Switch，Off 或 On |
| `checkbox_base` | 与 switch 共用切换与状态绑定 | CheckBox，Off 或 On |
| `checkbox_state_base` | Mixed 或 Off 激活后为 On，On 激活后为 Off | CheckBox，Off、On 或 Mixed |
| `slider_base` | 指针位置相对带 padding 的内容区，默认连续。方向键默认移动范围的 1%，Page 键移动 10% 或一个步长中的较大者，Home/End 到端点。横向 RTL 较大值在左侧，纵向较大值在上方。 | Slider，名称、当前值、上下界、方向 |

```rust
checkbox_state_base(cx, "Select all", &mut state)
    .padding(8.)
    .children(|cx, response| {
        text(cx, match response.check_state() {
            CheckState::Off => "Select all",
            CheckState::On => "Clear selection",
            CheckState::Mixed => "Some selected",
        });
    });
```

对照测试位于 `plico-runtime/tests/selection_bases.rs`，另有主题滑块、Toggle
与桌面 AccessKit 桥接的回归测试。默认主题控件继续使用各自的绘制和轨道尺寸。

## 可自定义外观的浮层控件

对照 MyGO `ui/base.go` 的 PopoverBase、DialogBase 和 SelectBase，
revision `74c3f26d8725e839a611e7ce0ef38388a906db20`。

| 入口 | 焦点和关闭 | 布局与语义 |
|---|---|---|
| `popover_base` | 保留当前焦点。Escape 关闭，外部按下关闭并继续派给下方控件。锚点和面板内部的按下保留浮层。 | 独立锚点，按逻辑起点对齐，空间不足时翻到上方。面板样式由应用提供。 |
| `dialog_base` | 进入模态焦点范围。遮罩点击和 Escape 关闭，焦点回到打开前的控件。 | 全窗口遮罩和居中面板分别提供样式，使用模态 Dialog 语义。 |
| `select_base` | 选项打开时触发器保留焦点。方向键跳过禁用项，Enter/Space 提交，Tab/Escape 关闭。接受一次按业务 key 的高亮请求。 | 应用提供触发器、弹层和选项外观。列表至少和触发器等宽，使用 ComboBox/ListBox/Option，公布选中值和高亮项。 |

浮层共用 Plico 的锚点定位、翻转、输入范围和无障碍关系。自定义下拉目前使用 Plico
现有的具名选项集合和应用持有的 `PopoverState`，对应 MyGO 的 SelectBaseOpen。
`popover` 和 `popover_base` 的 `attach_to` 以 `AttachmentPoint` 表达 MyGO `Anchor` 的物理和逻辑锚点。
两轴分别比较原位置和镜像位置的溢出，侧向空间不足时先收窄，再重新测量换行内容。
显式锚定默认留出 4 DIP，`attach_edge_margin` 可覆盖。调用 `attached_origin` 后，
缩放使用翻转后的面板锚点。普通浮层关闭时，若焦点仍在浮层里，归还给打开时的控件。
[Tyle 回归](../apps/gallery-tyle-tests/tests/anchored-popover.tyl)覆盖窄窗重排、RTL、
翻转后的缩放原点和键盘焦点。锚点仅发生变换时，普通点锚定浮层复用上次的固有尺寸，
同宽移动和翻转只需一次定位布局。移动未使用的锚点时，布局次数为零。多个独立浮层同时打开时只定位跟随移动的面板；若面板内还挂有子浮层，先更新父面板，再使用内部锚点的新坐标定位子面板。Tab 顺序将子浮层控件排在其锚点之后。侧向空间收窄时仍按实际宽度重排，Tyle 逐步对比移动后和首次打开的几何结果。
[旧版运行时测试](https://github.com/SunDoge/plico/blob/9fe8e617fb10b2a4ec508197acee0eb1ef95777c/crates/plico-runtime/tests/overlay_bases.rs) 覆盖外部按下的派发、模态隔离、
RTL、嵌套焦点和自定义下拉的键盘行为。

## 可自定义外观的菜单族

对照 MyGO `ui/popovermenu.go`，revision
`74c3f26d8725e839a611e7ce0ef38388a906db20`。

| 契约 | Plico |
|---|---|
| 菜单触发 | `menu_base` 支持按下、Enter、Space、Up、Down，面板和触发器可以分别指定外观。 |
| 上下文菜单 | `context_menu_anchor` 标记目标，`context_menu_base` 在次键的指针位置或键盘的目标下方打开。Context Menu 键和 Shift+F10 可由目标的后代触发。 |
| 级联 | `submenu_base` 支持悬停、点击、方向键和激活键。RTL 交换进退方向，面板沿触发项上边对齐，空间不足时翻向对侧。跨过同级菜单项向子菜单移动时保留 300 毫秒。 |
| 焦点和关闭 | Escape 返回上一层，Tab 离开菜单，选择普通命令关闭整条链，`keep_open` 保留菜单。触发项和各菜单公布展开关系。 |
| 命令组 | `menu_item` 支持命令、选框、单选和自定义外观。 `menu_group` 为纵向单一停靠点，优先选中的命令，左右在组内移动。文本前缀跳转复用框架的类型搜索。 |
| 命令标注 | 自绘菜单项支持副标题、尾部值、提示和平台格式的快捷键。自定义标签内容保留命令名及两侧标注，屏幕阅读器分别读取名称、描述和快捷键。 |

[旧版运行时测试](https://github.com/SunDoge/plico/blob/9fe8e617fb10b2a4ec508197acee0eb1ef95777c/crates/plico-runtime/tests/drawn_menu_bases.rs)验证级联、指针意图计时、位置和焦点。
无障碍树把焦点公布为当前菜单面板，并用 active descendant 指向高亮命令，
标出每组及散列命令的序号和总数。Windows 键盘可高亮禁用命令，Linux 与 macOS 跳过它们。禁用命令可以显示悬停提示。
macOS Control-click 已接入桌面事件路径，待真机验收。
与 MyGO 一样，`menu_item(...).shortcut(...)` 标明命令的按键，应用的键盘处理器负责执行。
已验证在菜单关闭时，快捷键和点击菜单项可调用同一个操作。
`ContextMenuCommand` 为平台菜单提供副标题、提示、快捷键和选中标记，返回值仍由原有命令 ID 路由。
macOS 使用 AppKit 的副标题、提示和键等价。Windows 与 Linux 的菜单窗口绘制副标题和快捷键，
并通过 AccessKit 发布描述与快捷键。

按钮族对照同 revision 的 `ui/widgets.go`、`ui/toggle.go`、`ui/splitbutton.go`。

| 组件 | 布局与绘制 | 输入与语义 |
|---|---|---|
| Button / Primary / Base | 内容横排。普通、主操作和工具栏样式共用按钮外观规则，工具栏在悬停前透明。主按钮在窗口失活时使用普通外观并维持尺寸。Base 可完全由应用绘制。 | Enter、Space、指针和辅助功能可激活。禁用时跳过焦点；可独立提供无障碍名称。 |
| Toggle / ToggleGroup | 开启时保留按下外观。组内按钮共用分段外观，可等宽分配。 | Space 切换并报告按下状态。Tab 进入组，方向键移动焦点。 |
| Menu button | 自绘与原生菜单从触发器逻辑起始边打开。自定义按钮可附原生菜单。 | 指针按下打开，Enter、Space、Up 和 Down 可从键盘打开，公布菜单关系与展开状态。 |
| Split button | 主区段与箭头共用底色、外边框和分隔线。与普通按钮等高，自绘与原生箭头等宽，RTL 时交换区段和外侧圆角。焦点环在两个区段上方绘制。 | 单一 Tab 停靠点记住焦点，方向键切换区段，Alt+Down 从主区段打开菜单。溢出保留两条命令。 |

[旧版按钮菜单测试](https://github.com/SunDoge/plico/blob/9fe8e617fb10b2a4ec508197acee0eb1ef95777c/crates/plico-runtime/tests/native_menu_button.rs)覆盖自定义触发面、按下开合、
RTL 对齐、按钮高度、箭头宽度、溢出路由和窗口激活变化。
`UiContext::window_active()` 在原生菜单接管焦点期间仍返回 true。
把 `Theme::inactive_accent` 设成 `Some(theme.accent)` 可保留主按钮的强调色。
渲染测试验证分段焦点环跨过组内裁剪，包含外边框，并保留父层的透明度。

## 文本输入基础控件

对照 MyGO `ui/textinput.go`、`ui/editor_layout.go`、`ui/textarea.go`，
revision `74c3f26d8725e839a611e7ce0ef38388a906db20`。

- `text_input_base` 编辑单行字符串，沿用原生焦点、选择、撤销、IME 和 Enter 提交。
  `text_area_base` 和主题版 `text_area` 编辑多行字符串，Enter 插入换行。
- Base 省去内建留白、背景、边框和圆角。默认宽度由内容盒的 200 DIP 内在宽度参与布局。
  Base 文本区默认按段落计高，至少三行。主题版沿用 Plico 输入外观，并应用 MyGO 的文本区最小高度。
- `.lines(min, max)` 按当前内容宽度折行测量，包含 IME 预编辑，到上限后内部滚动。
  `.fixed_line_height` 同时用于测量和绘制。只移动普通光标时复用现有布局。
- `.placeholder_color` 和 `.caret_width` 只影响绘制，隐藏光标后仍向宿主提供 IME 候选窗位置。
  字符串绑定区分应用赋值和用户修改，现有 `TextBuffer` 入口继续可用。
- `.max_length` 按 UTF-16 单元限制键入、换行、输入法提交和粘贴。替换选区时，
  用剩余文本计算空余容量，保留能放入的完整字符前缀。应用赋值与撤销保留原文。
- `.on_paste` 在插入前收到剪贴板文本，非文本内容传入空字符串。快捷键和文本上下文
  菜单共用这个入口。回调返回 `true` 时保留值、选区和撤销历史。

上下键和翻页在连续移动时记住排版后的水平位置，经过短行再到长行会恢复原列。双击按词选，三击选中含换行的整个段落。[光标回归](../apps/gallery-tyle-tests/tests/text-vertical-navigation.tyl) · [指针选区回归](../apps/gallery-tyle-tests/tests/text-pointer.tyl)

普通左右键沿排版后的视觉顺序移动。在拉丁文与希伯来文交界处保留光标所在的一侧，按住 Shift 替换选区时会保留中间未选的逻辑字符。[双向文字导航回归](../apps/gallery-tyle-tests/tests/text-bidi-navigation.tyl)

同一文本框内点击会先在原选区确认预编辑，再移动光标。Linux X11 已用 Fcitx5 拼音验证：输入 `nihao` 后点击开头并键入 `X`，结果为 `X你好`。[桌面复验步骤](testing.md#linux-xim-pointer-placement)

[Tree 输入测试](../crates/plico-tree/tests/text_editing.rs)覆盖编辑和无障碍文本替换，
[富文本编辑器测试](../crates/plico-editor/tests/richtext_view/hosted_editor.rs)覆盖宿主编辑器的文本输入。
普通输入框会发布逻辑文本范围，并接收有方向的选区设置。密码输入保持无范围投影。
宿主编辑器可通过 renderer widget 契约提供 UTF-16 文档范围、选区和可见字符位置。

## 树控件基础

对照 MyGO `ui/tree.go` 与 `ui/treebase_test.go`，
revision `74c3f26d8725e839a611e7ce0ef38388a906db20`。

- `tree_base` 允许应用设置树容器布局。`tree_item_base` 接收独立的行和子组声明，
  行获得自动推导的深度和展开状态。子组只在分支展开时挂载，动态条目使用业务 key。
- 树占用一个 Tab 停靠点。重新进入时优先恢复上次的焦点项，没有记录时优先选中的项。
  方向键穿过可见行，RTL 交换进入与退出方向，Home、End 和前缀搜索复用现有运行时。
  关闭含焦点的分支后，焦点回到仍显示的父项。
- `tree_disclosure` 为自定义行提供指针展开区域，键盘和无障碍展开直达同一个布尔绑定。
  无障碍树以 TreeItem 和 Group 表达层级，公布可见条目的位置、总数和展开状态。
  主题版也共用展开派发和序号投影。
- `UiContext::focus_visible()` 让应用控制自定义行的键盘焦点外观。

[旧版运行时测试](https://github.com/SunDoge/plico/blob/9fe8e617fb10b2a4ec508197acee0eb1ef95777c/crates/plico-runtime/tests/tree_base.rs)覆盖展开重排、Tab 焦点恢复、
嵌套语义、指针展开、RTL 和主题版披露动作。大规模树的虚拟化由现有 Outline 承担。

## 从 C# 组件包补齐的 Rust 入口

`chip` / `tag`、`pagination`、`alert` / `notification`、`empty_state`、`skeleton`、
`Tone` / `badge_tone` 现已提供 context-first Rust 函数。场景效果提供 typed
`LiquidGlass` / `BackdropBlur` / `ScrollEdgeSide` 和 `backdrop_blur` / `scroll_edge`。
布局和 leaf builder 可使用 `.blur` / `.no_shadow`，无需通过 C# 或手工拼 shader uniforms。

圆角字段、玻璃轮廓及 opaque fallback 已连接；Rust 控件和布局默认连续圆角。
wgpu 材质包含 Regular/Clear/Clarity、悬停／按压反馈、连续内外阴影与受 sigma 预算约束的背景预滤波；
应用复用框架 API，不维护效果源码。
原有共享后端优化与本轮新增项的详细对照、测试和限制见
[C# MyGO 改进迁移到 Rust](experiments/csharp-mygo-rust-migration.md)。

## 由既有子系统覆盖

- Code editor / Rich text editor：`plico-editor`（独立 crate 与 widget 契约）。富文本编辑器
  按 MyGO 的优先级粘贴 RTF，在缺少 HTML 时保留段落、列表、强调和链接。
  同一进程的编辑器之间复制富文本时，粘贴保留原附件像素，即使目标文档注册了同名图片。
  跨进程粘贴使用剪贴板里可交换的表示。[附件复制测试](../crates/plico-editor/tests/richtext/clipboard_images.rs)
- Markdown：`plico-markdown`。
- Video：`plico-video::FramePlayer` 可在默认构建中播放带时长的预解码帧；
  原生解码器最多预读两帧。宿主传入时钟、可见性和减少动态效果设置，播放器返回下次唤醒时间。
  Gallery 的 `video` 预览使用 `plico_video::video(ui, &mut player).show(ui)` 显示波形短片，
  支持播放、暂停、键盘定位和循环。桌面和 Web 都使用 `Bitmap` 接收解码后的 RGBA8；
  分离式 WASM 的单条归档上限为 1 MiB，需把节点元数据和像素一起计入。
  [预览源码](../apps/gallery/src/component_preview/video.rs) · [像素回归](../apps/gallery-tyle-tests/gpu/media.tyl)
  `FramePlayer::from_gif(&bytes)` 按需合成索引帧，支持透明背景、恢复前态、跳转和循环。
  [GIF 回归](../crates/plico-video/tests/frame_clock/gif.rs)
  `FramePlayer::from_apng(&bytes)` 保留压缩数据，按播放位置解码和混合子帧，跳过独立封面，也支持单帧 PNG。
  [APNG 回归](../crates/plico-video/tests/frame_clock/apng.rs)
  浏览器可以从内存加载编码视频。Chromium 已验证 VP9 画面、Opus 音频、跳转、循环和资源释放，
  测试入口为 `mise run test:browser-video`。Firefox 已通过同一套回归，Safari 待验收。
  桌面端用 GStreamer 打开本地文件、网络地址或内存数据，支持暂停、跳转和循环播放。
  [系统播放器用法](video.md)
  [帧时钟测试](../crates/plico-video/tests/frame_clock.rs) · [解码器测试](../crates/plico-video/tests/frame_worker.rs)
- Drawing：`Drawing` / `UiContext::draw` 提供框架绘制命令。
- Motion / Transitions / Transforms / Right-to-left / Views / Windows / Testing / Accessibility：
  由 Engine、Clock、样式动画、Direction、SemanticRole 投影与测试协议提供，不是单独控件。

## 已确认的缺口

- 自定义文本输入客户端支持通过 `FrameSource` 同步查询聚焦文档的 UTF-16 范围文本、
  窗口坐标边界和点位字符索引。组件可按查询提供数据，范围可以超出周边文本快照。
  桌面 IME 仍使用有界快照，平台输入法的原生同步回调仍待接入。查询可携带编辑器实际返回的 UTF-16 范围，
  内置文本框按组合中的文档查询文本，密码框拒绝文档查询。普通文本框和多行文本框
  向桌面发送光标附近最多 3999 字节的 UTF-8 上下文，另以文档 UTF-16 坐标报告组词范围与选区。
  内置编辑器使用当前排版将窗口点位映射到字符，也可查询可见字符或光标的窗口矩形。
  `plico-editor` 的代码与富文本编辑器也支持任意 UTF-16 文本范围查询，周边快照的
  光标使用局部字节坐标，选区和组词范围使用文档绝对坐标。富文本编辑器从当前可见段落的
  排版查询范围矩形与点位字符索引，跨视觉行的范围返回起点光标。代码编辑器也支持这两项
  查询，diff 视图按实际可编辑的行和列处理点位与范围。

- Web view：已接入原生子视图的布局投影，包括稳定的页面尺寸、裁剪、上层控件的输入遮挡、
  模态隔离和切换页面时的显隐。宿主登记已创建的子视图资源后，运行时在对应声明位置生成
  wgpu 透明开孔，并返回同一帧实际开孔的子视图列表。独立透明度层、前景滤镜和共享元素
  转场内的视图暂时沿用原生界面背景。子视图登记期间暂停全窗口主题揭示动画。
  桌面宿主可在支持 Alpha 的窗口登记 `EmbeddedViewHost`，由 shell 在帧提交成功后更新原生位置。
  延迟或失败的提交保留旧位置，隐藏或销毁窗口表面时隐藏子视图。
  macOS 通过 `macos_webview::WebViews` 接入 WKWebView。Windows 通过
  `windows_webview::WebViews` 把 WebView2 放在 DX12 表面下方的 DirectComposition 树中。
  Linux 可通过 `linux-webview` feature 启用 WebKitGTK 4.1。原生 Wayland 下由 GTK 离屏绘制网页，Tree 按布局和裁剪顺序合成，再绘制上层子控件。每页只保留最新待提交帧。
  Linux 示例使用 `cargo run -p examples --example web_view --features linux-webview`。
  三端统一使用 `load_url(&url)` 和 `load_html(html)`，WebKit 另可通过 `load_html_with_base(html, &base)` 解析相对资源。布局入口为 `web_view(key).show(ui, children)`。macOS 使用 `cargo run --example web_view --features macos-webview`。
  Windows 在 `plico-desktop` 上按需启用 `windows-webview`，示例使用 `cargo run --example web_view --features windows-webview`。
  Windows 需要 WebView2 Runtime，并已接入鼠标按键、
  拖拽期间的事件捕获、滚轮、常见系统光标和点击聚焦。触摸按指分别路由，
  手指离开网页边界后仍会将移动和抬起送回起始网页，失焦或网页移除时取消触点。
  Windows 通过 WebView2 的
  `MoveFocus` 和 `MoveFocusRequested` 在网页与 Plico 控件之间交接 Tab／Shift+Tab。
  macOS 使用 AppKit 的 key-view loop，Linux X11 让 WebKitGTK 处理网页内的 Tab／Shift+Tab，
  并从 GTK 的焦点边界继续 Plico 的 Tab 顺序。只有已提交且可交互的网页参与。
  X11 使用整像素窗口形状裁剪网页和避让原生控件，半透明重叠仍有合成限制。
  无障碍树现在发布已提交的网页槽位、名称和焦点动作。Linux 已通过 AT-SPI 将
  焦点交给网页首项。浏览器自身的原生无障碍子树接入仍待完成。原生 Wayland 下，JavaScript
  对话框和文件选择器由独立的 GTK 窗口显示。回归测试覆盖提示框的键盘取消和确认，
  以及取消选文件、重新打开和网页读取文件内容。Wayland 触屏接入 WebKit 的原生触点事件，
  回归覆盖双指、移出网页后继续接收事件、触屏点击和隐藏时取消触点。Wayland 网页通过
  主窗口的 text-input-v3 会话接收预编辑和提交，`bash scripts/wayland-ime-smoke.sh web`
  在 KWin 和 Fcitx5 下验证拼音输入、提交后的周边文本和离开输入框时禁用会话。
  触控板捏合改变 WebKit 的页面缩放，网页会按缩放后的宽度重新排版。手势取消时恢复原比例，
  正常结束时保留比例。`bash scripts/wayland-webview-smoke.sh 1.5 pinch` 验证手势开始位置、
  实时缩放、取消和隐藏恢复后的比例。
  Windows 触控以及 Windows 与 macOS 的焦点交接仍需真机验收。

## 证据

- Sticky 对照 MyGO `ui/sticky.go::stick`。运行 `python3 scripts/compare-mygo-widgets.py`
  可生成带外边距的百分比吸附页眉、页脚。在 MyGO revision
  `74c3f26d8725e839a611e7ce0ef38388a906db20` 下，240×100 与 240×200
  两组 1× 截图逐像素一致。滚动后与 RTL 的几何位置另由 `plico-runtime/tests/sticky.rs` 验证。

- 原生子视图的定位、遮挡和切换对照 MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20`
  的 `ui/webview.go` 与 `ui/webview_test.go`，Plico 运行时测试见
  `crates/plico-runtime/tests/embedded_view.rs`。下穿合成原语对照 `internal/scene/scene.go::OpHole`
  和 `internal/gpu/gpu.go`，GPU 像素测试见 `crates/plico-wgpu/tests/erase.rs`。
  桌面提交顺序参照 `ui/runtime.go` 与 `ui/window.go`，本机 X11 窗口回归入口为
  `native_underlays_follow_acceptance_skips_and_surface_teardown`。WKWebView 的视图层级、
  裁剪、坐标转换和键盘交接对照 `internal/darwin/webview.go`。Plico 通过 AppKit
  的页面边界视图接收退出事件。Windows 网页的视口、裁剪与
  合成层对照 `internal/windows/webview_embed.go`。
- 链接及面包屑对照 MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20` 的
  `ui/widgets.go::coreLink`、`ui/feedback.go::coreBreadcrumbs`。
  `link_url` 与 `Text::inline_links` 共用宿主 URL 请求；`route_link` 接受 Plico 的类型化路由目标。

- 组件与行为测试：`crates/plico/tests/{desktop,indicator,navigation,search,tree,color,form,radio,date,find,alert,split}_widgets.rs`。
- 导航与焦点回归：`crates/plico-desktop/tests/gallery.rs`。建议框、大纲及绘图区回归：`crates/plico-runtime/tests/{suggestion_fields,outline,outline_table,chart_plot}.rs`。
- 语义投影：`crates/plico-runtime/tests/indicator_semantics.rs` 和
  [Tyle Alert Dialog 用例](../apps/gallery-tyle-tests/tests/alert.tyl)。
- 各控件的 API 与已知差异：`docs/components.md`、`docs/desktop-widgets.md`。

## 呈现与合成架构

退出子树、字形几何变换与背景采样顺序的本轮对照见 [呈现生命周期](presentation.md)，包含具体 MyGO revision、源文件、测试与限制。
