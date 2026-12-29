# Context 与独立组件

> 历史记录。本文描述已移除的第一代声明 API。当前写法见 [Tree 组件与布局](tree.md)。

Plico 的主要入口是 Context 首参的普通函数，不要求组件实现统一 Widget trait。

```rust
use plico::prelude::*;

#[component]
fn settings(cx: &mut UiContext, dirty: bool) {
    (column(cx).gap(12).padding(16)).children(|cx| {
        text(cx, "Settings").font_size(24);
        if button(cx).text("Save").primary().disabled(!dirty).clicked() {
            // 更新应用模型。
        }
    })
}
```

UiContext 是当前声明过程的上下文，借用 Engine，管理当前父节点、作用域、主题、时间和输入。控件函数位于 plico::widgets，prelude 同时导出它们。普通应用组件可以返回 ()、Response 或自己的具体结果；调用方直接调用函数。

当前 Rust builder 在配置完成后提交：叶子在读取 response/clicked 或 Drop 时提交，容器在 children 时提交。它没有 `.show(cx)` / `add` 收尾，也不是 MyGO 那种构造时就注册、随后任意修改的通用 Element。借用期间不能再独立使用 Context；`+ |cx| { ... }` 显式重新借用 child context，原生 children 仍可用。`plico::Widget` 仅用于可组合的 immediate 辅助类型；应用组件优先使用普通函数。

## 浏览器 Gallery 预览

官网的独立预览使用真实 Plico 控件。新增预览只需添加
`apps/gallery/src/component_preview/<name>.rs`，实现
`pub(super) fn preview(cx: &mut UiContext)`。用本地状态和示例数据组合控件。
文件名使用 snake_case。页首的 `//!` 可以提供简述，`//! @family Collections`
指定目录分类，`//! @tall` 为较高的内容保留空间。

Cargo 根据文件生成注册表。例如 `progress_ring.rs` 自动获得
`/gallery/?component=progress-ring`。用 `plico-web-host` 的 `gallery` feature
构建并把产物交给官网后，同一示例自动生成官网组件页和可复制的 Rust 代码。
官网可以为它补写详细 API 说明。
添加 `<name>__<variant>.rs` 会在同一组件页生成另一个可操作示例。
用 `//! @name ...` 自定义变体名称，切换变体时同时切换页面上的 Rust 示例。

Gallery 的 Experiments → Sakuga VFX 展示 Button、Switch、Slider、Checkbox、Radio、
Input、Tabs、Progress、Rating、Toast 和 Tooltip。每个组件也有独立的 Sakuga VFX 浏览器预览。
动效取材自 Sakuga VFX，使用原项目的手绘开关帧和描摹字形，许可证见 `licenses/Sakuga-VFX-MIT.txt`。

Experiments → Kubai Icons 对照展示 Line、Duotone 和 Layered 三种图标。运行
`cargo run --locked --release -p gallery -- --page kubai-icons` 可以直接进入该页。
悬停播放单个图标，点击「全部播放」同时查看三组动效。浏览器预览位于
`/gallery/?component=icons--kubai`。用法和性能测试见 [plico-kubai](../crates/plico-kubai/README.md)。

现有预览覆盖输入控件、选择与导航、弹层、状态反馈、布局、虚拟集合、绘制与
Liquid Glass。共享实现的公开变体可以在同一个例子里展示，例如固定与可变高度
分别是两个虚拟列表，`scroll` 页同时包含横向和纵向容器。

`native-menu` 页展示桌面菜单触发器的外观和浏览器中可操作的 Plico 菜单。
`web_view(key).show(ui, children)` 的子视图由桌面宿主创建，官网只提供桌面用法和示例链接。
系统窗口、托盘和系统拖放等服务同样由对应宿主负责。

## 用户组件和可配置容器

行为组件是普通函数：

```rust
#[component]
fn project_action(cx: &mut UiContext, name: &str) -> Response {
    (button_base(cx, name).padding(12).background(Color::Selection)).children(|cx| {
        text(cx, name).color(Color::Accent);
    }).response
}
```

button_base 复用按钮的 pointer、键盘、焦点和无障碍行为，本身没有默认按钮背景、padding 或最小高度。标准 button 添加主题外观；两者都能承载文字、SVG 和布局子内容。accessible label 用于语义，不重复绘制。装饰子节点不会进入 Tab 顺序；交互子控件嵌套会返回 NestedControl，避免焦点和点击归属含混。

