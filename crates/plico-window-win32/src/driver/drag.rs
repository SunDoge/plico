//! Windows Shell file drops and OLE drag sources. Format reference:
//! MyGO internal/windows/surface_{drag,drop}.go at 492277acc.
use super::*;
use plico_renderer::{
    DropAction, DropData, DropFormat, NativeDragEvent as Drag, NativeDragOffer,
    NativeDragOutcome as Outcome, NativeDragRequest, NativeDrop, transfer,
};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use windows::Win32::{
    Foundation::HWND as WinHandle,
    System::{Com::*, Memory::*, Ole::*},
    UI::Shell::{DROPFILES, SHCreateDataObject, SHDoDragDrop},
};
use windows_sys::Win32::UI::Shell::{DragFinish, DragQueryFileW, DragQueryPoint, HDROP};

pub(super) fn receive(hwnd: HWND, i: &Inbox, drop: HDROP) {
    let mut pos = POINT::default();
    // SAFETY: WM_DROPFILES transfers ownership until DragFinish. Copy the
    // paths here, then let the host accept or reject them during its tick.
    unsafe {
        let scale = GetDpiForWindow(hwnd).max(1) as f64 / 96.;
        let position = (DragQueryPoint(drop, &mut pos) != 0)
            .then_some([pos.x as f64 / scale, pos.y as f64 / scale]);
        let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
        let mut paths = Vec::new();
        for index in 0..count {
            let len = DragQueryFileW(drop, index, null_mut(), 0);
            if len == 0 || len > 32768 {
                break;
            }
            let mut path = vec![0u16; len as usize + 1];
            if DragQueryFileW(drop, index, path.as_mut_ptr(), len + 1) != len {
                break;
            }
            paths.push(std::ffi::OsString::from_wide(&path[..len as usize]));
        }
        DragFinish(drop);
        if paths.is_empty() || paths.len() != count as usize {
            return;
        }
        let Ok(urls) = transfer::Data::from_paths(paths).and_then(|data| data.urls()) else {
            return;
        };
        let id = i.last_drop.get().wrapping_add(1);
        i.last_drop.set(id);
        i.push(UiEvent::NativeDrag(Drag::RequestDrop(NativeDragOffer {
            id,
            position,
            formats: vec![DropFormat::UriList],
            proposed_action: Some(DropAction::Copy),
        })));
        i.push(UiEvent::NativeDrag(Drag::Drop {
            id,
            drop: Some(NativeDrop {
                data: vec![DropData::Uris(urls.into())],
                action: Some(DropAction::Copy),
            }),
        }));
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: paired with successful OleInitialize on this thread.
        unsafe { OleUninitialize() }
    }
}

fn put(object: &IDataObject, format: CLIPBOARD_FORMAT, bytes: &[u8]) -> windows::core::Result<()> {
    let ty = TYMED_HGLOBAL.0 as u32;
    let descriptor = FORMATETC {
        cfFormat: format.0,
        dwAspect: DVASPECT_CONTENT.0 as u32,
        lindex: -1,
        tymed: ty,
        ..Default::default()
    };
    // SAFETY: the movable allocation is unlocked before SetData. Ownership
    // transfers on success only. ReleaseStgMedium covers both error paths.
    unsafe {
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
        let mut medium = STGMEDIUM {
            tymed: ty,
            u: STGMEDIUM_0 { hGlobal: mem },
            ..Default::default()
        };
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            let err = windows::core::Error::from_thread();
            ReleaseStgMedium(&mut medium);
            return Err(err);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast(), bytes.len());
        let _ = GlobalUnlock(mem);
        let result = object.SetData(&descriptor, &medium, true);
        if result.is_err() {
            ReleaseStgMedium(&mut medium);
        }
        result
    }
}

