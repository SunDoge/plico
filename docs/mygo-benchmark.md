# 下一阶段：对标 MyGo 的完整 UI 体验

目标项目是 [egoist/mygo](https://github.com/egoist/mygo)。早期跑通工作台的记录见下文，完整组件迁移以文末清单为准。

MyGo 的公开文档将 flex/grid 约束、主题颜色和度量、无外观的交互 base 与默认外观组件组织为完整体系。[布局](https://github.com/egoist/mygo/blob/main/docs/ui/layout.md)、[主题](https://github.com/egoist/mygo/blob/main/docs/ui/styling.md)、[自定义组件](https://github.com/egoist/mygo/blob/main/docs/ui/custom-widgets.md)。其 transition 文档还明确位置/尺寸/颜色、进出和共享元素的语义；Plico 目前的属性 tween 只覆盖其中一部分。[Transitions](https://github.com/egoist/mygo/blob/main/docs/ui/transitions.md)。这些是文档所述能力，不是本仓库已实测的完成度或性能比较。

## 三个验收维度

- 好看：统一的语义色、字号/字重、间距、边框、圆角、密度与 motion；浅/深色、焦点、hover、disabled、selected 同属一套规则，页面不各写一套。
- 好写：应用表达内容、状态和操作。常见页面由导航、表单、列表、工具栏和面板组合，不要求开发者反复复制节点树、颜色值和状态判断。
- 好维护：行为基础处理 pointer、键盘、focus 和无障碍；组件层负责外观；业务层负责模型与操作。改主题或组件默认值，不必逐页修改。

## 下一条完整切片

选择一个项目工作台：侧栏导航、项目列表、选中详情、设置与弹层。用同一份业务内容对照 MyGo 的表达方式和效果。任务路径包含选择项目、修改偏好、保存反馈、空列表与错误恢复，而不只是摆一墙控件。

这条切片现在已落实项目选择、独立偏好草稿、保存/重置、归档与恢复，以及公共 Theme/Metrics 和 icon + 文本按钮。导航、项目卡片是普通 Context 首参函数，panel 是应用自己的 builder，不需要给 Context 增加控件方法。弹层、输入、滚动仍未接入。
每一步同时交付应用代码、视觉样本和行为验证。评估指标是页面里多少样式重复、组件修改影响几个文件、窗口缩小时内容是否仍可用，以及键盘操作能否完成同一任务；性能使用同场景同机器测量，不拿各自独立报告直接比较。

## 当前边界

当前 gallery 已有 Workspace / Layout / Controls / Motion 四页；私有 Palette 已移除，使用公共语义色与度量。按钮支持子内容、禁用继承和父按钮语义，keyboard/pointer 路径有真实后端测试。但这还不是完整设计系统；typed Page 也不是完整 router。
Rust 类型、children、编译期身份与 host 动画是 Plico 可以发挥的条件；是否得到更好的 DX，需要以上应用切片给出证据。


## 本机源码对照（2026-10-19）

只读参考 `/home/me/code/go/mygo`，提交 `7e8688284e4b1fc752169ed9db5f51a5f213a2e6`，未修改该仓库。本轮阅读了 ui/frame.go、ui/api_gen.go、ui/base.go、ui/element.go、ui/theme.go、examples/gallery/main.go 和 docs/ui 的 custom-widgets/styling 文档。

| MyGO 的设计 | Plico 的取舍与实际进度 |
| --- | --- |
| Context 管构建环境，独立函数返回 Element | UiContext 与 widgets::button/text/column 等函数是主要应用入口；不保留 Ui 兼容别名。 |
| Element 为池化节点的短期句柄，运行时检查 build generation | 保留借用 Context 的真实 Rust builder，不引入每控件 RefCell/锁。配置结束时提交；还不能像通用 Element 那样创建后任意交错修改。 |
| Children 暂时改变 Context.parent | 保留同步 children 与显式重新借用；使用普通 Rust 的 `+ |cx| { ... }` 或底层 `.children(...)`。 |
| 行为 base 与主题外观分开 | button_base 已支持组合、焦点、语义与禁用继承；其余多 part 控件尚未迁入。 |
| 颜色和 spacing/font/radius 来自同一个主题 | 公共 Theme/Metrics 同时用于默认控件与工作台，light/dark/compact 可实测。 |
| 自定义 widget 是普通函数，可返回 Element | nav_item/project_tile 使用普通函数，panel 返回自定义可配置容器，不强制 Widget trait。 |
| 动态身份需要 key 在读取控件状态前就存在 | component 为静态声明生成词法身份，动态列表显式业务 key。仍不保证源码重构后的所有身份稳定。 |
| 状态直接决定样式，不要求选择器系统 | 继续普通 if/函数和语义 token；host 承担属性动画，应用侧 hover/focus 查询还没有完整接口。 |

Plico 的两个重点是宏减轻静态 key 的负担，以及常驻宿主下的 best effort 应用模块热重载。后者已验证 schema 不兼容时重置，不把“Rust 天生更容易热重载”当作已证实结论；编译时间、ABI/宿主边界和状态迁移仍需要持续测量。

早期工作台优先覆盖受控输入与文本编辑、滚动容器及裁剪、popover/dialog 的焦点和关闭规则。text! 已先解决动态文字临时 String 分配，详见 [文字格式化](text-formatting.md)。

## 完整组件迁移

组件清单以本地 MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20` 的
`docs-zh/ui/README.md`、各组件文档和 `ui/` 对应实现为准。
上面的工作台是早期阶段的验收样例。完整迁移需要逐项验证组件的结构、
外观、输入、辅助功能和动效。Plico 已有同名入口时仍需核对实现。

| 组件族 | Plico 现有入口 | 后续源码比对范围 |
| --- | --- | --- |
| 动作与浮层 | 按钮、ToggleButton、ToggleGroup、MenuButton、拆分按钮（窗口内菜单与桌面宿主菜单）、链接、菜单、右键菜单、分段控件、工具栏（含溢出菜单）、对话框、警告对话框、Popover、Tooltip、Toast | 窗口级菜单配置、桌面菜单的跨平台实机验收 |
| 选择与反馈 | 复选框（含混合态和分组全选）、开关、单选、Select、单值和双值滑块（触屏方向识别、RTL 命中与键盘交互）、步进器、评分、进度、Spinner、Meter、徽标 | 各组件的键盘导航、状态和尺寸逐项验收 |
| 文本输入 | TextInput、SearchField、NumberInput、DecimalInput（精确步进与错误关联）、FindBar、Combobox、Autocomplete、TokenField、EditableText（独立及集合内联编辑）、Field 与独立的标签、描述、错误关联、自定义文本输入客户端（有界 IME 快照、光标定位与滚动） | 自定义文本客户端的原生同步范围查询、点位查询和无障碍编辑 |
| 集合与导航 | 虚拟列表、GridView（虚拟化、多选、跨行保留编辑状态、触屏长按重排与惯性滚动）、Outline（含虚拟化、选择及自定义行首）、Table 与 OutlineTable（横向滚动、冻结列、单元格范围选择和菜单）、Tree、Tabs、Sidebar、面包屑、路由历史 | 各集合的选择和键盘导航逐项验收 |
| 日期、颜色、容器 | Calendar、DateInput、TimeInput、ColorPicker、滚动布局（嵌套轴向选择、双轴惯性、滑块交接、可选回弹与下拉刷新）、Grid、Split、Collapsible、Accordion、Form、Fieldset | Android 式拉伸和刷新指示器、触觉反馈、其余容器的源码尺寸及键盘交互 |
| 编辑器、图表和媒体 | 编辑器、DiffViewer（左右对照与统一视图、可展开上下文、行内差异、变更块导航及保留／还原、行级批注、逐行选择、新文档原生行内编辑、软折行光标导航、横向光标跟随与手动左右联动、实时编辑增量比较、桌面大文档后台比较）、图表数据 API（五类标度、堆叠、直接及索引降采样）、图表绘图区、坐标轴、矢量绘制、标记、路径和指针／键盘选择、Gallery Charts、富文本文档与原生编辑视图（可见段落排版、格式命令、IME、内联图片、Tab 导航、Markdown 输入与文档交换、Plico 富文本／HTML／Markdown 剪贴板）、Markdown 预览（选区复制 HTML／Markdown／纯文本、仅复制源码、桌面右键编辑菜单、GFM 表格排版、行级无障碍与跨格复制（含引用和列表）、段落和表格中的 HTTP、HTTPS 与邮件链接、应用路由与自定义链接处理、链接专属右键菜单、链接提示与自定义组件预览、标题和自定义块锚点（含嵌套块）、源码控制的任务列表、GitHub 提示块、脚注编号与导航）和视频 crate、图片、图标、头像 | 富文本的 RTF、Markdown 预览的其余排版、格式级无障碍和跨平台验收、WebView 宿主合成 |

搜索框与查找栏已按 `ui/combobox.go`、`ui/feedback.go` 核对了焦点和按键契约。
运行时测试覆盖搜索框的清空、IME 与外层 Escape 优先级，以及查找栏的匹配切换、
保留查询和跨焦点快捷键。桌面桥接测试覆盖原生搜索框角色和匹配状态播报属性。

普通 Select 按 `ui/base.go` 和 `ui/widgets.go` 保留触发按钮焦点，以活动选项
报告当前高亮。方向键跳过禁用项并停在边界，Home 和 End 定位首尾可用项。
指针实际移动时才接管高亮，Enter 或 Space 提交，Escape 与 Tab 关闭且保留原值。
选项位置和总数由辅助功能树提供，高亮移动后滚动到可见位置。

`decimal_input(cx, label, value, min, max, step)` 已在框架和 Gallery Patterns
接通。以任意精度整数计算，可保留无效的输入文本并在失焦后继续显示
错误。直接翻译部分的来源 revision 和 MIT 许可随实现记录。
