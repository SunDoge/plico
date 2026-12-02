//! Resolve the optional Windows Media Feature Pack when a system export starts.
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use std::{ffi::c_void, path::Path, ptr::null_mut, sync::OnceLock};
use windows::{
    Win32::{Foundation::ERROR_MOD_NOT_FOUND, Media::MediaFoundation::*},
    core::{HRESULT, HSTRING, Interface, Result},
};

type Raw = *mut c_void;
type Out = *mut Raw;
type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type Create = unsafe extern "system" fn(Out) -> HRESULT;
struct Api {
    startup: Startup,
    shutdown: Shutdown,
    attributes: unsafe extern "system" fn(Out, u32) -> HRESULT,
    media: Create,
    sample: Create,
    buffer: unsafe extern "system" fn(u32, Out) -> HRESULT,
    sink: unsafe extern "system" fn(*const u16, Raw, Raw, Out) -> HRESULT,
    source: unsafe extern "system" fn(*const u16, Raw, Out) -> HRESULT,
    _platform: Library,
    _readwrite: Library,
}
impl Api {
    fn load() -> std::result::Result<Self, libloading::Error> {
        // System32 excludes application/current directories from the DLL search.
        unsafe {
            let platform = Library::load_with_flags("mfplat.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            let readwrite =
                Library::load_with_flags("mfreadwrite.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?;
            Ok(Self {
                startup: *platform.get(b"MFStartup")?,
                shutdown: *platform.get(b"MFShutdown")?,
                attributes: *platform.get(b"MFCreateAttributes")?,
                media: *platform.get(b"MFCreateMediaType")?,
                sample: *platform.get(b"MFCreateSample")?,
                buffer: *platform.get(b"MFCreateMemoryBuffer")?,
                sink: *readwrite.get(b"MFCreateSinkWriterFromURL")?,
                source: *readwrite.get(b"MFCreateSourceReaderFromURL")?,
                _platform: platform,
                _readwrite: readwrite,
            })
        }
    }
}
fn api() -> Result<&'static Api> {
    static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();
    API.get_or_init(|| Api::load().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| windows::core::Error::new(ERROR_MOD_NOT_FOUND.to_hresult(), e))
}
/// Every creator returns a single owned COM reference using the requested ABI.
unsafe fn make<T: Interface>(create: impl FnOnce(Out) -> HRESULT) -> Result<T> {
    let mut raw = null_mut();
    create(&mut raw).ok()?;
    if raw.is_null() {
        return Err(windows::core::Error::from(
            windows::Win32::Foundation::E_POINTER,
        ));
    }
    Ok(unsafe { T::from_raw(raw) })
}
pub(super) fn startup() -> Result<()> {
    unsafe { (api()?.startup)(MF_VERSION, MFSTARTUP_FULL).ok() }
}
pub(super) fn shutdown() -> Result<()> {
    unsafe { (api()?.shutdown)().ok() }
}
pub(super) fn attributes() -> Result<IMFAttributes> {
    let api = api()?;
    unsafe { make(|p| (api.attributes)(p, 2)) }
}
pub(super) fn media() -> Result<IMFMediaType> {
    let api = api()?;
    unsafe { make(|p| (api.media)(p)) }
}
pub(super) fn sample() -> Result<IMFSample> {
    let api = api()?;
    unsafe { make(|p| (api.sample)(p)) }
}
pub(super) fn buffer(len: u32) -> Result<IMFMediaBuffer> {
    let api = api()?;
    unsafe { make(|p| (api.buffer)(len, p)) }
}
pub(super) fn sink(path: &Path, attrs: &IMFAttributes) -> Result<IMFSinkWriter> {
    let path = HSTRING::from(path.as_os_str());
    let api = api()?;
    unsafe { make(|p| (api.sink)(path.as_ptr(), null_mut(), attrs.as_raw(), p)) }
}
pub(super) fn source(path: &Path) -> Result<IMFSourceReader> {
    let path = HSTRING::from(path.as_os_str());
    let api = api()?;
    unsafe { make(|p| (api.source)(path.as_ptr(), null_mut(), p)) }
}
