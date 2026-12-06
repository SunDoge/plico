mod icons;
mod media;
mod ui;
#[cfg(feature = "video")]
mod video;

use media::{Asset, Catalog, IMAGES, MediaError, VIDEOS};
use plico::{Theme, UiContext};
use plico_desktop::{
    EffectPayload, EffectQueue, EffectRequest, HostView, KeyEvent, WakeCallback, WindowOptions,
};
use plico_dev::App;
use plico_runtime::background::Worker;
use serde::{Deserialize, Serialize};
use snafu::Snafu;
use std::path::PathBuf;
use ui::{Effect, Library};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Design {
    Framebank,
    Stillroom,
}

impl Design {
    fn name(self) -> &'static str {
        match self {
            Self::Framebank => "Framebank",
            Self::Stillroom => "Stillroom",
        }
    }
}

#[derive(usage_rs::Cli)]
#[usage(about = "Framebank — a local reference and media library")]
struct Options {
    /// Media files to add to the library on launch.
    files: Vec<PathBuf>,
    #[usage(long)]
    scenario: Option<PathBuf>,
    /// Write a PNG from the bundled sample library.
    #[usage(long)]
    capture: Option<PathBuf>,
    /// Record a scripted preview as MP4.
    #[usage(long)]
    record: Option<PathBuf>,
    #[usage(long, default = "30")]
    fps: u32,
}

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Could not load the sample library: {source}"))]
    Samples { source: MediaError },
    #[snafu(display("Could not open the Framebank window: {source}"))]
    Window { source: plico_desktop::DesktopError },
    #[snafu(display("Could not capture preview: {source}"))]
    Preview { source: plico_desktop::PreviewError },
    #[snafu(display("Could not save preview: {source}"))]
    Capture { source: plico_desktop::CaptureError },
    #[snafu(display("--scenario requires --capture or --record; choose one output"))]
    Options,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PreviewState {
    selected: Option<u64>,
}

enum LoadEvent {
    Asset(Box<Asset>),
    Failed(String),
    Complete,
}

struct Desktop {
    app: Library,
    worker: Worker<Vec<PathBuf>, LoadEvent>,
    catalog_path: Option<PathBuf>,
    stored: Catalog,
    pending: usize,
    effects: EffectQueue,
    sample_video: Option<tempfile::NamedTempFile>,
    #[cfg(feature = "video")]
    video: video::PlaybackHost,
}

impl Desktop {
    fn new(app: Library) -> Self {
        let worker = Worker::new(
            || (),
            |_, files: Vec<PathBuf>, context| {
                for path in files {
                    if !context.is_current() {
                        break;
                    }
                    match media::load(path.clone()) {
                        Ok(asset) => context.emit(LoadEvent::Asset(Box::new(asset))),
                        Err(error) => {
                            context.emit(LoadEvent::Failed(format!("{} · {error}", path.display())))
                        }
                    }
                }
                context.emit(LoadEvent::Complete);
            },
        );
        let mut desktop = Self {
            catalog_path: Catalog::path(app.design.name()),
            app,
            worker,
            stored: Catalog::default(),
            pending: 0,
            effects: EffectQueue::default(),
            sample_video: None,
            #[cfg(feature = "video")]
            video: video::PlaybackHost::default(),
        };
        desktop.restore();
        desktop
    }

    fn restore(&mut self) {
        let Some(path) = &self.catalog_path else {
            return;
        };
        match Catalog::read(path) {
            Ok(stored) => {
                for asset in &mut self.app.assets {
                    asset.favorite = stored.favorites.contains(&asset.fingerprint());
                }
                let files = stored.files.clone();
                self.stored = stored;
                self.import(files);
            }
            Err(error) => {
                self.app.notice = format!("Could not read library data: {error}");
                self.catalog_path = None;
            }
        }
    }

    fn persist(&mut self) {
        let Some(path) = &self.catalog_path else {
            return;
        };
        for asset in &self.app.assets {
            if let Some(file) = &asset.path
                && !self.stored.files.contains(file)
            {
                self.stored.files.push(file.clone());
            }
            let key = asset.fingerprint();
            let contains = self.stored.favorites.contains(&key);
            if asset.favorite && !contains {
                self.stored.favorites.push(key);
            } else if !asset.favorite && contains {
                self.stored.favorites.retain(|favorite| *favorite != key);
            }
        }
        if let Err(error) = self.stored.write(path) {
            self.app.notice = format!("Could not save library data: {error}");
        }
    }

    fn import(&mut self, paths: Vec<PathBuf>) {
        if !paths.is_empty() && self.worker.send_background(paths).is_ok() {
            self.pending += 1;
            self.app.importing = true;
            self.app.notice.clear();
        }
    }

    fn choose_files(&mut self) -> bool {
        if self.app.importing {
            return false;
        }
        let picked = rfd::FileDialog::new()
            .set_title("Import images and videos")
            .add_filter(
                "Media files",
                &IMAGES.iter().chain(VIDEOS).copied().collect::<Vec<_>>(),
            )
            .pick_files();
        if let Some(paths) = picked {
            self.import(paths);
            true
        } else {
            false
        }
    }

