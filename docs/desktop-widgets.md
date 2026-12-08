# Desktop widgets

Gallery 的 Desktop patterns 页面提供 tabs、toolbar、toast、drag surface、breadcrumbs、
meter、spinner、rating、stepper 和 split 示例。

## Toast presence

`ToastHost` 保存通知；在视图中调用一次 `toast_viewport(cx, &mut host)`。
Viewport 挂到窗口根节点，因此不会受调用处的小尺寸或滚动裁剪限制。
加入或续期时，辅助技术依次播报标题和说明，各一次。

- 入场和退场使用透明度与 16 px 的垂直位移，时间来自注入的 Clock。
- 时长使用主题的 `interaction_ms`；设为 0 可关闭过渡。
- 关闭后立即停止接受输入，但保留卡片直到退场结束。同 ID 的通知在退场期间重新加入，会从当前进度反向进入，保留节点身份。
- `len()` / `is_empty()` 只统计有效通知；`toast_viewport` 在仍有退场卡片时也返回 true。
- 指针停在卡片正文或按钮上时暂停超时；离开后继续剩余时间。排队而尚未显示的通知不消耗寿命。
- 静止的 sticky 通知以及悬停中的静止通知不持续请求帧；退场结束后也停止请求。

容器通过 `UiContext::hovered_within()` 观察整个卡片的命中范围。
Runtime 只查询主动观察的容器，由 Adapter 反馈可见几何，覆盖非交互正文的悬停。

可重现的离屏入场预览：

```sh
cargo run -p gallery -- --scenario apps/gallery/scenarios/toast-motion.json --capture reports/toast-motion.png
```

核心测试覆盖动画中断、同 ID 复用、闲置后关闭、超时和零时长；Runtime 测试使用虚拟时钟验证真实几何悬停、帧唤醒和 portal 裁剪。

## Shared application composition

参考 MyGO 的 Form / Toolbar / Tabs 分工，应用优先复用组合控件，而不是各自拼面板：

- `panel(cx, "Title").description("Supporting text") + |cx| { ... }`：主题派生的内边距、间距、圆角与标题。用于 Gallery Controls / Lists、backend-settings 的 Profile 和 services-demo。
- `settings_section` / `settings_row`：设置分组、说明和控件行；窄视口下标签与控件上下排列。Gallery Controls 与 Workspace 使用同一组控件。
- `toolbar(cx).wrap(true)` 配合 `toolbar_spacer(cx)`：允许操作换行，并将尾部状态推到另一侧。设置页和任务示例复用同一套操作间距。

工具栏支持方向键和溢出菜单。表单可用 `cx.labelled_by` 关联外部标签，详见下方字段说明。
Gallery Patterns 的内容区可滚动，通知 viewport 保持在滚动区外。

设置页宽窄布局和侧边栏动画的离屏检查：

```sh
cargo run -p backend-settings --example sidebar_capture
```

输出位于本地 `reports/sidebar/`。设置页通过语义树、控件几何和后端截图测试避免组合控件迁移造成行为差异。

Gallery 的导航使用 MyGO source-list 风格：单色图标、Workspace / Components / Experiments 分组、单行选中态和图标模式。`Toggle navigation` 切换 224 / 64 px；240 ms 过渡由 `UiContext::animate` 通过注入时钟采样宽度，让旁边的内容区按当前宽度重新布局。框架负责连续 retarget、显示节奏声明帧和 reduced-motion，应用只保存 `sidebar_collapsed`，不再维护动画起点、时间或 transient state。选中项使用完整的 `NavEntryAppearance::Quiet` 配色，避免只覆盖背景后继承 `OnAccent` 前景。整个侧边栏共用一个 Tab 停留点，方向键、Home/End 和前缀搜索会选择并滚动到对应页面。

动画 channel 的首次目标、key 隔离、途中 retarget、卸载释放和 reduced-motion 语义对照本机 MyGO `6bd276dda679449336f68277eaaa988e1fadc54b` 的 `ui/widgets.go`、`ui/motion.go`。Plico 仍使用自身 retained engine 和注入时钟；活动 channel 像 MyGO `AnimationFrame()` 一样请求下一次显示节奏的声明帧，不用固定 16ms deadline 限制高刷新率。默认 `nav_entry` 的焦点内强调色、失焦灰色来自同一 revision 的 `ui/sidebar.go`；`Quiet` 是 Gallery 的低强调完整配色，不冒充 MyGO 默认侧边栏外观。

Patterns 页面同时展示可暂停的 WGSL aurora、通知动画和拖拽区域。导航本身不运行持续 shader，避免闲置时额外请求帧。折叠后的可重现预览：

```sh
mkdir -p reports/sidebar
cargo run -p gallery -- --scenario apps/gallery/scenarios/sidebar-collapsed.json --capture reports/sidebar/gallery-collapsed.png
```


## Split 与 Stepper

`split`、`split_vertical`、`split_percent` 和 `split_vertical_percent` 按
MyGO `ui/split.go` 实现。分栏共享自己的实际布局尺寸，窗口缩小时按限制显示，
窗口恢复时恢复应用保存的尺寸或比例。

- 默认分隔线占 1 DIP，拖动手柄覆盖相邻两栏。指针悬停或拖动时显示强调色。
- 分隔线在两栏之间占一个 Tab 停留点。沿分栏方向的按键每次移动 10 DIP
  （标准密度），Home/End 到达范围端点，辅助功能可读取或设置位置。
- `split_pane(cx, &mut size)` 提供末栏绑定、像素范围、间距、双击复位和 RTL。
  阈值外的拖动距离由手柄保留，反向移动回界线后才带动分隔线。

`stepper` 参考 MyGO `ui/indicators.go`。控件只有一个 Tab 停留点和一个 spinbutton 节点，
用 `stepper_labeled` 指定辅助功能名称。方向键步进，Home/End 到达两端可用的步长刻度。
指针按下立即步进，400 ms 延迟加一个 80 ms 间隔后开始重复，每 80 ms 唤醒一次。
键盘、指针和辅助功能共用以最小值为锚的吸附规则，上限落在刻度之间时使用最接近的下方刻度。

