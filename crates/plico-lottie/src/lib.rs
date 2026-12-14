//! Vector subset of Lottie JSON, following MyGO plugins/lottie @ 492277acc
//! (licenses/mygo-MIT.txt). All playback time comes from the caller.
#![forbid(unsafe_code)]
mod property;
mod shapes;

use kurbo::{Affine, Rect, Shape};
use peniko::{Color, Fill};
use plico_renderer::Scene;
use property::Transform;
use serde_json::Value;
use shapes::Group;
use std::{collections::HashMap, time::Duration};

#[derive(Debug, snafu::Snafu)]
pub enum Error {
    #[snafu(display("invalid animation JSON: {source}"))]
    Json { source: serde_json::Error },
    #[snafu(display("invalid Lottie geometry, timing or reference"))]
    Invalid,
    #[snafu(display("unsupported Lottie layer, path or effect"))]
    Unsupported,
    #[snafu(display("animation exceeds complexity limits"))]
    Limit,
}
type Result<T> = std::result::Result<T, Error>;

fn number(v: &Value) -> Result<f64> {
    v.as_f64().filter(|n| n.abs() <= 1e7).ok_or(Error::Invalid)
}
fn optional(v: &Value, default: f64) -> Result<f64> {
    if v.is_null() { Ok(default) } else { number(v) }
}

enum Content {
    Null,
    Solid(Rect, Color),
    Shapes(Box<Group>),
    Composition(Vec<Layer>),
}
struct Layer {
    transform: Transform,
    content: Content,
    parent: Option<usize>,
    start: f64,
    end: f64,
    offset: f64,
    stretch: f64,
}

struct Loader<'a> {
    assets: HashMap<&'a str, &'a Value>,
    remaining: usize,
    work: usize,
}
// Charge expanded contents, including repeated references to the same asset.
fn charge(v: &Value, budget: &mut usize) -> Result<()> {
    *budget = budget.checked_sub(1).ok_or(Error::Limit)?;
    match v {
        Value::Array(values) => {
            for child in values {
                charge(child, budget)?
            }
        }
        Value::Object(values) => {
            for child in values.values() {
                charge(child, budget)?
            }
        }
        _ => {}
    }
    Ok(())
}

impl Loader<'_> {
    fn load(&mut self, data: &Value, depth: usize) -> Result<Vec<Layer>> {
        let raw = data.as_array().ok_or(Error::Invalid)?;
        if depth > 16 || raw.len() > self.remaining {
            return Err(Error::Limit);
        }
        self.remaining -= raw.len();
        let mut ids = HashMap::new();
        for (index, layer) in raw.iter().enumerate() {
            if let Some(id) = layer["ind"].as_i64()
                && ids.insert(id, index).is_some()
            {
                return Err(Error::Invalid);
            }
        }
        let mut layers = Vec::with_capacity(raw.len());
        for layer in raw {
            charge(layer, &mut self.work)?;
            if layer["ddd"] == 1
                || layer["hasMask"] == true
                || layer["tt"].as_u64().unwrap_or(0) > 0
                || layer["bm"].as_u64().unwrap_or(0) > 0
                || layer["ef"].as_array().is_some_and(|a| !a.is_empty())
                || layer.get("tm").is_some()
            {
                return Err(Error::Unsupported);
            }
            let content = if layer["hd"] == true {
                Content::Null
            } else {
                match layer["ty"].as_u64() {
                    Some(0) => {
                        let id = layer["refId"].as_str().ok_or(Error::Invalid)?;
                        let asset = *self.assets.get(id).ok_or(Error::Invalid)?;
                        Content::Composition(self.load(&asset["layers"], depth + 1)?)
                    }
                    Some(1) => {
                        let s = layer["sc"]
                            .as_str()
                            .and_then(|s| s.strip_prefix('#'))
                            .filter(|s| s.len() == 6)
                            .ok_or(Error::Invalid)?;
                        let rgb = u32::from_str_radix(s, 16).map_err(|_| Error::Invalid)?;
                        Content::Solid(
                            Rect::new(0., 0., number(&layer["sw"])?, number(&layer["sh"])?),
                            Color::from_rgb8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
                        )
                    }
                    Some(3) => Content::Null,
                    Some(4) => Content::Shapes(Box::new(Group::read(&layer["shapes"])?)),
                    _ => return Err(Error::Unsupported),
                }
            };
            let stretch = optional(&layer["sr"], 1.)?;
            if stretch == 0. {
                return Err(Error::Invalid);
            }
            layers.push(Layer {
                transform: Transform::read(&layer["ks"])?,
                content,
                parent: layer["parent"]
                    .as_i64()
                    .map(|id| ids.get(&id).copied().ok_or(Error::Invalid))
                    .transpose()?,
                start: optional(&layer["ip"], f64::NEG_INFINITY)?,
                end: optional(&layer["op"], f64::INFINITY)?,
                offset: optional(&layer["st"], 0.)?,
                stretch,
            });
        }
        for layer in &layers {
            let mut parent = layer.parent;
            for _ in 0..64 {
                let Some(i) = parent else {
                    break;
                };
                parent = layers[i].parent;
            }
            if parent.is_some() {
                return Err(Error::Invalid);
            }
        }
        Ok(layers)
    }
}