    fn video_file(&mut self, path: PathBuf) -> std::io::Result<PathBuf> {
        if !path.as_os_str().is_empty() {
            return Ok(path);
        }
        if self.sample_video.is_none() {
            self.sample_video = Some(media::demo_clip()?);
        }
        Ok(self.sample_video.as_ref().unwrap().path().to_owned())
    }

    fn open(&mut self, path: PathBuf) -> bool {
        let result = self.video_file(path).and_then(open::that_detached);
        if let Err(error) = result {
            self.app.notice = format!("Could not open file: {error}");
            return true;
        }
        false
    }

    fn effects(&mut self) -> bool {
        let mut repaint = false;
        while let Some(effect) = self.app.effects.pop_front() {
            match effect {
                Effect::Import => repaint |= self.choose_files(),
                Effect::Save => {
                    self.persist();
                    repaint = true;
                }
                Effect::Open(path) => repaint |= self.open(path),
                Effect::Copy(text) => {
                    self.effects.push(EffectPayload::ClipboardWrite { text });
                }
                #[cfg(feature = "video")]
                Effect::LoadVideo(id) => repaint |= self.video.load(&mut self.app, id),
                #[cfg(feature = "video")]
                Effect::StopVideo => self.video.stop(),
                #[cfg(feature = "video")]
                Effect::Pause(paused) => self.video.pause(paused),
                #[cfg(feature = "video")]
                Effect::Seek(seconds) => self.video.seek(seconds),
                #[cfg(feature = "video")]
                Effect::Mute(muted) => repaint |= self.video.mute(&mut self.app, muted),
                #[cfg(not(feature = "video"))]
                Effect::StopVideo => {}
                #[cfg(not(feature = "video"))]
                Effect::LoadVideo(value) => {
                    let _ = value;
                }
                #[cfg(not(feature = "video"))]
                Effect::Pause(value) | Effect::Mute(value) => {
                    let _ = value;
                }
                #[cfg(not(feature = "video"))]
                Effect::Seek(value) => {
                    let _ = value;
                }
            }
        }
        repaint
    }
}

impl HostView for Desktop {
    fn show(&mut self, cx: &mut UiContext) {
        self.app.show(cx);
    }

    fn theme(&self) -> Theme {
        self.app.theme()
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        #[cfg(feature = "video")]
        self.video.set_wake_callback(wake.clone());
        self.worker.set_wake_callback(wake);
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent) -> bool {
        self.app.on_key_event(key)
    }

    fn commit_declaration(&mut self) -> bool {
        self.effects()
    }

    fn discard_declaration(&mut self) {
        self.app.effects.clear();
    }

    fn poll_updates(&mut self) -> bool {
        let mut repaint = false;
        let mut persist = false;
        for event in self.worker.drain() {
            repaint = true;
            match event {
                LoadEvent::Asset(mut asset) => {
                    asset.favorite = self.stored.favorites.contains(&asset.fingerprint());
                    persist |= self.app.insert(*asset);
                }
                LoadEvent::Failed(message) => self.app.notice = message,
                LoadEvent::Complete => {
                    self.pending = self.pending.saturating_sub(1);
                    self.app.importing = self.pending != 0;
                }
            }
        }
        if persist {
            self.persist();
        }
        #[cfg(feature = "video")]
        {
            repaint |= self.video.poll(&mut self.app);
        }
        repaint
    }
}

pub fn run(design: Design) -> Result<(), Error> {
    let args = Options::parse();
    if (args.capture.is_some() && args.record.is_some())
        || (args.scenario.is_some() && args.capture.is_none() && args.record.is_none())
    {
        return Err(Error::Options);
    }
    let assets = media::samples().map_err(|source| Error::Samples { source })?;
    if args.capture.is_some() || args.record.is_some() {
        let scenario = if let Some(path) = args.scenario {
            plico_desktop::PreviewScenario::load(path)
                .map_err(|source| Error::Preview { source })?
        } else {
            plico_desktop::PreviewScenario::<PreviewState> {
                viewport: plico_desktop::PreviewViewport {
                    width: 1280,
                    height: 850,
                    scale: 1.,
                },
                ..Default::default()
            }
        };
        let create = |state: PreviewState| {
            let mut app = Library::new(assets, false, design);
            if let Some(id) = state.selected {
                app.select(id);
            }
            plico_desktop::NativeApp(app)
        };
        if let Some(path) = args.capture {
            scenario
                .render(create)
                .map_err(|source| Error::Preview { source })?
                .write_png(path)
                .map_err(|source| Error::Capture { source })?;
        } else if let Some(path) = args.record {
            scenario
                .record_mp4(path, args.fps, create)
                .map_err(|source| Error::Preview { source })?;
        }
        return Ok(());
    }

    let options = WindowOptions::new()
        .title(format!("{} · Media Library", design.name()))
        .initial_inner_size(1280, 850)
        .min_inner_size(830, 600)
        .centered(true);
    let mut desktop = Desktop::new(Library::new(assets, cfg!(feature = "video"), design));
    desktop.import(args.files);
    plico_desktop::run_source(plico_desktop::Source::new(desktop), options)
        .map_err(|source| Error::Window { source })
}