`decimal_input` 参考 MyGO `ui/decimal.go`。编辑器以字符串保存精确小数，方向键、旁边的
按钮和辅助功能增减动作都在任意精度整数上应用步长。辅助功能可读取当前文字和数值范围。
有错误时保留输入草稿、标记无效，并把错误提示关联到编辑器。
与 MyGO 一样，放在 `field` 内时由字段显示校验提示。独立编辑器通过无障碍描述提供错误。

`number_input` 参考 MyGO `ui/number.go`，根据步长保留显示小数位。提交或离开输入框时
恢复规范格式。按钮、方向键和辅助功能步进都限制在范围内可显示的数值。

## Field、Form 与 Fieldset

`field(cx, label)` 在独立使用时把标签放在控件上方。放到 `form` 内部时，可见字段的
标签按最宽一项共用右对齐列，并沿控件的首行文字基线对齐。嵌套的 `fieldset` 仍共享
当前表单的标签列。

编辑器的 `.validation_error(message)` 将错误交给最近的字段，适用于同一字段中的多个编辑器。
错误文字显示在该字段的控件下方，分别关联到各自的编辑器。空消息清除错误，
`.invalid(true)` 可单独标记无效状态。

标签可为未命名的控件提供可访问名称。点击标签会聚焦输入框或选中的单选项，也会切换
复选框和开关。`.description(...)` 和 `.error(...)` 显示在控件下方并关联到控件，
辅助技术先读取错误。`.invalid(true)` 可单独标记无效。`fieldset_group` 可禁用整个分组。

在自定义布局中，可以用 `cx.capture_element` 取得标签或帮助内容的节点，用
`cx.capture_control` 取得控件或复合输入里的原生编辑器。接着调用 `cx.labelled_by`
把标签关联到控件，调用 `cx.described_by` 关联一条或多条帮助文字。标签可在控件前后声明。
用 `cx.error_message` 关联错误内容，调用 `cx.set_invalid` 标记无效后，辅助技术会先读错误。

## 时间输入

`time_input(cx, label, &mut time)` 把小时、分钟和 12 小时制的上下午拆成独立焦点。
点击进入一段，Tab 或左右键移动焦点，上下键循环步进。输入数字立即改值，小时输完
会移到分钟。上下午可用本地名称的首字符或 A/P 切换。各段向辅助技术提供带字段名
的 spinbutton，时间值仍是 `TimeOfDay`。

`plico_i18n::Catalog` 使用 ICU 的区域时制、分隔符、数字和上下午位置。
例如 `en-US` 的 `3:04 PM` 与 `zh-CN-u-hc-h12` 的 `下午3:04`。
无时间格式数据的自定义目录和未指定 localizer 的界面使用 24 小时制。

## Source list 与搜索框

`sidebar(cx)` 参考 MyGO `ui/sidebar.go`，返回一个带 tree 角色的滚动列；调用方用
`.width(...)` / `.height(...)` 或 `.grow(1.)` 给出边界，然后在内容闭包里声明 section
和 item。

- `sidebar_section(cx, title, open, content)` 提供带层级的分组标题。绑定 `open` 后，
  可通过点击或辅助功能展开和收起，指针悬停时显示带过渡的箭头。
- `sidebar_item(cx, label, selected, icon)` 报告指针或键盘选择，调用方保存选中项。
  选中行默认使用中性色，键盘导航时显示主题强色和焦点描边。
- 焦点留在容器，选中行作为辅助功能的活动项。方向键、Home/End 和前缀搜索跳过
  分组标题及不可选项，选择后自动滚动。重复输入同一首字母会轮换匹配项。

使用 `Router::view().show()` 托管页面时，返回历史页面会恢复该页仍挂载的上次焦点。
关闭转场或开启减少动效时也会恢复。页面外已有焦点，或新页面显式请求焦点时，保留该焦点。
没有可恢复的控件时，焦点落在新页面的容器上。Tab 进入页面，Shift+Tab 回到页面前的
控件。页面容器本身跳过普通 Tab 顺序，可用 `.page_label(...)` 为辅助技术提供页面名称。
从侧边栏等页外控件导航时，焦点留在原处，辅助技术播报新页面的名称一次。
控件也可在处理用户操作时通过 `cx.announce(...)` 报告一次状态更新。

`search_field(cx, label, placeholder, value)` 参考 MyGO `ui/combobox.go`，在原生文本输入上
提供搜索语义、放大镜和清空按钮。点击放大镜会聚焦编辑器。字段有内容时，点击清空按钮或
按 Escape 都会清空查询并上报 `changed`。空字段的 Escape 交给外层处理，Enter 通过
`submitted` 上报。需要配置宽度、焦点或方向键导航时，可以用 `search_box` 构建同一个控件。

`find_bar(cx, open, query, matches, current)` 参考 MyGO `ui/feedback.go`。打开后聚焦并选中
已有查询，输入框内用 Enter 或 Shift+Enter 切换匹配项。macOS 用 Cmd+G，Windows 与 Linux
用 F3，配合 Shift 反向查找，焦点可以留在文档内。匹配状态由辅助技术播报。输入框内按
Escape 或点击完成会关闭查找栏，并保留查询。


## Tree

`tree(cx, content)` 参考 MyGO `ui/tree.go` 的 `Tree`/`TreeItem`（不是 look-less
`TreeBase`）。它是一个带 tree 角色的普通列，调用方在内容闭包里用 `tree_item` 声明行。

- `tree_item(cx, label, selected, open, depth, content)`：分支传 `Some(&mut open)`，
  行首出现 Expand/Collapse 箭头按钮，点击切换并请求重建；`content` 只在展开时声明，
  关闭即卸载。叶子传 `None`，没有展开状态。
- `depth` 从 0 开始，每层缩进 16 px；父级调用方在 content 里传 `depth + 1`。
  Plico 的 immediate API 没有 MyGO 的 tree builder 上下文，所以深度是显式参数。
- 选中态由调用方传入，使用 Selection 背景和 Accent 前景；标签按钮带 treeitem 角色和
  selected/expanded 状态。
