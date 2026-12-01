//! Dimensions, timing and view settings for one MyGO-style composition.
use super::{Error, MotionBlur, frame_nanos, frame_rate};
use crate::{Frame, frame::DEFAULT_FPS};
use plico::{Theme, UiContext};

pub(super) type SharedLocalizer = std::sync::Arc<dyn plico::Localizer + Send + Sync>;

pub struct Composition<F> {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub frame_count: u64,
    pub scale: f64,
    pub theme: Theme,
    /// A custom backdrop behind the view. Transparency takes precedence.
    pub background: Option<plico::Color>,
    pub preferences: plico::DisplayPreferences,
    pub motion_blur: MotionBlur,
    /// Leave the unpainted backdrop transparent for alpha-preserving exports.
    pub transparent: bool,
    pub(super) localizer: Option<SharedLocalizer>,
    pub(super) view: F,
}

impl<F> Composition<F>
where
    F: FnMut(&mut UiContext<'_>, Frame),
{
    pub fn new(width: u32, height: u32, frame_count: u64, view: F) -> Self {
        Self {
            width,
            height,
            fps: DEFAULT_FPS,
            frame_count,
            scale: 1.,
            theme: Theme::light(),
            background: None,
            preferences: Default::default(),
            motion_blur: MotionBlur::default(),
            transparent: false,
            localizer: None,
            view,
        }
    }

    pub fn fps(mut self, fps: f64) -> Self {
        self.fps = fps;
        self
    }

    pub fn scale(mut self, scale: f64) -> Self {
        self.scale = scale;
        self
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        self.theme = theme;
        self
    }

    /// Inherit this catalog in the view, its child widgets and portals.
    pub fn localized(
        mut self,
        catalog: std::sync::Arc<dyn plico::Localizer + Send + Sync>,
    ) -> Self {
        self.localizer = Some(catalog);
        self
    }

    pub fn background(mut self, color: plico::Color) -> Self {
        self.background = Some(color);
        self
    }

    pub fn preferences(mut self, preferences: plico::DisplayPreferences) -> Self {
        self.preferences = preferences;
        self
    }

    pub fn transparent(mut self, transparent: bool) -> Self {
        self.transparent = transparent;
        self
    }

    pub fn motion_blur(mut self, motion_blur: MotionBlur) -> Self {
        self.motion_blur = motion_blur;
        self
    }

    pub(super) fn validate(&self) -> Result<Dimensions, Error> {
        if self.width == 0 || self.height == 0 || self.width > 16_384 || self.height > 16_384 {
            return Err(Error::InvalidComposition {
                message: "dimensions must be in 1..=16384 physical pixels".into(),
            });
        }
        if self.frame_count == 0 {
            return Err(Error::InvalidComposition {
                message: "a composition needs at least one frame".into(),
            });
        }
        if self.fps != 0. && !(0.01..=1000.).contains(&self.fps) {
            return Err(Error::InvalidComposition {
                message: "fps must be finite and in 0.01..=1000".into(),
            });
        }
        let (num, den) = frame_rate(self.fps);
        if frame_nanos(self.frame_count, num, den) > u128::from(u64::MAX) {
            return Err(Error::InvalidComposition {
                message: "composition duration exceeds the virtual clock range".into(),
            });
        }
        let scale = if self.scale == 0. { 1. } else { self.scale };
        if !scale.is_finite() || scale < 0. {
            return Err(Error::InvalidComposition {
                message: "scale must be finite and positive".into(),
            });
        }
        let logical_width = (f64::from(self.width) / scale).round();
        let logical_height = (f64::from(self.height) / scale).round();
        if logical_width < 1.
            || logical_height < 1.
            || logical_width > f64::from(u32::MAX)
            || logical_height > f64::from(u32::MAX)
            || (logical_width * scale).round() as u32 != self.width
            || (logical_height * scale).round() as u32 != self.height
        {
            return Err(Error::InvalidComposition {
                message: "physical dimensions must map to whole logical pixels at this scale"
                    .into(),
            });
        }
        self.motion_blur
            .validate()
            .map_err(|error| Error::InvalidComposition {
                message: error.to_string(),
            })?;
        Ok(Dimensions {
            scale,
            logical_width: logical_width as u32,
            logical_height: logical_height as u32,
        })
    }
}

pub(super) struct Dimensions {
    pub(super) scale: f64,
    pub(super) logical_width: u32,
    pub(super) logical_height: u32,
}
