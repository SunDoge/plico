//! Frame-local ownership and cross-frame reuse for backdrop snapshots.
//!
//! A texture already used by this frame cannot be overwritten: a later effect
//! may still sample it. The next frame may reuse it because queue submissions
//! execute in order, including the copy/prefilter work that overwrites it.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Single,
    Array,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    width: u32,
    height: u32,
    layers: u32,
    levels: u32,
    kind: Kind,
}

impl Key {
    fn bytes(self) -> u64 {
        let mut width = self.width;
        let mut height = self.height;
        let mut pixels = 0_u64;
        for _ in 0..self.levels {
            pixels = pixels
                .saturating_add(u64::from(width) * u64::from(height) * u64::from(self.layers));
            width = (width / 2).max(1);
            height = (height / 2).max(1);
        }
        pixels.saturating_mul(4)
    }
}

pub(crate) struct Entry {
    pub texture: wgpu::Texture,
    views: Vec<Option<(u32, wgpu::TextureView)>>,
    key: Key,
    used: bool,
}

impl Entry {
    pub fn sampled_view(&mut self, layer: usize, levels: u32) -> wgpu::TextureView {
        let slot = &mut self.views[layer];
        if let Some((cached_levels, view)) = slot
            && *cached_levels == levels
        {
            return view.clone();
        }
        let view = self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: layer as u32,
            array_layer_count: Some(1),
            mip_level_count: Some(levels),
            ..Default::default()
        });
        *slot = Some((levels, view.clone()));
        view
    }
}

#[derive(Default)]
pub(crate) struct Pool {
    entries: Vec<Entry>,
    allocations: u64,
    reuses: u64,
}

impl Pool {
    pub fn begin_frame(&mut self) {
        for entry in &mut self.entries {
            entry.used = false;
        }
    }

    pub fn acquire(
        &mut self,
        device: &wgpu::Device,
        size: [u32; 2],
        layers: u32,
        levels: u32,
        kind: Kind,
    ) -> &mut Entry {
        let key = Key {
            width: size[0],
            height: size[1],
            layers,
            levels,
            kind,
        };
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| !entry.used && entry.key == key)
        {
            let entry = &mut self.entries[index];
            entry.used = true;
            self.reuses += 1;
            return entry;
        }

        let entry = Entry {
            texture: Self::allocate(device, key),
            views: vec![None; layers as usize],
            key,
            used: true,
        };
        self.allocations += 1;
        let index = if let Some(index) = self.entries.iter().position(|entry| !entry.used) {
            self.entries[index] = entry;
            index
        } else {
            self.entries.push(entry);
            self.entries.len() - 1
        };
        &mut self.entries[index]
    }

    fn allocate(device: &wgpu::Device, key: Key) -> wgpu::Texture {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | match key.kind {
                Kind::Single
                    if key.levels > 1 && crate::mipmap::MipGenerator::supported(device) =>
                {
                    wgpu::TextureUsages::STORAGE_BINDING
                }
                Kind::Single => wgpu::TextureUsages::RENDER_ATTACHMENT,
                Kind::Array => wgpu::TextureUsages::STORAGE_BINDING,
            };
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(match key.kind {
                Kind::Single => "Plico pooled backdrop snapshot",
                Kind::Array => "Plico pooled backdrop snapshot array",
            }),
            size: wgpu::Extent3d {
                width: key.width,
                height: key.height,
                depth_or_array_layers: key.layers,
            },
            mip_level_count: key.levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            #[cfg(not(plico_wgpu_30))]
            texture_binding_view_dimension: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage,
            view_formats: &[],
        })
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn stats(&self) -> (usize, u64, u64, u64) {
        (
            self.entries.len(),
            self.entries.iter().map(|entry| entry.key.bytes()).sum(),
            self.allocations,
            self.reuses,
        )
    }
}