fn payload(data: &transfer::Data) -> windows::core::Result<IDataObject> {
    // SAFETY: shell-owned data object, populated before it is handed to OLE.
    let object: IDataObject = unsafe { SHCreateDataObject(None, None, None)? };
    let mut supplied = false;
    if let Ok(files) = data.files()
        && !files.is_empty()
    {
        // DROPFILES with fWide=TRUE followed by a double-NUL terminated list.
        let mut bytes = vec![0u8; size_of::<DROPFILES>()];
        bytes[..4].copy_from_slice(&(size_of::<DROPFILES>() as u32).to_le_bytes());
        bytes[std::mem::offset_of!(DROPFILES, fWide)] = 1;
        for file in files {
            bytes.extend(
                file.as_os_str()
                    .encode_wide()
                    .chain([0])
                    .flat_map(u16::to_le_bytes),
            );
        }
        bytes.extend([0, 0]);
        put(&object, CF_HDROP, &bytes)?;
        supplied = true;
    }
    if let Ok(text) = data.read(transfer::TEXT) {
        let bytes: Vec<_> = String::from_utf8_lossy(&text)
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        put(&object, CF_UNICODETEXT, &bytes)?;
        supplied = true;
    }
    if !supplied {
        return Err(windows::Win32::Foundation::DV_E_FORMATETC.into());
    }
    Ok(object)
}

pub(super) fn start(hwnd: HWND, req: &NativeDragRequest) -> Outcome {
    let run = || -> windows::core::Result<DROPEFFECT> {
        // SAFETY: synchronous drag on the UI thread without borrowing the
        // callback queue. The Shell supplies the default mouse drag source.
        unsafe {
            OleInitialize(None)?;
            let _apartment = Apartment;
            let object = payload(&req.data)?;
            let mut allowed = DROPEFFECT_NONE;
            for action in req.actions.iter() {
                allowed |= match action {
                    DropAction::Copy => DROPEFFECT_COPY,
                    DropAction::Move => DROPEFFECT_MOVE,
                    DropAction::Link => DROPEFFECT_LINK,
                };
            }
            windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            SHDoDragDrop(Some(WinHandle(hwnd)), &object, None, allowed)
        }
    };
    match run() {
        Ok(DROPEFFECT_COPY) => Outcome::Dropped(Some(DropAction::Copy)),
        Ok(DROPEFFECT_MOVE) => Outcome::Dropped(Some(DropAction::Move)),
        Ok(DROPEFFECT_LINK) => Outcome::Dropped(Some(DropAction::Link)),
        Ok(_) => Outcome::Canceled,
        Err(err) => Outcome::Failed(err.to_string()),
    }
}

#[test]
fn native_shell_data_object_round_trips_unicode_files() {
    // SAFETY: use an isolated STA on this test thread. The Shell copies the
    // supplied medium; DragFinish takes ownership of the GetData copy below.
    unsafe {
        OleInitialize(None).unwrap();
        let _apartment = Apartment;
        let files = [r"C:\Temp\中文 文件.txt", r"C:\Temp\b.txt"];
        let data = transfer::Data::from_paths(files).unwrap();
        let obj = payload(&data).unwrap();
        let format = FORMATETC {
            cfFormat: CF_HDROP.0,
            dwAspect: DVASPECT_CONTENT.0 as u32,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };
        let medium = obj.GetData(&format).unwrap();
        assert!(medium.pUnkForRelease.is_none());
        let inbox = Inbox::default();
        receive(
            windows_sys::Win32::UI::WindowsAndMessaging::GetDesktopWindow(),
            &inbox,
            medium.u.hGlobal.0,
        );
        let events = inbox.events.borrow();
        assert_eq!(events.0.len(), 2);
        let UiEvent::NativeDrag(Drag::RequestDrop(offer)) = &events.0[0].event else {
            panic!("missing offer")
        };
        let UiEvent::NativeDrag(Drag::Drop {
            id,
            drop: Some(drop),
        }) = &events.0[1].event
        else {
            panic!("missing paths")
        };
        assert_eq!(*id, offer.id);
        assert_eq!(drop.data, vec![DropData::Uris(data.urls().unwrap().into())]);
    }
}