需要可配置容器时，函数可以返回自己的 builder，提供 children 和隐藏的 __implicit_key 委托；gallery 的 components::panel 是实际例子：

```rust
(panel(cx, "Projects").padding(16)).children(|cx| {
    project_action(cx, "Plico");
})
```

这种借用 Context 的 factory 不加 #[component]，由 component 在 children 接收者位置附加调用点身份；其 children 内构建内容。普通返回值组件使用 #[component]。当前宏识别内置构造函数名称；任意重命名导入、任意返回借用 builder 的 helper 在 children 接收者位置之外还没有通用推导机制，不能宣称所有函数签名都已透明支持。

## 身份与热重载

#[component] 为静态声明与普通组件调用生成词法身份，原生 children 与 `+ |cx| { ... }` 内部同样被覆盖。Context 首参构造函数直接给 builder 附加身份，避免借用 builder 从临时作用域闭包逸出。动态列表仍使用 `cx.keyed(item.id, ...)` 或显式 `.key(item.id)`，宏无法从循环自动推导业务身份。

宏身份不来自文件行号。文字、空白等编辑可以保持身份；在前方插入新声明仍可能改变后续词法序号，不承诺任意源码重构保持节点身份。应用可序列化模型跨 reload 恢复，schema 不兼容时重置；Context、临时 builder、格式化参数与组件闭包均不作为跨模块对象保存。

## 共享主题与继承

Theme 集中提供 foreground、muted、surface、panel、control、selection、accent、on_accent、border。Metrics 提供 spacing、radius、font_size、label_size、title_size、control_height、interaction_ms；`space(n)` 是间距单位的倍数，compact 使用更紧凑的默认值。

UiContext.theme 返回 Copy 快照，自定义控件与内置控件读取同一组值。文字的字体大小、字重、前景色和 disabled 在容器中继承；子内容显式样式可以覆盖字体/颜色，禁用祖先不能由子节点重新启用。primary 按钮的文字颜色可传给子内容，离开容器后恢复原上下文。

Response 公开 clicked、hovered、enabled 和 focused；press 等瞬时绘制状态仍主要由 host 驱动。checkbox/switch 首参函数返回可配置的 Toggle builder，支持 disabled、gap、字体、尺寸和 motion；`.changed()` 或 `.response()` 读取消费结果，普通语句也会在结束时提交。它们仍不支持任意子内容的 headless base。


## 受控开关与复选框

```rust
switch(cx, "Notifications", &mut settings.notifications)
    .disabled(read_only)
    .gap(8)
    .motion(Motion::Smooth);

if checkbox(cx, "Save automatically", &mut settings.autosave)
    .disabled(read_only)
    .changed()
{
    // 输入已同步更新 settings.autosave；只在这次事件执行。
}
```

`.response()` 返回不持有借用的 ToggleResponse，可查询 changed/checked/enabled。所有配置在消费输入前生效；禁用的父容器不能被子控件重新启用。读取响应和 Drop 共用同一个提交路径，不会切换两次；checked 同时更新业务 bool 和当前声明，后续稳定化再更新依赖它的其他内容。未消费的禁用点击不会残留到重新启用后的下一帧。

Context 首参的 switch/checkbox 从旧的直接 bool 返回值改为 builder；原来 `if switch(...)` 应改为 `if switch(...).changed()`，原来的 `switch(...);` 不需要改。独立值 Switch/Checkbox.show 仍返回 bool，供 immediate 辅助类型使用。

指示器尺寸随 `Metrics.spacing` 缩放。默认间距为 4 DIP，switch 为 36×20，checkbox 为 16×16。内置紧凑主题保留 4 DIP 间距。显式将间距设为 3 DIP 时，两者分别为 27×15 和 12×12。布局和绘制共用这些尺寸。

switch 关闭时的轨道颜色由 `border` 向 `foreground` 混合 15%，旋钮在亮色和暗色主题下都为白色。checkbox 未选中时使用 `panel` 填充，边框由 `border` 向 `foreground` 混合 35%，悬停时使用 `accent`。勾选时框面过渡到 `accent`，两段圆头描边组成的勾以 `on_accent` 淡入。

## 图标与文字对齐

