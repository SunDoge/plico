use super::*;

/// Desktop host wrapper; workers and decoded resources do not enter app checkpoints.
pub struct GalleryHost {
    pub app: crate::Gallery,
    effects: plico_desktop::EffectQueue,
    loader: AnimationLoader,
}
impl GalleryHost {
    pub fn new(app: crate::Gallery) -> Self {
        static LOADER: OnceLock<AnimationLoader> = OnceLock::new();
        let loader = LOADER
            .get_or_init(|| {
                ImageLoader::new(
                    |format, refresh, context| load(*format, refresh, context),
                    |decoded| usize::try_from(decoded.image.byte_len()).unwrap_or(usize::MAX),
                )
            })
            .clone();
        Self {
            loader,
            app,
            effects: plico_desktop::EffectQueue::default(),
        }
    }
}
impl plico_desktop::HostView for GalleryHost {
    fn show(&mut self, cx: &mut UiContext) {
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(
            self.app.router.current(),
            crate::Page::LiquidGlass | crate::Page::LiquidGlassShowcase
        ) {
            use chrono::{Datelike, Timelike};
            let local = chrono::Local::now();
            self.app.liquid_showcase.clock_readout =
                Some((local.hour(), local.minute(), local.month0()));
            self.app.liquid_showcase.card_date =
                Some((local.weekday().num_days_from_monday() as usize, local.day()));
            cx.request_rebuild_at(
                cx.now()
                    + std::time::Duration::from_millis(
                        60_000
                            - (u64::from(local.second()) * 1_000
                                + u64::from(local.nanosecond() / 1_000_000)),
                    ),
            );
        }
        plico_dev::App::show(&mut self.app, cx);
    }
    fn take_effect(&mut self) -> Option<plico_desktop::EffectRequest> {
        if let Some(url) = self.app.liquid_showcase.card_link.take() {
            self.effects
                .push(plico_desktop::EffectPayload::OpenUrl { url: url.into() });
        }
        self.effects.pop()
    }
    fn theme(&self) -> Theme {
        plico_dev::App::theme(&self.app)
    }
    fn set_frame_time(&mut self, time: plico::FrameTime) {
        plico_dev::App::set_frame_time(&mut self.app, time);
    }
    fn on_unhandled_key(&mut self, key: &plico::KeyEvent) -> bool {
        plico_dev::App::on_key_event(&mut self.app, key)
    }
    fn on_app_lifecycle(&mut self, event: plico_renderer::AppLifecycleEvent) -> bool {
        if event == plico_renderer::AppLifecycleEvent::MemoryWarning {
            self.loader.drop_memory();
        }
        false
    }
    fn poll_updates(&mut self) -> bool {
        if self.app.router.current() == crate::Page::Images {
            self.app.images.poll_requests(&self.loader);
        }
        false
    }
}

#[cfg(test)]
mod tests;
