# 注入式逻辑时钟

桌面应用用 `plico_desktop::run_tree` 或 `run_tree_with_services` 启动，宿主自动注入 `SystemClock`。自己管理原生窗口时，用 `TreeSource::for_window(view, &options)` 接入相同的时钟和透明背景策略。如果宿主需要保存或恢复检查点，改用 `TreeSource::with_clock` 并按需设置背景。

`TreeSource::new(view)` 用于静态截图，默认时间为零。要让测试、回放或录制按指定时间出帧，把 `VirtualClock` 传给宿主。

```rust
use plico::VirtualClock;
use plico_renderer::{FrameSource, Scene, TextContext};
use plico_tree::prelude::*;

struct Timer;

impl TreeView for Timer {
    fn show(&mut self, ui: &mut Ui<'_>) {
        fmt!("{} ms", ui.now().as_millis()).show(ui);
        ui.request_animation_frame_if(ui.now() < Duration::from_millis(200));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let clock = VirtualClock::default();
    let mut source = TreeSource::with_clock(Timer, clock.clone());
    let mut text = TextContext::new();
    let mut scene = Scene::new();
    for step in [0, 100, 0, 100] {
        clock.advance(Duration::from_millis(step))?;
        source.render_frame(&mut scene, &mut text, (640, 300), 1.)?;
    }
    assert!(!source.has_anim());
    Ok(())
}
```

运行 `cargo run --locked -p plico-desktop --example virtual-clock` 会输出 0、100、100、200 毫秒对应的文字和下一帧请求。第二个 100 毫秒演示暂停。整个过程无需打开窗口或调用 `sleep`。

## 帧时间和调度

`ui.time()` 返回 `FrameTime { now, delta }`，`ui.now()` 可单独读取当前时间。时钟初始采样的 `delta` 为零，后续采样使用相邻时间之差。在同一帧为处理输入而重复声明时，所有控件使用同一份时间快照。

- `ui.request_rebuild()` 请求在当前帧重新声明。仅当状态真的变化时调用，避免声明无法收敛。
- `ui.request_animation_frame_if(active)` 在需要时请求下一帧。上例到了 200 毫秒就停止请求，空闲的窗口可以休眠。
- `ui.request_rebuild_at(at)` 适合定时更新。普通悬停和宿主驱动的绘制动画可以直接复用已声明的内容。

主题转场、布局、样式和数值动画共用宿主的时间源。长时间空闲后新动画会重设时间基线。若动画进行中宿主停顿，恢复时会按已过时间采样。桌面宿主同时接入系统的减弱动态效果偏好。

## 外部时钟

`Clock::now()` 返回从逻辑起点开始的 `Duration`，时间必须单调递增。可注入自己的 `Clock` 或 `Arc<T>`，其中 `T: Clock`。`VirtualClock` 的所有克隆共享进度，`set` 拒绝回退，`advance` 检查溢出。暂停、缩放和步长由宿主控制。暂停逻辑时间时，宿主还要决定是否继续调度重绘。

Bevy 集成通过 `plico-bevy` 桥接时间，核心不依赖游戏循环或异步执行器。桌面时钟测试覆盖窗口调度、外部时间源、同帧采样和布局转场，虚拟时钟和动画测试还检查暂停、时间边界、定时更新和弹簧采样。
