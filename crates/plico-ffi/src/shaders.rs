use plico_core::ShaderParams;
use plico_renderer::ShaderEffectSource;
use serde::{Deserialize, Deserializer, de};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

enum Mode {
    Effect,
    Backdrop,
    Module,
}

pub(crate) struct Program {
    pub(crate) source: Box<str>,
    mode: Mode,
}

impl Program {
    pub(crate) fn params(&self) -> ShaderParams {
        ShaderParams {
            module: matches!(self.mode, Mode::Module),
            reads_backdrop: matches!(self.mode, Mode::Backdrop),
            ..Default::default()
        }
    }
}

#[derive(Default)]
struct Registry {
    last: isize,
    programs: HashMap<usize, Arc<Program>>,
}

fn registry() -> &'static Mutex<Registry> {
    static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();
    REGISTRY.get_or_init(Mutex::default)
}

pub(crate) fn resolve<'de, D: Deserializer<'de>>(input: D) -> Result<Arc<Program>, D::Error> {
    let id = usize::deserialize(input)?;
    registry()
        .lock()
        .map_err(|_| de::Error::custom("shader registry unavailable"))?
        .programs
        .get(&id)
        .cloned()
        .ok_or_else(|| de::Error::custom("unknown shader handle"))
}

fn register(source: &str, mode: usize) -> isize {
    let (mode, validated) = match mode {
        0 => (
            Mode::Effect,
            ShaderEffectSource::with_backdrop(source, false),
        ),
        1 => (
            Mode::Backdrop,
            ShaderEffectSource::with_backdrop(source, true),
        ),
        2 => (Mode::Module, ShaderEffectSource::new_module(source)),
        _ => return -1,
    };
    if validated.is_err() {
        return -1;
    }
    let mut registry = registry().lock().expect("shader registry poisoned");
    let Some(id) = registry.last.checked_add(1) else {
        return -2;
    };
    registry.programs.insert(
        id as usize,
        Arc::new(Program {
            source: source.into(),
            mode,
        }),
    );
    registry.last = id;
    id
}

/// Register UTF-8 WGSL and return a positive program handle.
///
/// # Safety
/// The input must be readable for `len` bytes throughout this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plico_register_wgsl(data: *const u8, len: usize, mode: usize) -> isize {
    std::panic::catch_unwind(|| {
        unsafe { super::input_bytes(data, len) }
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .map_or(-1, |source| register(source, mode))
    })
    .unwrap_or(-3)
}

/// Retire a handle. Previously decoded views retain their program.
#[unsafe(no_mangle)]
pub extern "C" fn plico_release_wgsl(shader: usize) -> isize {
    std::panic::catch_unwind(|| {
        let program = registry()
            .lock()
            .expect("shader registry poisoned")
            .programs
            .remove(&shader);
        if program.is_some() { 0 } else { -2 }
    })
    .unwrap_or(-3)
}
