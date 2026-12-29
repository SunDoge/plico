//! MyGO-inspired GPU surfaces: a frosted liquid-glass pane, the chat-glow
//! assistant orb and the wind example's flowing field, all authored in WGSL.
pub(crate) mod retained;

static ORB: plico::ShaderAsset = plico::shader_asset!("../assets/shaders/orb.wgsl");
static WIND: plico::ShaderAsset = plico::shader_asset!("../assets/shaders/wind.wgsl");

static STRIPES: plico::ShaderAsset = plico::shader_asset!("../assets/shaders/stripes.wgsl");
static BLUR_DETAIL: plico::ShaderAsset =
    plico::shader_asset!("../assets/shaders/blur-detail.wgsl").prefilter_backdrop(8.);

/// The Effects page's serializable demonstration state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, plico::Defaults)]
#[serde(default)]
pub struct Effects {
    pub paused: bool,
    #[initial(0.55)]
    pub frost: f64,
    #[initial("lens".into())]
    pub glass_style: String,
    #[initial(0.5)]
    pub clarity: f64,
    #[initial(18.)]
    pub bend: f64,
    #[initial(0.8)]
    pub sheen: f64,
    #[initial(0.6)]
    pub energy: f64,
    #[initial(0.7)]
    pub glow: f64,
    #[initial(0.15)]
    pub hue: f64,
    #[serde(default)]
    pub controls: GlassControls,
}

#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct GlassControls {
    pub tab: usize,
    pub checked: bool,
    pub enabled: bool,
    pub level: f64,
    pub applied: bool,
    pub confirmed: bool,
    pub mode: usize,
}

#[cfg(test)]
mod tests {
    use plico_renderer::shader::ShaderEffectSource;

    #[test]
    fn mygo_effects_validate_under_the_plico_prelude() {
        ShaderEffectSource::try_from(plico::materials::liquid_glass_shader())
            .expect("liquid glass validates with a backdrop");
        ShaderEffectSource::new(include_str!("../assets/shaders/orb.wgsl")).expect("orb validates");
        ShaderEffectSource::new(include_str!("../assets/shaders/wind.wgsl"))
            .expect("wind validates");
    }
}