fn draw(layers: &[Layer], scene: &mut Scene, base: Affine, frame: f64, alpha: f64) {
    for layer in layers.iter().rev() {
        if frame < layer.start || frame >= layer.end || matches!(layer.content, Content::Null) {
            continue;
        }
        let mut transform = layer.transform.at(frame);
        let mut parent = layer.parent;
        while let Some(i) = parent {
            transform = layers[i].transform.at(frame) * transform;
            parent = layers[i].parent;
        }
        let m = base * transform;
        let a = alpha * layer.transform.alpha(frame);
        if !m.is_finite() || a <= 0. {
            continue;
        }
        match &layer.content {
            Content::Null => {}
            Content::Solid(rect, color) => scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                color.multiply_alpha(a as f32),
                None,
                &(m * rect.to_path(0.1)),
            ),
            Content::Shapes(group) => group.draw(scene, m, frame, a),
            Content::Composition(children) => draw(
                children,
                scene,
                m,
                (frame - layer.offset) / layer.stretch,
                a,
            ),
        }
    }
}

pub struct Animation {
    size: [f64; 2],
    rate: f64,
    first: f64,
    last: f64,
    layers: Vec<Layer>,
}

impl Animation {
    pub fn load(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 8 * 1024 * 1024 {
            return Err(Error::Limit);
        }
        let v: Value = serde_json::from_slice(bytes).map_err(|source| Error::Json { source })?;
        let size = [number(&v["w"])?, number(&v["h"])?];
        let rate = number(&v["fr"])?;
        let first = number(&v["ip"])?;
        let last = number(&v["op"])?;
        if size.iter().any(|&n| n < 1.)
            || rate <= 0.
            || last <= first
            || (last - first) / rate > 86400.
        {
            return Err(Error::Invalid);
        }
        let mut assets = HashMap::new();
        for asset in v["assets"].as_array().into_iter().flatten() {
            let id = asset["id"].as_str().ok_or(Error::Invalid)?;
            if assets.insert(id, asset).is_some() {
                return Err(Error::Invalid);
            }
        }
        let layers = Loader {
            assets,
            remaining: 4096,
            work: 500_000,
        }
        .load(&v["layers"], 0)?;
        Ok(Self {
            size,
            rate,
            first,
            last,
            layers,
        })
    }
    pub fn size(&self) -> [f64; 2] {
        self.size
    }
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64((self.last - self.first) / self.rate)
    }
    /// Draw at a deterministic elapsed time, preserving aspect ratio in the destination.
    pub fn paint(&self, scene: &mut Scene, bounds: Rect, elapsed: Duration, repeat: bool) {
        if !bounds.is_finite() || bounds.width() <= 0. || bounds.height() <= 0. {
            return;
        }
        let duration = self.duration();
        let frame = if repeat && !duration.is_zero() {
            self.first + (elapsed.as_nanos() % duration.as_nanos()) as f64 * 1e-9 * self.rate
        } else {
            self.first + elapsed.as_secs_f64() * self.rate
        };
        let frame = frame.min(self.last.next_down());
        let [w, h] = self.size;
        let scale = (bounds.width() / w).min(bounds.height() / h);
        let m = Affine::translate(bounds.center().to_vec2())
            * Affine::scale(scale)
            * Affine::translate((-w / 2., -h / 2.));
        scene.push_clip_layer(
            Affine::IDENTITY,
            &m.transform_rect_bbox(Rect::new(0., 0., w, h)),
        );
        draw(&self.layers, scene, m, frame, 1.);
        scene.pop_layer();
    }
}
