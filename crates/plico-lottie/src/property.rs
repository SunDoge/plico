use crate::{Error, Result, number};
use serde_json::Value;

#[derive(Clone, Copy)]
struct Key {
    time: f64,
    value: [f64; 4],
    end: Option<[f64; 4]>,
    hold: bool,
    curve: [f64; 4],
}

pub(crate) struct Property {
    initial: [f64; 4],
    keys: Vec<Key>,
}

fn values(v: &Value) -> Result<[f64; 4]> {
    let mut result = [0., 0., 0., 1.];
    if let Some(a) = v.as_array() {
        if a.is_empty() || a.len() > 4 {
            return Err(Error::Invalid);
        }
        for (slot, item) in result.iter_mut().zip(a) {
            *slot = number(item)?;
        }
    } else {
        result[0] = number(v)?;
    }
    Ok(result)
}

fn control(v: &Value, default: f64) -> Result<f64> {
    if v.is_null() {
        return Ok(default);
    }
    number(v.get(0).unwrap_or(v))
}

impl Property {
    pub fn read(v: &Value, default: f64) -> Result<Self> {
        if v.is_null() {
            return Ok(Self {
                initial: [default; 4],
                keys: vec![],
            });
        }
        if v.get("x").is_some() || v["s"] == true {
            return Err(Error::Unsupported);
        }
        let data = v.get("k").unwrap_or(v);
        if data[0].get("t").is_none() {
            return Ok(Self {
                initial: values(data)?,
                keys: vec![],
            });
        }
        let mut keys: Vec<Key> = Vec::new();
        for k in data.as_array().ok_or(Error::Invalid)? {
            let time = number(&k["t"])?;
            if let Some(last) = keys.last()
                && time <= last.time
            {
                return Err(Error::Invalid);
            }
            if k.get("to").is_some() || k.get("ti").is_some() {
                return Err(Error::Unsupported);
            }
            let value = if let Some(s) = k.get("s") {
                values(s)?
            } else {
                let prior = keys.last().ok_or(Error::Invalid)?;
                prior.end.unwrap_or(prior.value)
            };
            keys.push(Key {
                time,
                value,
                end: k.get("e").map(values).transpose()?,
                hold: k["h"] == 1,
                curve: [
                    control(&k["o"]["x"], 0.)?,
                    control(&k["o"]["y"], 0.)?,
                    control(&k["i"]["x"], 1.)?,
                    control(&k["i"]["y"], 1.)?,
                ],
            });
        }
        Ok(Self {
            initial: keys[0].value,
            keys,
        })
    }

    pub fn at(&self, frame: f64) -> [f64; 4] {
        let i = self.keys.partition_point(|k| k.time <= frame);
        if i == 0 {
            return self.initial;
        }
        let a = &self.keys[i - 1];
        if a.hold || i == self.keys.len() {
            return a.value;
        }
        let b = &self.keys[i];
        let end = a.end.unwrap_or(b.value);
        let progress = ease((frame - a.time) / (b.time - a.time), a.curve);
        std::array::from_fn(|j| a.value[j] + progress * (end[j] - a.value[j]))
    }
}

fn ease(x: f64, [x1, y1, x2, y2]: [f64; 4]) -> f64 {
    if x == 0. || (x1 == y1 && x2 == y2) {
        return x;
    }
    let cubic = |t: f64, a: f64, b: f64| 3. * t * (1. - t) * ((1. - t) * a + t * b) + t * t * t;
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..20 {
        let t = (lo + hi) * 0.5;
        if cubic(t, x1, x2) < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    cubic((lo + hi) * 0.5, y1, y2)
}

pub(crate) struct Transform {
    anchor: Property,
    position: Property,
    scale: Property,
    rotation: Property,
    opacity: Property,
}
impl Transform {
    pub fn read(v: &Value) -> Result<Self> {
        if v["sk"]["k"].as_f64().is_some_and(|x| x != 0.) || v["sk"]["a"] == 1 {
            return Err(Error::Unsupported);
        }
        Ok(Self {
            anchor: Property::read(&v["a"], 0.)?,
            position: Property::read(&v["p"], 0.)?,
            scale: Property::read(&v["s"], 100.)?,
            rotation: Property::read(&v["r"], 0.)?,
            opacity: Property::read(&v["o"], 100.)?,
        })
    }
    pub fn at(&self, frame: f64) -> kurbo::Affine {
        use kurbo::Affine;
        let a = self.anchor.at(frame);
        let p = self.position.at(frame);
        let s = self.scale.at(frame);
        Affine::translate((p[0], p[1]))
            * Affine::rotate(self.rotation.at(frame)[0].to_radians())
            * Affine::scale_non_uniform(s[0] * 0.01, s[1] * 0.01)
            * Affine::translate((-a[0], -a[1]))
    }
    pub fn alpha(&self, frame: f64) -> f64 {
        (self.opacity.at(frame)[0] * 0.01).clamp(0., 1.)
    }
}
