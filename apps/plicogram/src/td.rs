//! Minimal binding to TDLib's public tdjson C ABI.
use libloading::Library;
use serde_json::Value;
use snafu::{ResultExt, Snafu};
use std::{
    ffi::{CStr, CString, c_char, c_double, c_int},
    path::{Path, PathBuf},
};

type Create = unsafe extern "C" fn() -> c_int;
type Send = unsafe extern "C" fn(c_int, *const c_char);
type Execute = unsafe extern "C" fn(*const c_char) -> *const c_char;
type Receive = unsafe extern "C" fn(c_double) -> *const c_char;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Could not load {}: {source}", path.display()))]
    Load {
        path: PathBuf,
        source: libloading::Error,
    },
    #[snafu(display("TDLib does not expose {name}: {source}"))]
    Symbol {
        name: &'static str,
        source: libloading::Error,
    },
    #[snafu(display("TDLib returned an invalid JSON update: {source}"))]
    Decode { source: serde_json::Error },
}

pub struct Client {
    id: c_int,
    send: Send,
    receive: Receive,
}

impl Client {
    pub fn new(path: Option<&Path>) -> Result<Self, Error> {
        let name = if cfg!(target_os = "windows") {
            "tdjson.dll"
        } else if cfg!(target_os = "macos") {
            "libtdjson.dylib"
        } else {
            "libtdjson.so"
        };
        let path = path.map(Path::to_owned).unwrap_or_else(|| {
            let sibling = std::env::current_exe()
                .ok()
                .map(|exe| exe.with_file_name(name));
            sibling
                .filter(|path| path.is_file() || cfg!(target_os = "windows"))
                .unwrap_or_else(|| PathBuf::from(name))
        });
        // SAFETY: This is a user-selected TDLib binary or an installed system library.
        // Symbol signatures are taken from td/telegram/td_json_client.h.
        unsafe {
            let library = Library::new(&path).context(LoadSnafu { path })?;
            let create = *library
                .get::<Create>(b"td_create_client_id\0")
                .context(SymbolSnafu {
                    name: "td_create_client_id",
                })?;
            let send = *library
                .get::<Send>(b"td_send\0")
                .context(SymbolSnafu { name: "td_send" })?;
            let receive = *library
                .get::<Receive>(b"td_receive\0")
                .context(SymbolSnafu { name: "td_receive" })?;
            let execute = *library
                .get::<Execute>(b"td_execute\0")
                .context(SymbolSnafu { name: "td_execute" })?;
            execute(c"{\"@type\":\"setLogVerbosityLevel\",\"new_verbosity_level\":1}".as_ptr());
            let id = create();
            // TDLib owns global background threads. Keep the code loaded for the
            // process lifetime even after a client finishes closing.
            std::mem::forget(library);
            Ok(Self { id, send, receive })
        }
    }

    pub fn send(&self, value: Value) {
        // JSON escapes all embedded NUL bytes.
        let value = CString::new(value.to_string()).expect("JSON never contains raw NUL");
        // SAFETY: TDLib consumes this C string before returning.
        unsafe { (self.send)(self.id, value.as_ptr()) };
    }

    pub fn receive(&mut self) -> Result<Option<Value>, Error> {
        // SAFETY: Only the service thread calls receive. TDLib keeps the pointer
        // alive until the next receive call on this thread, and we parse it now.
        let value = unsafe { (self.receive)(0.10) };
        if value.is_null() {
            return Ok(None);
        }
        let value = unsafe { CStr::from_ptr(value) };
        let value: Value = serde_json::from_slice(value.to_bytes()).context(DecodeSnafu)?;
        Ok((value["@client_id"].as_i64() == Some(i64::from(self.id))).then_some(value))
    }
}