switch/checkbox 的指示器按 Parley 实际排版的首行行高居中，多行标签保持对齐首行；不使用固定 y 偏移或字号倍数猜测。SVG + Text 的可组合按钮继续由 Row 的 center 对齐处理，容忍布局盒独立取整产生的亚像素差异。

文字测量将 Taffy 的 border-box known dimensions 转为内容尺寸，绘制约束也使用扣除 padding/border 后的 content width，因此窄控件和长标签不会使用两套换行宽度。对齐在布局完成或相关 paint patch 后更新；未变的行高复用指示器 scene，纯 checked 动画不强制重排。真实截图和回归范围见 reports/alignment。


Lucide 图标可用 icon(cx, &plico::icons::SAVE) 添加；默认大小跟随继承字号，颜色继承当前前景色，也可 .color 显式覆盖。SVG 仍为装饰子内容，不制造独立交互节点。

### Composed controls

`plico::widgets` and the prelude now export `badge`, `separator`, `choice`,
`segmented`, `collapsible` and `progress`. These are ordinary `#[component]`
functions implemented using public Context-first constructors and children closures;
there is no new renderer widget kind or persistent callback.

```rust
use plico::prelude::*;
#[component]
fn release(cx: &mut UiContext, channel: &mut usize, details: &mut bool) {
    segmented(cx, channel, &["Stable", "Beta", "Nightly"]);
    badge(cx, "Preview");
    separator(cx);
    collapsible(cx, "Details", details, |cx| {
        progress(cx, "Validation coverage", 0.75);
    });
}
```

- `choice(cx, label, &mut selected, value)` supports any `PartialEq` value and
  returns the normal button response. For dynamic lists, wrap each call in
  `cx.keyed(business_id, ...)`. Disable an enclosing container to disable choices.
- `segmented(cx, &mut index, labels)` creates a radio group with one Tab stop
  on the chosen enabled segment. The arrow keys, Home and End move focus and
  select. Empty groups preserve the index. Nonempty groups clamp it.
  Use `segmented_control(...).label(...).fill_equally().changed()` for a named
  track that fills its parent. Call `.width(...)` after `fill_equally` to use
  an explicit track width. Long labels are ellipsized within their share.
- `segmented_base(cx, &mut index, count)` exposes the track and custom radio
  segments. Call `.track(...)` to style the layout and
  `.children(|cx, segments| ...)` to declare named segments with
  `segments.segment(cx, index, label).children(...)`. Each segment can
  supply its own content, styling and disabled state.
- `radio_base` supplies radio semantics for custom contents, and
  `radio_group_layout(cx).aria_label(...).children(...)` names and styles
  a group while preserving its keyboard selection behavior.
- `collapsible` accepts an application-owned bool and returns `Option<R>` from
  its immediate content callback. Enter/Space toggle its button; assistive
  technology receives `expanded`. Following MyGO, its indicator crossfades and
  its measured panel grows/shrinks behind a clip over 200ms. Closing content is
  retained only for the exit, immediately disabled and hidden from semantics,
  then unmounted; reduced motion mounts/unmounts immediately. Keep durable state
  in the application. Inside `accordion`, Up/Down/Home/End move between headers
  and clamp at the ends.
- `progress` shows a labeled fraction and percentage, clamps finite values to
  0..=1 and maps non-finite values to zero. Its composed root exposes a native
  progress-bar role, accessible name and numeric 0..=1 range. Fill animation is
  not implied.
- Theme spacing, typography, density and colors are read each declaration.
  Choice color transitions use the existing injected-clock host motion system.

Reference comparison: local MyGO `ui/tabs.go` and `ui/collapsible.go` separate
behavior from appearance and keep selected/open state with the application.
Its tabs also implement arrows/Home/End; accordion header traversal is shared
with the runtime focus-group path. Disclosures use the shared scalar animation
and measured clip described above. Local Wabou
`crates/plico-shell/src/widgets/controls.rs` uses native painting/event handling
for slider and progress controls. Plico's simple meter currently needs only
layout primitives; slider dragging, text editing, scrolling and overlays still
need dedicated input/layout infrastructure. No source was copied for this batch.

### Navigation and indicators (MyGO ports)

