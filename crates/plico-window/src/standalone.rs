use super::{Driver, FrameSource, Host, Key, UiEvent, Whatever, WindowCommand, WindowOptions};
use plico_renderer::platform::{
    EffectCompletion, EffectErrorCode, EffectPayload, EffectResult, initial_window_resource_key,
};

struct Single<S> {
    source: S,
    platform: &'static str,
}
impl<S: FrameSource> Host for Single<S> {
    fn source(&mut self) -> &mut dyn FrameSource {
        &mut self.source
    }
    fn poll(&mut self, commands: &mut Vec<WindowCommand>) -> bool {
        let mut changed = self.source.poll_async();
        while let Some(req) = self.source.take_effect() {
            let op = req.payload.op();
            let result = match req.payload {
                EffectPayload::WindowControl { window_id, command }
                    if window_id.is_none_or(|id| id == initial_window_resource_key(0)) =>
                {
                    commands.push(command);
                    EffectResult::Unit
                }
                _ => EffectErrorCode::Unsupported.with_message(format!(
                    "The standalone {} host does not implement {op:?}",
                    self.platform
                )),
            };
            self.source.complete_effect(EffectCompletion {
                id: req.id,
                op,
                result,
            });
            changed = true;
        }
        changed
    }
}

/// Drive a single window and resolve its control effects without shell services.
pub fn run_single(
    driver: impl Driver,
    source: impl FrameSource,
    options: WindowOptions,
    platform: &'static str,
) -> Result<(), Whatever> {
    run_single_with(driver, |_, _| source, options, platform)
}

/// Initialize a source after the window exists so it can bind display-owned
/// services (e.g. the clipboard for the Wayland seat that received an event).
pub fn run_single_with<S: FrameSource>(
    mut driver: impl Driver,
    make_source: impl FnOnce(&dyn Driver, Key) -> S,
    options: WindowOptions,
    platform: &'static str,
) -> Result<(), Whatever> {
    let key = initial_window_resource_key(0);
    driver.open(key, options)?;
    let source = make_source(&driver, key);
    let mut host = Single { source, platform };
    host.set_wake(driver.wake());
    loop {
        if driver.tick(key, &mut host)? {
            if !host.source.close_requested() {
                break;
            }
            driver.request_redraw(key);
        }
        for event in driver.application_events() {
            if matches!(event, UiEvent::Reopen { visible: false }) {
                driver.command(key, WindowCommand::Show);
            }
            host.dispatch(event);
            driver.request_redraw(key);
        }
        driver.dispatch_with_hosts(driver.timeout(key, &host.source), &mut (key, &mut host))?;
    }
    driver.remove(key);
    Ok(())
}
