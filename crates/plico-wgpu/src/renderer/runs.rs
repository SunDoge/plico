use super::{
    Instance, InstanceScissor, JOIN_AREA, PipelineClass, RunFlush, RunMask, RunTexture,
    SpecialBlend, pipeline_class, run_area,
};

pub(super) struct OrderedRun {
    pub(super) draw: RunFlush,
    pub(super) backdrop: Option<usize>,
    small: bool,
}

impl OrderedRun {
    // MyGO joinLast: small adjacent runs can share a call when
    // their bindings and blend state agree. Use the general
    // pipeline for mixed classes and keep specialized pipelines
    // for large runs, where the fragment cost matters.
    /// Preserve painter order across both root passes and layer atlas tiles.
    /// A backdrop is a hard boundary. Never plan past it before yielding it.
    pub(super) fn batches<'a>(
        instances: &'a [Instance],
        scissors: &'a [InstanceScissor],
        range: std::ops::Range<usize>,
        force_general: bool,
    ) -> impl Iterator<Item = Self> + 'a {
        let mut first = range.start;
        let mut next_run = move || {
            if first >= range.end {
                return None;
            }
            let run = Self::plan(instances, scissors, first, range.end, force_general);
            first = run.draw.end;
            Some(run)
        };
        let mut pending = None;
        std::iter::from_fn(move || {
            let mut run = match pending.take() {
                Some(run) => run,
                None => next_run()?,
            };
            if run.backdrop.is_none() {
                while let Some(next) = next_run() {
                    if !run.try_join(&next) {
                        pending = Some(next);
                        break;
                    }
                }
            }
            Some(run)
        })
    }

    fn plan(
        instances: &[Instance],
        scissors: &[InstanceScissor],
        start: usize,
        stop: usize,
        force_general: bool,
    ) -> Self {
        let instance = &instances[start];
        let scissor = scissors[start].for_run();
        let texture = RunTexture::for_instance(instance);
        let mask = RunMask::of(instance);
        let vertex_count = instance.vertex_count();
        let blend = instance.blend();
        // A backdrop marker samples the current target and must stand alone.
        let backdrop = instance.backdrop_slot();
        let class = if backdrop.is_some() {
            PipelineClass::General
        } else {
            pipeline_class(instance, force_general)
        };
        let mut end = start + 1;
        while backdrop.is_none() && end < stop {
            let other = &instances[end];
            if other.backdrop_slot().is_some()
                || RunTexture::for_instance(other) != texture
                || other.vertex_count() != vertex_count
                || other.blend() != blend
                || RunMask::of(other) != mask
                || pipeline_class(other, force_general) != class
                || scissors[end].for_run() != scissor
            {
                break;
            }
            end += 1;
        }
        Self {
            draw: RunFlush {
                start,
                end,
                class,
                blend,
                texture,
                mask,
                scissor,
                vertex_count,
            },
            backdrop,
            small: backdrop.is_none() && run_area(instances, start, end) <= JOIN_AREA,
        }
    }

    fn try_join(&mut self, next: &Self) -> bool {
        let previous = &mut self.draw;
        let next_draw = &next.draw;
        // MyGO joinLast keeps large runs specialized and only merges short
        // adjacent runs with compatible textures, clipping and blend state.
        if self.small
            && next.small
            && previous.mask == next_draw.mask
            && previous.scissor == next_draw.scissor
            && previous.vertex_count == next_draw.vertex_count
            && previous.blend == next_draw.blend
            && previous.blend != Some(SpecialBlend::Plus)
            && let Some(texture) = previous.texture.join(next_draw.texture)
        {
            previous.end = next_draw.end;
            previous.texture = texture;
            if previous.class != next_draw.class {
                use PipelineClass::{Glyph, Plain, PlainGlyph};
                previous.class = match (previous.class, next_draw.class) {
                    (Plain | Glyph | PlainGlyph, Plain | Glyph | PlainGlyph) => PlainGlyph,
                    _ => PipelineClass::General,
                };
            }
            true
        } else {
            false
        }
    }
}