- 树的 Tab 焦点落在行上。箭头按钮用于指针展开与收起，键盘支持
  Up/Down/Home/End、Right/Left 和前缀搜索。

点击、展开状态与卸载都有核心测试覆盖，Gallery Patterns 页提供可展开的示例树。

### 混合态复选框与全选组

`checkbox_state(cx, label, &mut state)` 共用普通复选框的交互和尺寸。
`CheckState::Mixed` 显示短横线，辅助功能会读出混合态。
按空格或点击会从 Mixed 或 Off 进入 On，从 On 回到 Off。

`checkbox_group(cx, label, &mut items)` 从 `CheckboxGroupItem` 所持有的
受控布尔值计算总状态，组标题可全选或清空。成员用业务 ID 保持身份，
返回值报告总复选框的操作。成员的值由其复选框直接更新。
参照 MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20` 的
`ui/base.go`、`ui/widgets.go` 和 `ui/feedback.go`。

### 拆分按钮

`split_button(cx, &mut menu_state, "Save")` 和 `primary_split_button`
把主操作及菜单箭头放在同一个按钮外框内。两个区段分别响应 hover、
按下和焦点，`action_disabled` 可以单独禁用主操作。用 `children`
声明菜单项，读取返回值的 `action.clicked()` 执行主操作。
`children_with_action` 可自定义主区段内容。

两个区段共用一个 Tab 停留点，并记住上次聚焦的区段。方向键切换区段，
Alt+Down 从主区段打开菜单，辅助功能会报告菜单及其展开状态。
窗口内菜单在按下箭头时打开，RTL 从箭头右边缘定位。进入工具栏溢出后，
主操作和菜单箭头各保留一个命令。原生菜单从可见的 More 按钮定位，选择结果仍交给原控件。
主操作样式随窗口激活状态变化，边框纳入原有按钮尺寸。原生菜单接管焦点时保留高亮。
键盘焦点环环绕当前区段，包含组外侧的边框。焦点环在相邻区段上方绘制，
组自身的圆角裁剪仍约束区段背景，外层窗口和滚动区域的裁剪仍然适用。

`menu_button(cx, label).items(build)` 和
`native_split_button(cx, label).items(build)` 通过桌面宿主在按钮下方打开菜单。
主题按钮与 `button_base` 也可用 `.native_menu` 自定义触发面的内容。
拆分按钮可通过 `.aria_label` 独立命名整组，原生版本的 `.items_with_action` 支持图标等主操作内容。
菜单构建器在激活时运行，返回的命令通过 `ContextMenuSelection` 读取。
macOS 使用 AppKit，Windows 和 Linux 使用独立窗口绘制的菜单。
自绘菜单打开后可直接用方向键选择，Home 和 End 跳到首尾可用项。
进入子菜单时跳过禁用项，返回会恢复上一级的高亮和滚动位置。
Windows 和 Linux 的自绘菜单通过 AccessKit 暴露菜单项、禁用状态、子菜单及当前焦点。
`ContextMenuItem::Checkbox` 在勾选和未勾选时都保留复选菜单项语义。
应用收到命令后更新勾选状态，下次打开时会读出新状态。
`ContextMenuCommand::new(id, label).subtitle(...).shortcut(...).into()`
提供带标注的命令，可与既有菜单项混用。快捷键在菜单关闭时由应用绑定。
Windows 与 Linux 的弹出菜单会在受限宽度下对标题和副标题使用省略号，并保留快捷键栏。
Gallery 的 **Patterns → Export** 演示了菜单和默认操作两条路径。

### 下拉选择、组合框与自动补全

普通 `select(cx, state, label, selected, options)` 的触发按钮最小为主题的
35 个间距单位，之后随选中文字增宽。按钮高度遵循主题的控件高度。弹层至少与按钮同宽，可为较长选项扩展，
受窗口边界约束。空间不足时单行省略，辅助功能仍能读取完整选项。
`.width()` 可以指定按钮和弹层宽度，`.max_height()` 可以限制弹层高度。

`combobox(cx, label, &mut selected, options)` 使用独立的查询草稿。
点击输入框或箭头可展开全部选项，输入时先显示前缀匹配，再显示包含匹配。
只有选择选项会改变 `selected`，失焦会恢复已选值。

`autocomplete(cx, label, &mut value, suggestions)` 保留自由文本，并在输入
后显示建议。上下键选中建议，Enter 接受当前建议。没有高亮时，Enter 报告
`SuggestionResponse::submitted()`。两种输入共享同一个建议浮层，指针和键盘
选项都保留编辑器焦点，辅助功能可读取当前高亮的选项。

### 标签输入

`token_field(cx, label, &mut tokens, suggestions).response()` 以可换行的标签
显示已选值。用 Enter 或逗号提交，提交时去除首尾空白和重复值；也可用每个标签
的删除按钮，或在草稿为空时按 Backspace 删除最后一项。添加和删除都会保留
编辑器焦点。用 `.query(&mut draft)` 可由应用管理草稿和建议的顺序，例如
异步查询联系人。

### 就地编辑文本

`editable_text(cx, &mut filename).changed()` 在双击或聚焦后按 Enter 时进入编辑。
类似文件名的值会选中最后一个扩展名之前的文本，点文件名如 `.gitignore`
会选中全文。Enter 接受更改，Escape 恢复原值，两者都会把焦点还给文本。
Tab 或点击其他控件时会提交，并让新的目标保有焦点。
可选择的列表和表格由集合持有焦点。F2（macOS 也支持 Return）编辑选中行，
点按已选行的文字则等系统双击间隔结束后开始编辑，双击仍提交行。

### 切换按钮组

`toggle_button(cx, label, &mut on).changed()` 适合粗体等可独立开关的操作。
点击或松开空格会切换值，辅助功能可读取按钮的持续按下状态。
`toggle_base` 可以保留相同交互并通过 `.children(…)` 绘制内容。
`toggle_group(cx, label)` 给切换按钮和普通按钮提供共用轨道，
`.fill_equally()` 将宽度等分给按钮。单独使用的组占一个 Tab 停靠点，
方向键换焦点，回到组时恢复上次焦点。放进工具栏后，这些按钮参与
整条工具栏的左右键导航，共用工具栏的 Tab 停靠点。

### 工具栏溢出

`toolbar(cx)` 在空间不足时从末尾收起控件，并显示 More 菜单。
选择菜单项会调用原按钮、切换原状态或打开原菜单。切换按钮的选中状态、
禁用项和分组分隔线会在菜单里显示。窗口加宽时，原控件回到工具栏。
需要多行布局时可继续使用 `.wrap(true)` 或 `.flex_wrap(…)`。

### 滚动容器的触控板与触屏手势

鼠标滚轮的刻度由运行时平滑采样。触控板的精确位移直接更新滚动位置。
触控板接管鼠标滚轮的动画时，从当前显示位置开始，即使接触事件尚无位移也能停住动画。

布局开启 `.scroll_x(true)` 或 `.scroll_y(true)` 后，单指滑动会选择
沿起始方向可滚动的最近容器。横纵都可滚动的容器会同时跟随两个方向。
手指移过 8 个逻辑像素后开始滚动。按钮轻点照常激活，沿容器滑动则
取消按压。手势从滑块开始时，沿滑块方向拖动会调整数值，垂直于滑块方向
且容器可沿该方向滚动时，手势会交给容器。轻点滑块仍可选值。

快速滑动后松手会继续惯性滚动，再次触碰可停住视口或接着滑动。
系统开启减少动态效果时，手指仍可直接滚动视口。

布局可用 `.scroll_overscroll(true)` 启用触屏边缘阻尼和松手回弹。
回弹期间滚动条和应用读取的偏移仍停在边界。Gallery 的 Patterns
滚动列启用了此效果。常规桌面容器默认到边即停，系统开启减少动态效果时
也会到边即停。

#### 键盘焦点环

用 Tab 或 Shift+Tab 导航时，滚动容器会为焦点环留出空间。默认环宽为 2 个逻辑像素，与控件边缘相距 1 个逻辑像素。可通过 `theme.metrics.focus_ring_width` 和 `theme.metrics.focus_ring_offset` 调整。负偏移将环移向控件内部，适合会裁剪内容的容器。单个按钮可使用 `.focus_ring_offset(...)` 和 `.focus_ring_color(...)` 覆盖主题。Gallery 的 **Scroll → Keyboard focus** 可用键盘验证上下两侧的滚动边界。

#### 滚动吸附

在滚动布局上使用 `.scroll_snap(Snap::Mandatory)`，再用
`.snap_align(Align::Start)` 标记内容。支持起点、居中和末端对齐，
`.snap_align_x()` 和 `.snap_align_y()` 可只标记一个轴。
`Snap::Proximity` 在距标记不超过视口三分之一时吸附。
滚轮、导航键和滚动条轨道可以切换停靠点，触控板和触屏可自由拖动，
在手势及惯性停稳后吸附。窗口或内容重新布局时，已停靠的标记继续跟随同一个元素。
Gallery 的 Patterns 页有横向卡片示例。

固定高度 `virtual_list` 和变高 `variable_virtual_list` 也可通过
`.scroll_snap(Snap::Mandatory)` 或 `Snap::Proximity` 把行设为纵向停靠点。
`.snap_align()` 可指定每行的对齐方式，默认对齐行首。未挂载的目标行使用列表的高度索引定位，
变高列表测量到真实高度后会更新目标。
只在指定行停靠时，用 `.snap_targets([(0, Align::Start), (200, Align::Center)])`，
每个目标可以独立设置对齐方式。更新目标集合时，强制吸附会在当前停靠点被移除后寻找最近目标。

#### 下拉刷新

在布局上调用 `.pull_to_refresh(refreshing)`。内容在顶部时下拉并松手，
布局返回的 `.clicked()` 会报告一次刷新请求。应用在收到请求后把
`refreshing` 设为 `true`，并在异步操作完成后设回 `false`。
内容拉出 60 个逻辑像素才会触发。短列表也能刷新，逻辑滚动位置始终保持在边界。
Gallery 的 **Patterns → Pull to refresh** 展示了完整流程。

### 虚拟网格

`grid_view(cx, count, min_width, cell_height)` 根据实际视口宽度计算列数，
只为可见行及相邻行构建单元格。使用 `.cells_labeled(key, label, build)` 提供
业务键和辅助功能名称，也能用名称前缀定位条目。用 `.select(&mut cursor)`
启用单选，或用 `.multi_select(&mut cursor, &mut keys)` 启用基于业务键的
多选。方向键移动选择，Home 和 End 跳到首尾，Enter 或双击报告提交。
窗口重新排列列数时，网格保留原视口顶部条目所在的行。
单元格以业务键保留身份。调整列数或跨行重排时，内联编辑的草稿和焦点跟随条目。
编辑项移出可见范围时，只额外保留该单元格。
`.reorderable(true)` 启用鼠标、笔和单指触屏拖拽。触屏轻点仍可选择，
长按 500 ms 后移动可开始重排，长按生效前先滑动则滚动视口。
拖动已选项会移动整组选中项，拖动时显示插入线、跟随指针的单元格副本和多选数量，
靠近视口边缘时自动滚动。触点取消或窗口失焦会结束手势。
`GridViewResponse::reordered` 返回按
原显示顺序排列的源索引和移除前的插入索引，等于条目数时追加到末尾。

### 虚拟大纲

`outline(cx).rows(&mut state, roots, children, key, label, build)` 把已展开层级
铺平成可滚动的树形列表，按业务键保存选择和展开状态。
`.generation(revision)` 让展开列表在数据版本、根项目和展开状态均相同时复用。
方向键操作层级，收起包含当前选择的分支会选中该分支。Alt 点击箭头会递归开合，
键盘可用 macOS 的 Option 或其他平台的 Shift 加左右键。
`.prefix(…)` 可替换行首的缩进与绘制，`OutlineRow::arrow` 保留展开交互。

### 虚拟表格

`table(cx).rows(&mut state, columns, count, key, label, build)` 支持由单元格
内容决定行高，也可通过 `.row_height(…)` 指定固定行高。单元格构建器收到
原列索引，移动表头只改变显示顺序。可拖动列边缘调整宽度，双击边缘按当前
可见内容适宽。标记为 `fixed` 的列保持显示顺序和宽度。
列宽超过可视区域时，表头和表体共用横向滚动位置。可用触控板横向滑动、
Shift 加鼠标滚轮或拖动横向滚动条。从显示顺序首列开始，连续标记为
`frozen` 且具有确定宽度的列会固定在行首。对于 RTL 表格，行首位于右侧。
冻结列可以移动或调整宽度，除非同时设置了 `fixed`。

宽表格可以通过 `.virtual_columns(true)` 只声明横向可视区附近的表体单元格。
所有列都具备确定宽度时生效。可视区两侧各预留半个视口，表头、冻结列和
包含键盘焦点的列会保留。辅助技术仍会收到完整的列数和单元格的显示列索引。

普通单击表头启用单列排序，Shift 或平台主快捷键加点击可追加、更改方向
或移除次要排序。应用用 `TableState::sort` 排序数据，并用业务键保持选择。
`TableResponse::changed` 在排序或列手势提交时报告设置变化。

在表格单元格中直接声明 `editable_text(cx, &mut row_name)` 就能就地编辑。
浏览时焦点属于表格。F2 或 macOS 上的 Enter 编辑选中行，点击已选中的名称会等过
系统双击间隔再进入编辑，双击仍提交整行。编辑时 Enter 或失焦保存，Escape 恢复原值。
Enter 和 Escape 会把焦点交还表格。编辑中的行和列按业务键保留，滚动或排序时草稿继续存在。


#### 表头内容和菜单

`.header_cell(|cx, column| …)` 在列名和排序指示后构建内容，`column`
是原始列索引。用 `.header_menu(|column| …)` 为右键菜单提供
`ContextMenuItem`。点击表头空白处时 `column` 为 `None`。菜单没有命令时
保持关闭。选中命令后，从 `TableResponse::header_command` 读取列和命令 ID。
桌面宿主沿用现有的 macOS 原生菜单和 Windows、Linux 自绘菜单。

#### 行拖放

`.reorderable(true)` 启用表内行重排。拖动已选行会按显示顺序携带整个选区。
拖到边缘时表体自动滚动，插入线按实际行中点定位。分组标题不能拖动。
`TableResponse::reordered` 提供源行索引和移除之前的插入索引，由应用更新数据。
`reorderable` 和 `cell_select` 占用同一个手势，需要选择其中一种模式。
Gallery 的 **Build table** 可切换单元格选择、表内重排和拖到接收区。

表格和树表也可用 `.drag_rows(|indices| …)` 将选中行作为类型化数据拖到
同一窗口中的其他控件。这个手势与表内重排、单元格框选互斥。回调在
指针越过拖动阈值时执行，按显示顺序提供索引。返回 `None` 时保留原始点击。

接收控件在自己的 `children` 里调用 `cx.drop_target::<T>()`。可用
`drop_target_if` 对值做进一步筛选。最内层匹配控件从 `over` 读取鼠标下
的数据，松开指针时从 `dropped` 读取一次。Escape、失焦或在接收区外松开
都会取消。

普通控件可在自己的声明区域调用 `cx.drag(value)`，用同样的接收 API 传值。
指针移动至少四个逻辑像素后开始拖动。内部按钮的短按仍可点击，编辑器和滑块
保留各自的拖动手势。源控件在拖动中移出视图时保留预览和数据。
从 `DragResponse::dragging` 读取源状态，从 `missed` 读取未命中的释放坐标。
按 Escape 取消时不会产生释放坐标。拖到滚动区边缘时，滚动会更新指针下的目标。
Gallery 的 **Drag and drop** 展示普通控件之间的拖放。

Tree 桌面组件可以用 `native_drop_target(formats, actions).show(ui, |ui, response| { … })` 接收系统拖入的纯文本、URI 列表、HTML 或 PNG。`response.over` 是当前悬停的拖放提议，`response.dropped` 交付本次声明收到的内容。HTML 以字符串交付，PNG 保留编码后的字节。旧 immediate API 的入口是 `cx.native_drop(formats, actions)`。
`over` 提供格式和系统建议的操作。宿主在释放后读取匹配的表示，按接收方的
格式顺序一次交付给接收控件。分段读取会等待后续数据，任一格式读取失败会放弃整次交付。
释放时，系统报告的操作必须被目标接受，运行时从内向外寻找匹配的控件。
组件可声明允许 Copy、Move 和 Link，操作列表为空时默认接受 Copy，
实际可用的操作由平台和拖动源协商。已有的窗口级文件事件仍提供从文件 URI
解析的本地路径。Gallery 同一面板内可测试从其他应用拖入。

Tree 用 `drag_area(label).native_drag(data, options).show(ui, |ui, response| { … })`
发起系统拖放。指针移动四个逻辑像素后从 `transfer::Data` 建立一次传输快照。
旧 immediate API 提供 `cx.native_drag(data, actions)` 和 `native_drag_from`。
操作列表为空时使用 Copy。宿主按目标请求编码所提供的格式，默认从最近提交的画面裁出控件作为拖动预览。
要指定图片，可传入
`NativeDragOptions { preview: Some(&image), ..Default::default() }`。
`DragImage::hotspot` 以图片左上角为原点。原图的一个像素对应窗口的一个逻辑像素，
Windows 宿主按显示缩放同步调整图像和热点，AppKit 和 Wayland 接收逻辑尺寸。图片解码失败时回退到控件截图。`NativeDragResponse::outcome`
报告投递、取消或失败。系统返回的操作必须属于拖动开始时实际提供的操作，
否则源控件收到失败结果。系统确认投递但未报告操作时，源控件收到 `Dropped(None)`。
只有收到 `Dropped(Some(DropAction::Move))` 才可按移动处理原数据。同窗口拖放仍可用 `cx.drag(value)`。
Winit 在 Wayland、macOS 和 Windows 提供发起接口，X11 后端提供系统拖入。
Wayland 使用 Winit 0.31.0-beta.4 保留到释放时的数据 offer。

#### 单元格菜单

`.cell_menu(|row, column| …)` 覆盖整个单元格，包括内边距，始终使用原始
列索引。嵌套控件可用 `cx.context_menu(…)` 提供优先于表格菜单的命令。
空菜单保持关闭。选中命令后，可从 `TableResponse::cell_command` 读取
命令 ID、原始列索引、业务行键和当前行索引。行移动或滚出可视区域后，
命令仍按业务键找到原来的行。

#### 分组标题行

`.section_headers(|index| …)` 将指定行渲染为横跨表体的章节标题。构建回调只
收到原始第 0 列。标题固定在列标题栏下方，遇到下一组时被推离。固定行高和
可变行高均支持吸顶。鼠标、键盘、范围选择和全选会跳过标题行。

#### 单元格选择

将 `TableState::selection` 初始化为 `Some(Default::default())`，再用
`.cell_select(true)` 启用单元格选择。单击选择单元格，Shift 扩选，平台主快捷键
加单击切换行而保留列范围。拖到可视区边缘会滚动表格，方向键移动游标，
Shift 加方向键扩选，平台主快捷键加 A 全选。标记为 `row_header` 的列用于
选择整行，单击该列表头会全选。

用 `TableState::selected_columns` 读取显示顺序下的选中列，或用
`TableState::select_columns` 为给定行键设置列范围。单元格构建器中可用
`cx.table_cell_selected()` 读取选择状态，或用 `cx.secondary_clicked()` 响应右键。
`.menu_keeps_selection(true)` 让右键保留选区。`.cells_style(…)` 可调整单元格、
选中行及隔行的颜色。


### 大纲表格

`outline_table(cx).rows(…)` 共用表格的列规格和大纲的树数据。原始第 0 列
在单元格内容前绘制缩进和展开箭头，用户移动该列后箭头也会跟随。通过
`OutlineTableState::set_expanded` 控制展开，表格的排序、列宽和选择保存在
`OutlineTableState::table`，调用方按排序设置提供各级子项。

左右键按当前书写方向展开、收起或移到父子项。单元格选择模式也保留这一
键盘行为，列范围可用指针选择。大纲表格与普通表格共用行列虚拟化、冻结列
与列手势。辅助技术可以读取行层级和展开状态。
## Diff Viewer

`plico_editor::DiffDocument::new(old, new)` 比较两份文本并保留变更块。
把结果交给 `DiffState`，用 `plico_editor::retained_diff::diff_view(ui, &mut state, height)` 显示。
大型比较可在后台构建文档，再由应用把结果交回 UI。

支持左右对照、统一视图、行内词或字符差异、换行和可展开的未修改行。
两侧共用垂直滚动，布局只声明可见范围及相邻的行。Gallery 的 **Diff viewer**
提供可操作的示例。

开启 `state.hunk_actions` 后，审阅栏可以跳转、保留或还原当前变更块。
也可调用 `state.go_to_hunk(index)` 从应用定位。保留把新文本写入比较基线，
还原把基线写回新文本，两种操作都保留原始换行。
`diff_view` 返回 `DiffReviewRequest`，应用调用 `.resolve()` 生成新比较，
再用 `state.finish_review(result)` 安装。如果期间换了文档，旧结果会被拒绝。

用 `diff_view_with_annotations` 在源行下方放置审阅批注。每条 `DiffAnnotation`
指定 `DiffSide`、从零开始的源行索引和稳定的 `Key`，批注内容由应用的回调声明。
组件测量内容高度，在左右对照中为两侧留出相同空间。折叠上下文会同时隐藏其中的批注。
在统一视图中，批注随删除行、添加行或共享行显示。应用替换比较文档时也负责更新批注锚点。

打开 `state.line_selection` 后，可以点击或拖动行号选择源行，按 Shift 延伸选区。
拖到视口上方或下方会继续滚动。统一视图里，删除行属于旧文档，新增行和共享行属于新文档。
`state.selected_lines()` 返回所属侧和从零开始的闭区间，`state.dragging_lines()` 报告拖动状态。
`DiffViewResponse::selection_changed` 同时报告新增、延伸和清除选区。

`DiffState::from_editor(old, editor_state)` 将新文档绑定到共享的
`CodeEditorState`。常规输入、粘贴和撤销会重算编辑附近的差异，远处的变更块继续复用。
首次打开、编辑记录缺失或编辑范围超过局部比较预算时，会做全量比较。桌面端两份文本合计超过
10,000 行或 1 MiB 时，这一步在后台执行。比较期间可查看和编辑文本，审阅操作在结果就绪后启用。
可用 `state.comparing()` 查询状态。
还原一个变更块会在共享文档
写入一笔支持撤销的编辑，并保留编辑器的换行约定。异步审阅结果提交时会校验文档版本。
调用 `retained_diff::inline_editor(&mut state)` 创建内联编辑器，将它保存在视图状态中，再用
`retained_diff::editable_diff_view(ui, &mut state, &editor, height)` 显示。左右对照和统一视图共享光标、输入法和撤销历史。
开启软折行后，上下键和翻页会按屏幕上的折行移动，并保留目标列。Home 和 End 识别当前折行的边界。
光标在高于视口的单条源行内移动时，视图也会随光标滚动。
关闭软折行后，新文档会横向跟随光标，行号和变更标记固定在栏内。
可用横向滚轮、Shift 滚轮或底部滚动条手动滚动。左右对照会联动滚动，两栏分别在各自的内容边缘停住。
统一视图的删除行和新增行共用一个横向位置。
可运行 `cargo run -p gallery --example diff_editor` 查看原生示例。

## 图表数据

`plico::chart` 提供 `Linear`、`Band`、`Log`、`SymLog` 和 `Time`。
标度将数据映射为绘图区的坐标比例，沿 x 向右递增，沿 y 向上递增。
数值和时间标度的 `ticks_with` 可自定义标签。`Time` 接收 Chrono 时间戳，刻度按较早端点的时区对齐。

`stack` 计算普通、归一化和居中堆叠的区间。`min_max` 保留每个像素列的极值、
断点和绘图区边缘的相邻样本。`MinMaxIndex` 索引已经完成的样本块，平移、缩放、
调整尺寸时可复用。查询时传入原始样本和目标 x 定义域，结果的 x 坐标已归一化。
替换历史样本前调用 `reset`。

## 图表绘制

`plot(cx, axes)` 将四侧可选的刻度标签纳入布局，把剩余空间留给绘图区。
`area` 接收普通的 `Layout`，`area_with_labels` 可自定义每侧刻度的内容。
`rect`、`point`、`rule_x` 和 `rule_y` 随绘图区缩放，可使用普通布局的样式。
`anchor` 可按指定的水平和垂直对齐方式放置标签等子内容。
标记可直接用 `Layout::tooltip` 添加悬浮提示，不增加布局层级。

`line`、`area` 和 `sector` 返回 `kurbo::BezPath`。用 `Drawing::stroke`
或 `Drawing::fill` 记录命令，再在绘图区调用 `cx.draw(drawing)`。
路径使用容器内容区的本地坐标，绘制顺序在容器背景之后、子元素之前。
桌面运行时复用未变化的绘制片段。同一容器的绘制内容省略后会清除。
折线和面积支持直线、三种阶梯线及单调曲线，遇到非有限数据点时断开。
`line_into` 可复用调用方的路径缓冲区。`pie` 计算扇区角度，
`slice_at` 按半径和角度查找命中的扇区。

`chart::select` 接收绘图区、按升序排列的横坐标和 `Option<usize>`，
并将当前选择传给子内容回调。指针横向移动时选中邻近点，离开绘图区时清除选择。
Tab 可聚焦绘图区，左右键及 Home、End 可移动选择，Escape 可清除。
点的描述会作为绘图区的辅助功能值，键盘改变选择时还会播报。

运行 `cargo run -p gallery` 并打开 **Charts**，可操作柱形图、实时折线、
堆叠面积、散点图、环图及两种非线性标度示例。

## 富文本文档

`plico_editor::richtext::Text` 是可序列化的不可变快照。段落各有样式，
文字片段各有字符样式，空段落也保留下一次输入的样式。字符偏移按 Unicode
标量计算，换行占一个位置。局部编辑和撤销共用范围之外的段落。

`Document` 保存文档、选区和撤销历史。格式命令作用于选区，只有光标时作用于
下一次输入。`type_text` 按宿主时钟合并连续的输入撤销步骤，`insert_text`
则单独记录。可以给新段落分配业务 ID，分段、合段和撤销遵循 MyGO 的段落身份规则。
附件在文档内占一个位置，导出纯文本时使用附件名称。

`RichTextEditor::new(document.clone())` 可通过 `SurfaceSource` 放进指定布局槽。
编辑器按可见范围排版，支持指针选择、软折行导航、常用格式快捷键和输入法预编辑。
Page Up／Page Down 保留光标的横向位置，配合 Shift 扩展选区。macOS 用 Option+↑／↓
在段落首尾跳转，Windows 和 Linux 用 Ctrl+↑／↓ 跳到段落开头。
双击按词选取，三击按段选取。随后的拖动按同一粒度扩展，可跨段落或反向拖选。
连续点击沿用宿主提供的时间和距离阈值。
`set_read_only(true)` 保留指针和键盘选择、富文本复制及链接点击。只读视图仍参与 Tab
顺序，并作为可聚焦的只读多行字段暴露给辅助技术。应用仍可更新共享文档。
已解码的附件可通过 `set_attachment_image` 注册。未注册的附件显示其名称。
链接点击默认通过宿主打开 HTTP、HTTPS 或 mailto 地址，也可用 `on_link` 接管。
Ctrl／⌘+K 默认把选中的 URL 设为链接。通过 `on_link_command` 可打开 URL 输入面板，
用 `Document::set_link` 应用或移除链接。格式工具栏和链接弹层可用
`keep_pointer_focus` 保留原编辑焦点。

用 `cargo run -p gallery --example rich_text` 打开桌面示例。
原生编辑槽参与窗口的 Tab 顺序。列表中的 Tab 和 Shift+Tab 用于缩进和取消缩进，
代码块中的 Tab 插入制表符。默认启用 Markdown 输入转换，可通过
`set_markdown_shortcuts(false)` 关闭。

复制和剪切向系统剪贴板同时写入 Plico 富文本、HTML、Markdown 和纯文本。
粘贴按 Plico 富文本、HTML、RTF、Markdown、纯文本的顺序选择可用格式，也支持单独粘贴图片。
按 Ctrl/⌘+Shift+V 可按当前位置的格式粘贴纯文本。Plico 富文本格式保留精确字重、
颜色、标签和附件元数据。粘贴产生的段落使用目标文档的身份规则。
`Text::to_html` 和 `Text::from_html` 也可单独用于文档交换。
`Text::from_rtf` 保留段落、对齐、列表、强调和链接。字体、字号和颜色由编辑器主题提供。
`Text::from_markdown` 和 `Text::to_markdown` 用于读写 Markdown 文档。标题、引用、
嵌套列表和任务状态、代码块、行内格式、链接和图片可往返转换。导入时表格转为
制表符分隔的段落，脚注转为文本。字体、颜色、对齐和段落 ID 没有对应的 Markdown 格式。
宿主通过 `ClipboardReadFormats` 读取指定 MIME 类型。`ClipboardContent::formats` 用于在
HTML 和纯文本旁提供具名格式。桌面文件选择仍待接入。

原生无障碍树提供可导航的富文本范围，包括段落换行、字体、字号、字重、颜色和强调。
辅助技术可读取并更改选区，选区使用文档版本拒绝过期操作。已排版的段落还提供
软折行边界、字符屏幕坐标和点到字符的命中测试。未排版的段落仍可读取文字和格式。
链接以可激活的链接节点暴露，附件以带名称和图像范围的节点暴露。两者仍参与正文选区。
Linux 的 AccessKit 适配器可读链接 URI，但目前尚未在 AT-SPI Hyperlink 接口上提供
链接在正文中的起止索引。

## Markdown 预览复制

`plico_markdown::Stream::show` 支持选择预览文本。Ctrl/⌘+C 同时复制当前选区的
纯文本、HTML 和 Markdown。选区截断强调、链接或行内代码时会补齐标记，跨段复制
会保留中间的结构。Ctrl/⌘+Shift+C 把 Markdown 源码作为纯文本和 `text/markdown`
复制，只有光标时复制当前已显示的整份源码。预览的右键菜单提供「复制」「全选」
和「复制为 Markdown」。选区内右键保留选区，选区外右键把光标移到点击处。也可用
菜单键或 Shift+F10 从光标处打开。macOS 使用 AppKit 菜单，Windows 和 Linux
使用桌面自绘菜单。

通用只读选区提供「复制」和「全选」。自定义只读组件可通过 `Layout::copy_selection`
提供富格式内容，通过 `copy_source_menu_label` 添加源码复制命令。

GFM 表格按同列最宽的文本计算列宽，长内容换行，超出预览宽度时可以横向滚动。
列对齐遵循表头的分隔行，开放的流式表格保留已测得的列宽，结束后按最终内容计算。
跨格复制的纯文本用制表符分列、换行分行，完整表格保留 HTML 和 Markdown 结构。
引用、列表和普通段落中的表格都使用共享列宽。辅助技术可按表格、行、表头和单元格
导航，并读取总行列数与所在位置，也可请求滚动到一行。自定义组件可使用
`plico_tree::widgets::intrinsic_table` 复用列宽计算和无障碍分组。

段落和表格里的 HTTP、HTTPS 和 `mailto:` 链接共用文字排版和选区。点击或用 Tab 聚焦后按 Enter
会交给桌面宿主打开，拖动仍选择文字。链接向辅助技术公开名称和标题，表头也有独立
的单元格名称。只读组件可以用 `Text::inline_links` 复用。

`#标题` 链接滚动到当前 Markdown 预览中按文档顺序第一个匹配的标题，支持 Unicode
和百分号编码。应用也可以调用 `Stream::reveal_anchor` 发起一次跳转。流式内容
尚未显示完整的目标标题时，跳转会等待标题显示完整。列表与引用保留子块结构，标题
可独立定位，辅助技术可读取标题及其层级。解析结果通过 `Block::children` 提供嵌套内容。

