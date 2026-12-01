use crate::{Error, Permission, Status};

fn capability(permission: Permission) -> Result<(&'static str, &'static str), Error> {
    match permission {
        Permission::Microphone => Ok(("microphone", "ms-settings:privacy-microphone")),
        Permission::Camera => Ok(("webcam", "ms-settings:privacy-webcam")),
        _ => Err(Error::Unsupported),
    }
}

fn consent(values: &[Option<String>]) -> Status {
    if values
        .iter()
        .flatten()
        .any(|value| value.eq_ignore_ascii_case("deny"))
    {
        Status::Denied
    } else {
        Status::Granted
    }
}

#[cfg(windows)]
pub(super) mod native {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
    };
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn registry_value(root: HKEY, path: &str) -> Option<String> {
        let name = wide("Value");
        let key = wide(path);
        let mut buffer = [0_u16; 16];
        let mut bytes = std::mem::size_of_val(&buffer) as u32;
        // ConsentStore values are small REG_SZ strings ("Allow" / "Deny").
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        (status == 0).then(|| {
            String::from_utf16_lossy(
                &buffer[..buffer.iter().position(|v| *v == 0).unwrap_or(buffer.len())],
            )
        })
    }

    pub(crate) fn check(p: Permission) -> Result<Status, Error> {
        let (cap, _) = capability(p)?;
        let path = format!(
            r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{cap}"
        );
        Ok(consent(&[
            registry_value(HKEY_LOCAL_MACHINE, &path),
            registry_value(HKEY_CURRENT_USER, &path),
            registry_value(HKEY_CURRENT_USER, &format!(r"{path}\NonPackaged")),
        ]))
    }
    pub(crate) fn request(p: Permission, _: &crate::Cancellation) -> Result<Status, Error> {
        check(p)
    }
    pub(crate) fn open_settings(p: Permission) -> Result<(), Error> {
        let (_, uri) = capability(p)?;
        let result = unsafe {
            ShellExecuteW(
                null_mut(),
                wide("open").as_ptr(),
                wide(uri).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if result <= 32 {
            Err(Error::Settings { code: result })
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_disabled_switch_denies_the_capability() {
        assert_eq!(
            capability(Permission::Camera).unwrap(),
            ("webcam", "ms-settings:privacy-webcam")
        );
        assert!(capability(Permission::ScreenRecording).is_err());
        assert_eq!(
            consent(&[None, Some("Allow".into()), None]),
            Status::Granted
        );
        for i in 0..3 {
            let mut values = [None, None, None];
            values[i] = Some("dENY".into());
            assert_eq!(consent(&values), Status::Denied);
        }
    }
}
