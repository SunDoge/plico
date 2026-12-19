use super::*;
use plico_renderer::platform::{
    EffectCompletion, EffectErrorCode, EffectPayload, EffectResult, initial_window_resource_key,
};

struct Single<S>(S);
impl<S: FrameSource> Host for Single<S> {
    fn source(&mut self) -> &mut dyn FrameSource {
        &mut self.0
    }
    fn poll(&mut self, commands: &mut Vec<WindowCommand>) -> bool {
        let mut changed = self.0.poll_async();
        while let Some(req) = self.0.take_effect() {
            let op = req.payload.op();
            let result = match req.payload {
                EffectPayload::WindowControl { window_id, command }
                    if window_id.is_none_or(|id| id == initial_window_resource_key(0)) =>
                {
                    commands.push(command);
                    EffectResult::Unit
                }
                _ => EffectResult::Error {
                    code: EffectErrorCode::Unsupported,
                    message: format!("The standalone AppKit host does not implement {op:?}"),
                },
            };
            self.0.complete_effect(EffectCompletion {
                id: req.id,
                op,
                result,
            });
            changed = true;
        }
        changed
    }
}

/// Run one native window on the calling thread. Handles window commands.
/// Use AppKitLoop directly for multi-window or custom effect handling.
pub fn run_source(source: impl FrameSource, options: WindowOptions) -> Result<(), Whatever> {
    let mut driver = AppKitLoop::connect()?;
    let key = initial_window_resource_key(0);
    driver.open(key, options)?;
    let mut host = Single(source);
    host.set_wake(driver.wake());
    while !driver.tick(key, &mut host)? {
        for event in driver.application_events() {
            if matches!(event, UiEvent::Reopen { visible: false }) {
                driver.command(key, WindowCommand::Show);
            }
            host.dispatch(event);
            driver.request_redraw(key);
        }
        driver.dispatch_with_hosts(driver.timeout(key, &host.0), &mut (key, &mut host))?;
    }
    driver.remove(key);
    Ok(())
}