`tree`/`tree_item` use one sequential keyboard stop per visible row; the
pointer disclosure arrow does not add another Tab stop. Up/Down/Home/End,
Right/Left parent-child traversal and one-second buffered prefix selection
follow MyGO's visible-tree behavior. The application continues to own open and
selected values. `sidebar` enables the source-list variant of the same host
policy: only its selected item is in sequential Tab order, and arrow/Home/End
or prefix movement activates the destination so the application's selected
value changes. Section disclosures are not mixed into that item sequence.

`breadcrumbs`, `meter`, `spinner` and `rating` port the local MyGO
`ui/feedback.go` breadcrumb path and `ui/indicators.go` Meter, Spinner and
Rating. They are ordinary context-first functions over public constructors;
there is no new renderer kind or persistent callback.

```rust
use plico::prelude::*;
#[component]
fn status(cx: &mut UiContext, path: &mut usize, disk: &mut f64, stars: &mut u8) {
    breadcrumbs(cx, &["Home", "Users", "Documents"], path);
    meter(cx, "Disk", *disk, 0.0..=100.0, MeterLevels {
        warning: Some(80.),
        critical: Some(95.),
    });
    spinner(cx);
    rating(cx, stars, 5);
}
```

- `breadcrumbs(cx, items, &mut chosen)` renders a path with chevron
  separators: every item but the last is a link and sets `chosen` on click;
  the last item is plain text. It returns whether the choice changed, clamps
  out-of-range choices and leaves an empty path alone. The row carries the
  navigation role and the parents the link role.
- `meter(cx, label, value, range, levels)` shows a labeled percentage bar.
  Below `warning` it is success colored, from `warning` warning colored and
  from `critical` danger colored; a critical level below the warning level
  makes low values the bad ones, as a battery's. Non-finite values show an
  empty bar. For finite ranges the container exposes its accessible name and
  clamped min/max/value through the native meter role.
- `spinner(cx)` draws twelve muted dots fading in turn every 900 ms sized from
  the theme's font size, and requests animation frames while declared. MyGO
  strokes rotated spokes and names the control with `.Label(...)`; Plico's
  spinner has no label parameter, so place explanatory text beside it.
- `rating(cx, &mut value, max)` renders `max` stars, `value` filled in the
  warning color. A click sets that star and a click on the set star clears the
  rating. Hover previews the pending choice. The stars are pointer-only visual
  parts of one slider semantic control: it occupies one Tab stop, arrows step
  by one, Home clears and End chooses the maximum. Values above `max` are
  clamped and the clamp is reported as a change. This is built on
  `UiContext::value_control`, which lets other custom numeric widgets reuse the
  same value queue, focus, keyboard and accessibility behavior. Use
  `rating_labeled` when the accessible name needs application context.
- `stepper(cx, &mut value, range, step)` puts two arrow buttons in a bordered
  column, snapping the value to a step grid anchored at the low bound and
  clamping it to the range. A press steps once, and holding repeats after
  400 ms every 80 ms; the release adds no extra step, while keyboard activation
  steps once. The container is one spin-button focus stop: Up/Right increment,
  Down/Left decrement and Home/End choose the bounds. The pointer arrows are
  excluded from accessibility because the parent owns the value semantics.
  `stepper_labeled` supplies the caller-specific accessible name; `stepper`
  keeps `Stepper` as its convenience default.

The split panes (`split`, `split_vertical`, `split_percent`,
`split_vertical_percent`) are documented in [desktop widgets](desktop-widgets.md).

### Color picker (MyGO port)

`color_picker(cx, &mut Color)` provides a saturation/brightness square,
hue and opacity sliders, editable hex and named swatches. Click or drag the
square, or use its arrow keys. The preview and opacity track use a checkerboard.
Hex accepts RGB, RGBA, RRGGBB and RRGGBBAA. Swatches select opaque colors.
Edits materialize theme tokens as concrete sRGB values.

`Color::rgba(r, g, b, a)` creates a color with straight alpha. `Color::Literal`
keeps packed `0xRRGGBB`; `Theme::resolve_rgba` produces packed `0xRRGGBBAA`.
The wgpu runtime multiplies a color's alpha by the authored paint opacity.

`color_well(cx, label, &mut Color, &mut open)` opens the picker in an anchored
popup. Click, Space or Enter opens the well. Escape and outside clicks dismiss
it, restoring focus to the trigger. The color well exposes the canonical hex
value and expanded state to assistive technology.

### Form fields (MyGO port)

