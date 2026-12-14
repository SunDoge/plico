use crate::{
    Error, Result, number,
    property::{Property, Transform},
};
use kurbo::{Affine, BezPath, Ellipse, Point, Rect, Shape, Stroke, Vec2};
use peniko::{Color, Fill};
use plico_renderer::Scene;
use serde_json::Value;

pub(crate) struct Group {
    transform: Transform,
    items: Vec<Item>,
}

enum Item {
    Group(Box<Group>),
    Path(BezPath),
    Primitive {
        center: Property,
        size: Property,
        radius: Option<Property>,
    },
    Paint {
        color: Property,
        opacity: Property,
        width: Option<Property>,
        rule: Fill,
    },
}

fn path(v: &Value) -> Result<BezPath> {
    let points = v["v"].as_array().ok_or(Error::Unsupported)?;
    if points.is_empty() {
        return Err(Error::Invalid);
    }
    let point = |p: &Value| -> Result<Vec2> { Ok(Vec2::new(number(&p[0])?, number(&p[1])?)) };
    let mut path = BezPath::new();
    let mut prev = point(&points[0])?.to_point();
    path.move_to(prev);
    let closed = v["c"].as_bool().unwrap_or(false);
    for j in 1..points.len() + usize::from(closed) {
        let i = j % points.len();
        let next = point(&points[i])?.to_point();
        path.curve_to(
            prev + point(&v["o"][j - 1])?,
            next + point(&v["i"][i])?,
            next,
        );
        prev = next;
    }
    if closed {
        path.close_path();
    }
    Ok(path)
}

impl Group {
    pub fn read(data: &Value) -> Result<Self> {
        let mut transform = Transform::read(&Value::Null)?;
        let mut items = vec![];
        let mut work = 0usize;
        let mut vertices = 0usize;
        for shape in data.as_array().ok_or(Error::Invalid)? {
            if shape["hd"] == true {
                continue;
            }
            let item = match shape["ty"].as_str() {
                Some("tr") => {
                    transform = Transform::read(shape)?;
                    continue;
                }
                Some("gr") => Item::Group(Box::new(Self::read(&shape["it"])?)),
                Some("sh") => {
                    let p = path(&shape["ks"]["k"])?;
                    vertices += p.elements().len();
                    Item::Path(p)
                }
                Some(kind @ ("el" | "rc")) => {
                    vertices += 16;
                    Item::Primitive {
                        center: Property::read(&shape["p"], 0.)?,
                        size: Property::read(&shape["s"], 0.)?,
                        radius: (kind == "rc")
                            .then(|| Property::read(&shape["r"], 0.))
                            .transpose()?,
                    }
                }
                Some(kind @ ("fl" | "st")) => {
                    if shape.get("d").is_some_and(Value::is_array) {
                        return Err(Error::Unsupported);
                    }
                    work += items.len() + vertices;
                    if work > 100_000 {
                        return Err(Error::Limit);
                    }
                    Item::Paint {
                        color: Property::read(&shape["c"], 0.)?,
                        opacity: Property::read(&shape["o"], 100.)?,
                        width: (kind == "st")
                            .then(|| Property::read(&shape["w"], 1.))
                            .transpose()?,
                        rule: if shape["r"] == 2 {
                            Fill::EvenOdd
                        } else {
                            Fill::NonZero
                        },
                    }
                }
                _ => return Err(Error::Unsupported),
            };
            items.push(item);
        }
        Ok(Self { transform, items })
    }

    pub fn draw(&self, scene: &mut Scene, parent: Affine, frame: f64, alpha: f64) {
        let m = parent * self.transform.at(frame);
        let alpha = alpha * self.transform.alpha(frame);
        if alpha <= 0. || !m.is_finite() {
            return;
        }
        for (i, item) in self.items.iter().enumerate().rev() {
            match item {
                Item::Group(g) => g.draw(scene, m, frame, alpha),
                Item::Paint {
                    color,
                    opacity,
                    width,
                    rule,
                } => {
                    let [r, g, b, a] = color.at(frame);
                    let byte = |x: f64| (x.clamp(0., 1.) * 255.).round() as u8;
                    let color = Color::from_rgba8(
                        byte(r),
                        byte(g),
                        byte(b),
                        byte(a * alpha * opacity.at(frame)[0] / 100.),
                    );
                    let mut p = BezPath::new();
                    for it in &self.items[..i] {
                        match it {
                            Item::Path(shape) => p.extend(shape.iter()),
                            Item::Primitive {
                                center,
                                size,
                                radius,
                            } => {
                                let [x, y, ..] = center.at(frame);
                                let [w, h, ..] = size.at(frame);
                                if !(0.0..=1e6).contains(&w) || !(0.0..=1e6).contains(&h) {
                                    continue;
                                }
                                let c = Point::new(x, y);
                                if let Some(radius) = radius {
                                    let rect = Rect::from_center_size(c, (w, h))
                                        .to_rounded_rect(radius.at(frame)[0].max(0.));
                                    p.extend(rect.path_elements(0.1));
                                } else {
                                    p.extend(
                                        Ellipse::new(c, (w / 2., h / 2.), 0.).path_elements(0.1),
                                    );
                                }
                            }
                            _ => {}
                        }
                    }
                    if p.is_empty() {
                        continue;
                    }
                    // Bake rotations and anisotropic scale into geometry. Plico's
                    // compositor accepts only translation and uniform scaling.
                    if let Some(width) = width {
                        let w = width.at(frame)[0];
                        if !(0. < w && w <= 1e5) {
                            continue;
                        }
                        p = kurbo::stroke(p.iter(), &Stroke::new(w), &Default::default(), 0.1);
                    }
                    p.apply_affine(m);
                    if p.is_finite() {
                        scene.fill(*rule, Affine::IDENTITY, color, None, &p);
                    }
                }
                _ => {}
            }
        }
    }
}
