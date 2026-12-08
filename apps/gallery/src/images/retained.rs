//! Animated images page sharing the Gallery's resident cache and worker queue.

use plico::Localizer;
use plico_renderer::WakeCallback;
use plico_tree::prelude::*;

use super::{AnimationLoader, Format, ImageLoadStatus, Images, animation_loader};

#[derive(Default)]
pub(crate) struct ImagesPage {
    pub(crate) images: Images,
    observed_revision: u64,
    #[cfg(test)]
    loader: Option<AnimationLoader>,
}

impl ImagesPage {
    fn loader(&self) -> &AnimationLoader {
        #[cfg(test)]
        if let Some(loader) = &self.loader {
            return loader;
        }
        animation_loader()
    }

    #[cfg(test)]
    pub(crate) fn use_loader(&mut self, loader: AnimationLoader) {
        self.loader = Some(loader);
    }

    pub(crate) fn set_wake_callback(&self, wake: WakeCallback) {
        self.images.surface.set_wake_callback(wake);
    }

    pub(crate) fn poll_updates(&mut self) -> bool {
        self.images.poll_requests(self.loader());
        let revision = self.images.surface.revision();
        if revision == self.observed_revision {
            return false;
        }
        self.observed_revision = revision;
        true
    }

    pub(crate) fn drop_memory(&self) {
        self.loader().drop_memory();
    }

    #[rustfmt::skip]
    pub(crate) fn show(&mut self, ui: &mut Ui<'_>, language: crate::i18n::Language) {
        let l = crate::i18n::catalog(language);
        let images = &self.images;
        let format = images.inner.lock().unwrap().format;
        if matches!(images.surface.status(), ImageLoadStatus::Idle) {
            images.request(format, false);
        }
        self.observed_revision = images.surface.revision();
        let status = images.surface.status();
        let ready = matches!(status, ImageLoadStatus::Ready { .. });

        column().gap(6.).show(ui, |ui| {
            text(l.text("animated-images", "Animated images")).font_size(28.).weight(700).show(ui);
            text(l.text(
                "real-webp-and-gif-loaded-from-the-network",
                "Real WebP and GIF, loaded from the network.",
            )).color(Color::Muted).show(ui);
        });
        row().gap(8.).wrap(true).show(ui, |ui| {
            for (kind, label) in [(Format::WebP, "WebP"), (Format::Gif, "GIF")] {
                if button(label).key(label).background(if format == kind { Color::Selection } else { Color::Control })
                    .show(ui).clicked()
                {
                    images.request(kind, false);
                    ui.request_rebuild();
                }
            }
            box_().grow(1.).show(ui);
            let paused = images.surface.paused();
            let playback = if paused { l.text("play", "Play") } else { l.text("pause", "Pause") };
            if button(playback).disabled(!ready).show(ui).clicked() {
                images.surface.set_paused(!paused);
                ui.request_rebuild();
            }
            if button(l.text("replay", "Replay")).disabled(!ready).show(ui).clicked() {
                images.surface.restart();
                ui.request_rebuild();
            }
            if button(l.text("reload-from-network", "Reload from network")).show(ui).clicked() {
                images.request(format, true);
                ui.request_rebuild();
            }
        });
        column().width_full().height(340.).clip(true).radius(14.).background(Color::Panel).align(Align::Center)
            .justify(Justify::Center).show(ui, |ui| {
                match &status {
                    ImageLoadStatus::Loading => {
                        text(l.text("downloading-and-decoding", "Downloading and decoding…")).color(Color::Muted)
                            .show(ui);
                    }
                    ImageLoadStatus::Failed(error) => {
                        text(l.text("could-not-load-the-image", "Could not load the image")).weight(600).show(ui);
                        text(error.as_str()).color(Color::Muted).show(ui);
                    }
                    _ => {}
                }
                if ready {
                    animated_image(&images.surface).size_full().show(ui);
                }
            });
        match status {
            ImageLoadStatus::Ready {
                size,
                frames,
                bytes,
            } => {
                text_fmt(format_args!(
                    "{} × {} px · {} frames · {:.1} MiB decoded",
                    size[0],
                    size[1],
                    frames,
                    bytes as f64 / 1048576.
                )).weight(600).show(ui);
            }
            ImageLoadStatus::Failed(_) if button("Retry").show(ui).clicked() => {
                images.request(format, true);
                ui.request_rebuild();
            }
            _ => {}
        }
        text(format.url()).font_size(12.).color(Color::Muted).show(ui);
        text(l.text(
            "google-webp-animation-comparison-sample-local-disk-cache-original-aspect-ratio",
            "Google WebP animation comparison sample · local disk cache · original aspect ratio",
        )).font_size(12.).color(Color::Muted).show(ui);
    }
}

#[cfg(test)]
mod tests;
