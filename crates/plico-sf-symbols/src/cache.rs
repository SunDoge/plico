use super::Options;
use lru::LruCache;
use plico::Bitmap;
use std::num::NonZeroUsize;
use std::sync::Arc;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Shape {
    pub name: Arc<str>,
    pub px: u32,
    pub options: Options,
}
pub(super) enum Failure {
    Missing,
    Unavailable,
}

pub(super) struct Cache {
    shapes: LruCache<Shape, Vec<u8>>,
    tints: LruCache<(Shape, [u8; 4]), Bitmap>,
    missing: LruCache<Arc<str>, ()>,
}

impl Cache {
    pub fn new(shapes: NonZeroUsize, tints: NonZeroUsize) -> Self {
        Self {
            shapes: LruCache::new(shapes),
            tints: LruCache::new(tints),
            missing: LruCache::new(shapes),
        }
    }

    pub fn get(
        &mut self,
        name: &str,
        px: u32,
        color: [u8; 4],
        options: Options,
        rasterize: impl FnOnce(&Shape) -> Result<Vec<u8>, Failure>,
    ) -> Option<Bitmap> {
        if self.missing.get(name).is_some() {
            return None;
        }
        let px = px.clamp(8, 512);
        let shape = Shape {
            name: name.into(),
            px,
            options,
        };
        let tint = (shape.clone(), color);
        if let Some(bitmap) = self.tints.get(&tint) {
            return Some(bitmap.clone());
        }
        if !self.shapes.contains(&shape) {
            match rasterize(&shape) {
                Ok(mask) => {
                    self.shapes.put(shape.clone(), mask);
                }
                Err(Failure::Missing) => {
                    self.missing.put(shape.name, ());
                    return None;
                }
                Err(Failure::Unavailable) => return None,
            }
        }
        let [r, g, b, a] = color;
        let pixels = self
            .shapes
            .get(&shape)?
            .iter()
            .flat_map(|coverage| [r, g, b, (u16::from(*coverage) * u16::from(a) / 255) as u8])
            .collect();
        let bitmap = Bitmap::from_rgba(px, px, pixels).ok()?;
        self.tints.put(tint, bitmap.clone());
        Some(bitmap)
    }
}