使用 `ViewOptions::anchor_block` 可以让片段名定位到当前文档里的段落、列表项、
引用或其他块。解析器先解码百分号并保留片段原有大小写，普通标题匹配仍忽略大小写。
回调可以返回 `AnchorBlock::Block` 或 `AnchorBlock::TableRow`。表格行和单元格
定位到整张表，保留表自身的横向滚动位置。返回 `None` 或其他文档的块时继续尝试标题。

应用有自己的页面路由时，可在 `Stream::show_with_options` 中设置 `LinkHandlers::on_route`
把相对路径和查询映射到类型化的 `Router`。`on_link` 接管所有已完成的链接，包括
文档锚点和自定义协议。配置 `on_link` 后，应用负责决定怎样处理目标。默认系统打开器
只接受 HTTP、HTTPS 和 `mailto:`。

使用 `LinkHandlers::menu` 可为链接提供专属右键菜单，菜单构建器接收完整目标。
`on_menu_command` 接收目标和自定义命令 ID。预览自动附加编辑命令，右键落在已有
选区内时保留选区。文档锚点和未写完的链接沿用原有菜单。使用 Tab 聚焦可激活的
链接后，也可按 Shift+F10 打开它的菜单。

Markdown 链接悬停时优先显示标题。没有标题的显式链接显示目标地址，自动链接
和文档锚点省略这一默认提示。跨行链接的提示跟随当前指针所在的文字片段。
`LinkHandlers::preview` 可以按目标返回自定义纯文本，辅助技术仍可读取原有描述。

