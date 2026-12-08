//! Native WGSL adaptations of glsl-playground; only one study animates at a time.
pub(crate) mod retained;

static ART_GLASS: plico::ShaderAsset = plico::shader_asset!("../assets/shaders/art-glass.wgsl");

static SEARCH_ICON: plico::SvgAsset = plico::SvgAsset::new(
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4.5 4.5"/></svg>"#,
);

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Playground {
    pub study: String,
    pub paused: bool,
    pub energy: f64,
    pub refraction: f64,
    pub blur: f64,
    pub drop: f64,
    pub query: String,
}
impl Default for Playground {
    fn default() -> Self {
        Self {
            study: "wave".into(),
            paused: false,
            energy: 0.65,
            refraction: 28.,
            blur: 5.,
            drop: 0.,
            query: String::new(),
        }
    }
}

const STUDIES: [(&str, &str); 6] = [
    ("wave", "Voice wave"),
    ("dots", "Fluid dots"),
    ("lens", "Liquid lens"),
    ("search", "Liquid search"),
    ("edge", "Edge light"),
    ("art-glass", "Art glass"),
];

fn lens_values(searching: bool, drop: f32, refraction: f32, blur: f32) -> [f32; 16] {
    if searching {
        [
            0.5,
            0.035 + drop * 0.64,
            0.075 + drop * 0.25,
            0.10 - drop * 0.025,
            12.,
            66. - drop * 42.,
            refraction,
            blur,
            0.95,
            0.12,
            1.05,
            60.,
            1.,
            0.,
            0.,
            0.,
        ]
    } else {
        [
            0.52, 0.52, 0.30, 0.34, -1., 0., refraction, blur, 0.94, 0.12, 1.12, 100., 0., 0.45,
            0., 0.,
        ]
    }
}

fn description(study: &str) -> &'static str {
    match study {
        "art-glass" => {
            "Refractive glass spheres with opal inclusions, glitter rings and defocused lights."
        }
        "dots" => "Six dots merge in pairs, gather and burst using damped spring equations.",
        "lens" => {
            "Curved refraction, spectral separation, a dark upper mirror and an equatorial highlight."
        }
        "search" => {
            "Drag down from the top edge, release or scrub the drop: gradient-aware smooth union blends the top edge into a capsule. The final field accepts text."
        }
        "edge" => {
            "Two light lobes follow a parabolic corner SDF. Procedural noise replaces the reference's 3D texture."
        }
        _ => {
            "Four spectral ribbons with Lorentzian glow and a soft envelope. Intensity controls the wave amplitude."
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn framework_playground_assets_validate() {
        for asset in [
            plico::effects::voice_wave(),
            plico::effects::fluid_dots(),
            plico::effects::liquid_lens(),
            plico::effects::edge_light(),
            super::ART_GLASS,
        ] {
            plico_renderer::shader::ShaderEffectSource::with_backdrop(
                asset.source(),
                asset.reads_backdrop(),
            )
            .unwrap_or_else(|error| panic!("{}: {error}", asset.source_path().unwrap()));
        }
    }
}