`form`, `field` and `fieldset` port MyGO's `ui/form.go` composition:

```rust
form(cx, |cx| {
    let _ = field(cx, "Email")
        .description("For receipts.")
        .error(if valid { "" } else { "Enter an email address." })
        + |cx| { text_input_string(cx, "Email", &mut email); };
    let _ = fieldset(cx, "Notifications", |cx| {
        let _ = field(cx, "Sound") + |cx| { switch(cx, "Sound", &mut sound); };
    });
});
```

- `field(cx, label)` renders the label, the control its content callback builds
  (preserving the callback's result) and the non-empty description/error texts
  below it; the error uses `Color::Danger`.
- `form` is the spaced column of fields; `fieldset` adds a bold legend.
- MyGO puts a form's labels in a right-aligned column as wide as the widest
  label. Plico's immediate API has no intrinsic measuring pass available to a
  widget, so the port stacks labels above their controls (MyGO's standalone
  `Field`) and does not implement the label column. A label click does not
  focus its control, and the control is not marked invalid by its field's
  error yet.

### Radios, links and history (MyGO port)

`radio`, `radio_group`, `link`, `back_button` and `forward_button` port MyGO's
`Radio`/`RadioGroup` (`ui/widgets.go`), `Link` and the router history buttons.

- `radio(cx, label, selected)` draws the dot and label and returns the normal
  response; the caller owns the chosen value and sets it on `clicked`. The
  button carries the radio-button role and its selected state.
- `radio_group(cx, content)` is the column with the radio-group role and one
  sequential Tab stop. Tab enters at the chosen radio (or the first enabled
  one); either arrow axis wraps through enabled radios and chooses, while
  Home/End choose the first/last. Enter/Space still activates the focused
  radio.
- `link(cx, label)` is accent-colored text with the link role; the declaration
  site decides what a click does, because Plico core does not open URLs. Plico
  text has no underline, so the hover background is the affordance.
- `back_button` / `forward_button` take a `Router`, disable at the ends of the
  history and step it on click. MyGO's right-click history menu and the
  Cmd+[ / Alt+Left shortcuts are not part of the widgets.

### Alert dialog (MyGO port)

`alert_dialog(cx, &mut ModalState, title, message, buttons)` opens with focus
on the last button. Enter activates the focused action, Tab moves between
actions, and closing restores focus to the opener. Assistive technology uses
the title as the alert's name and the message as its description.

Actions determine the panel width and wrap in narrow windows. The title and
message wrap within that width. Handle the returned button index in the
declaration that receives it. Escape returns `ALERT_DISMISSED` (-2), and
idle declarations return -1. Clicking the backdrop leaves the alert open.

### Time input (MyGO port)

`time_input(cx, label, &mut TimeOfDay)` shows independently focusable
hour and minute segments and a localized day-period segment in 12-hour
formats. Click a segment or reach it with Tab, use Left and Right to move
between segments and Up and Down to step the current one. Typing digits
updates the value, and completing the hour moves focus to minutes.
An accessibility increment or decrement focuses the addressed segment and
steps it with the same wraparound as the keyboard.
In 12-hour formats the day period also responds to A/P or the first
character of its localized label. The widget returns whether a user
action changed the value.

The localizer supplies the hour cycle, separator, digits and day-period
position. `TimeOfDay` remains a validated, date-independent value with
`new`, `from_minutes` and `minutes`. See the
[desktop widget guide](desktop-widgets.md#时间输入).

### Sticky header (core extension)

`Layout::sticky(top)` ports MyGO's sticky-scroll behavior for the top edge:
the node stays in normal flow, but after layout the runtime keeps its top at
least `top` logical pixels below the nearest scrollable ancestor's port,
bounded by its containing block. Its descendants move with it, and hit
testing, semantics and painting read the shifted geometry.

This is a top-edge sticky constraint only. MyGO's layout also covers other
edges and offsets; Plico currently implements top only, and a sticky node
still occupies its flow slot (as CSS sticky does).

### Range slider (MyGO port)


`range_slider(cx, label, &mut low, &mut high, range)` ports MyGO's
`RangeSlider` on the shared slider core: one track with a low and a high
thumb, the accent fill between them, and the thumbs cannot cross. Pressing
the track picks the nearer thumb; arrows, PageUp/Down, Home and End move the
focused thumb. Each thumb is a separate Tab stop. Assistive technology sees a
named group containing `label minimum` and `label maximum` sliders, each with
its own value and numeric actions; the group itself does not duplicate a
numeric value. Configure the builder with the same methods as `slider`.
Use `.changed()` to check whether input changed either thumb.

### Number input (MyGO port)


`number_input(cx, label, &mut f64, min, max, step)` ports MyGO's
`NumberInput`: a bounded text field with − and + step buttons. Typed text
applies as soon as it parses inside the bounds; Up/Down and the buttons move by
one step, with the bound button disabled. Enter or leaving the field rewrites
it with the decimals implied by the step; invalid or out-of-range text restores
the current value. Values clamp and step-round to the bounds, and an application
change rewrites the field. Decimal amounts still need a decimal type, as in MyGO.

### Focus traversal

The runtime now exposes the backend focus to declarations: `UiContext::focused()`
returns the focused entity, and `Response::focused()` /
`InputResponse::focused()` report it for the control just declared. Controls
inside a tab strip, radio group, toolbar, tree, list box or menu move focus with
the arrow keys, Home and End; Tab keeps the sequential traversal. Tree and
radio groups use roving Tab order, so only their current item participates in
sequential traversal; radio movement also chooses the focused option. The
focused entity is synchronized from the backend at the start of each frame, so
a declaration reads the previous frame's focus.

### Date input (MyGO port)


`date_input(cx, label, &mut CalendarDate, &mut PopoverState)` shows a
regional numeric date. The calendar popup opens on the current date.
Use arrows, Home/End and PageUp/PageDown to browse, then Enter, Space
or a click to choose. Escape discards the browsed day. Reopening starts at
the bound date, including while the previous popup is animating out.
The trigger exposes the formatted date as its accessible value.
`date_input_with` takes an explicit first day of the week.
Use `date_picker_button(cx, label, caption, date, state)` for a compact trigger with
an application-formatted caption. The button keeps its accessible name as the
date changes. Picking a new day closes its calendar. Escape discards the
browsing cursor, including when the user immediately reopens the popup.

An inline `calendar` selects as its cursor moves. `calendar_browse`
and range calendars keep cursor movement separate from selection.
Use `CalendarResponse::day_selected()` to handle confirmation, including a
click on the current day. Use `changed()` to save a modified day or range.
A calendar takes one Tab stop and exposes the day at the cursor as its
active descendant. With no app localizer, date inputs use ISO dates
and Monday-first weeks. Applications can compose a separate time input
alongside `CalendarDate`.

### Find bar (MyGO port)

`find_bar(cx, &mut open, &mut query, matches, &mut current)` ports MyGO's
`FindBar` while `open`: a toolbar-role bar holding the search field (with the
magnifier and clear button), the "N of M" status, previous/next buttons and
Done. The application owns the query and counts the matches; `current` is
clamped to them and moves round the ends, and the return value reports that
movement. Opening the bar focuses its field and selects the old query. Enter
moves to the next match; Shift+Enter moves to the previous match, while
Primary+G and F3 use Shift to reverse direction. Escape closes the bar. The
changing match count carries a live status role. A closed bar declares nothing,
so the caller's `open` flag is the single source of truth.

Theme gained `Success`, `Warning` and `Danger` tokens (light and dark values
follow MyGO's theme) for the meter fill and filled stars. Themes serialized
before the addition still deserialize with those defaults.

### Desktop style geometry

`padding_x` and `padding_y` override their respective axis; a later `padding`
resets both overrides. `border(width, color)` contributes to layout and painting,
while changing only its color does not remeasure. `clip(true)` uses the backend's
rounded overflow clipping and excludes clipped controls from pointer hit testing.
`min_height` is available on leaf/control builders.

Theme includes ControlHover/ControlPressed, AccentHover/AccentPressed and Focus.
Control/Accent button backgrounds infer their corresponding state colors;
`hover_background` and `pressed_background` explicitly style custom button bases.
Disabled controls skip interaction colors. Keyboard/assistive focus shows a
2px focus ring with a 1px offset; primary pointer-down preserves focus without
showing the ring. Text inputs keep their fill while the border turns accent on
focus and mixes 25% toward the text under the pointer, following MyGO's
`inputBorder`.
Axis padding transitions use the injected clock without view redeclaration.

Desktop metrics now default to 14px text, 6px radius, 32px minimum controls;
compact uses 13px, 5px and 28px. Actual content may require greater height.
The neutral surfaces, thin borders and separate button axis padding follow the
local MyGO theme/widgets/gallery reference, with Plico's own implementation.

控制样式按组合而不是逐控件复制：控件只声明 `button_base`、`text_input`、
`radio`、`switch`、`slider` 等语义角色，运行时的共享 recipe（quiet border、
switch 轨道、checkbox 面板与描边、thumb 面、input 边框）负责 MyGO 的混色规则，
应用只覆盖 token 或 builder 颜色。新增控件组合这些 recipe 即可，不需要再写一套
主题常量。

### Bounded vertical scroll ports and native state

`column(cx).height(240.).scroll_y(true).children(|cx| { ... })` creates a
bounded vertical viewport. In a flex column use `.height(0.).grow(1.)`.
The host owns offsets; wheel deltas chain through ancestors at a boundary,
thumb dragging and track clicks work, and keyboard/assistive focus reveals the
target. Child removal and viewport changes clamp offsets. Scrolling re-flattens
retained geometry and invalidates the scene without running Taffy. Current wheel
handling still goes through the normal immediate declaration path. This is not
virtualization; horizontal scroll, inertia and auto-hide are not implemented.

`plico_desktop::run_tree` accepts a `TreeView` without serialization.
Service handles and sensitive application data remain ordinary host-owned Rust
state. `plico dev` recompiles and restarts the static executable; no dynamic
loader, App reload protocol or ABI feature is involved.

### Generic font families

Text, control and layout builders expose `.font_family(FontFamily::Monospace)`
(and `SansSerif`, `Serif`, `Default`). Layout and button content inherit the
family; `Default` resolves to the configured window family. The Vello runtime
uses the selected family for both text measurement and painting, and keeps
unchanged per-node font choices in its retained paint cache.

```rust
use plico::prelude::*;
fn code(cx: &mut UiContext) {
    column(cx).font_family(FontFamily::Monospace).children(|cx| {
        text(cx, "let value = 42;");
    });
}
```

## Avatar 与 ruby 注音

两个展示组件从 Lyrune 的实际用法中整理而来，位于
`plico::widgets`，也由 prelude 导出。它们使用普通借用 builder，与基础
控件相同，在语句结束时提交；保持两个生命周期参数，支持 component 宏自动 ID。
Gallery 的 Controls 页有 “Avatars & ruby text” 示例。**Meter → Indicators** 中的头像使用
`.name(name).tooltip(name)` 显示姓名缩写，指针停留时显示全名。

```rust
use plico::prelude::*;

avatar(cx).image(cached_image).fallback("JD").size(40.);
ruby_text(cx, "夜空").annotation("よぞら").font_size(28);
ruby_text(cx, "へ").font_size(28);
```

`cached_image` 是 `Option<&ImageAsset>`，也可直接传 `&ImageAsset`。没有图片时
显示调用方提供的占位文字；图片加载、失败重试、账户/缓存生命周期仍由宿主管理。
头像裁成圆形，提供字号、前景/背景色配置。

`ruby_text` 默认继承正文的字号、字重和颜色，注音使用主题 label 字号与 Muted
颜色。注音槽即使没有 reading 也保留，因此同一行混排时正文不会上下跳；默认
高度随注音字号变化，也可用 `annotation_height` 固定。正文 `.spans()` 的范围
是当前片段的本地 UTF-8 字节偏移；歌词解析、全行到片段的范围转换仍留在应用。
支持单独配置注音字号、字重和颜色，不绑定歌曲时间轴或特定业务模型。

### Internal widget state

Number, date, time and color inputs retain their edit state in `cx.state` slots,
identified by the caller and component scope. Drag surfaces, split dividers and
stepper holds keep local slots under their control node. These slots are not
serialized and are reclaimed when no longer declared. Repeated controls in a
loop require `cx.keyed` with a stable item key, as do other stateful components.
Range sliders retain their active thumb per control; removing a slider also
removes its thumb selection. The two thumbs still share one focus stop and
only the low value is exposed in the accessibility tree.

默认控件外观和组合边界见 [MyGO 样式对齐](mygo-style.md)。工具栏内直接使用普通 `button`，不需要逐个 `.ghost()` 或指定投影。