需要图标、多行内容或其他组件时，使用 `LinkHandlers::preview_content`。运行时等到
链接真正需要显示提示时才调用构建器，并把布局挂在独立浮层中。浮层按当前文字片段
定位，指针事件仍交给下面的页面，辅助技术通过链接描述读取提示。构建器返回 `None`
时使用文本提示。

任务列表默认展示只读复选框。通过 `Stream::show_with_options` 设置
`ViewOptions::on_task` 后，可点击复选框，也可用 Tab 聚焦后按 Space 或 Enter。
回调收到从 1 开始的 Markdown 源行号和请求状态。页面始终根据 Markdown 源码显示
勾选状态。使用 `Stream::apply_task` 可更新流内的标记并保留揭示进度，源码由应用
保存时可用 `TaskChange::apply_to`。正文仍可正常选择，复制 Markdown 会保留任务标记。

顶层引用支持 GitHub 的 Note、Tip、Important、Warning 和 Caution。提示标题、图标和
侧边竖线使用浅色或深色主题对应的颜色。流式输出中，完整标记可先显示为提示标题，
正文到达后沿用同一类型。只有标记的引用在流结束后显示原文。引用或列表里的嵌套标记
沿用普通引用规则。复制 Markdown 保留标记，复制 HTML 保留提示类型，纯文本保留正文。

Tree 的 Markdown 预览在链接字形上停留约 600 ms 后显示提示。普通链接使用标题或地址。
`ViewOptions::links` 中的预览回调可替换为多行文本。提示会跟随折行后的链接片段，
移开指针或按 Escape 可关闭，仍可直接点击原链接。

Markdown 的 `~~删除线~~` 可与粗体、斜体和链接叠加。删除线跟随文字折行，
复制选区时保留 Markdown 标记和 HTML 的删除线格式。

脚注按定义在源码中的顺序编号，重复标签采用第一处定义。正文中的编号以正文 75% 的字号绘制，可点击，
也可用 Tab 聚焦后按 Enter，跳到文末脚注。流式输出中，定义到达后才启用对应链接。
复制选区时，Markdown 保留脚注引用和所需定义，纯文本按页面显示顺序复制。
