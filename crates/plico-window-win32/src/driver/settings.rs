//! Query preferences on creation and on system notifications only.
//! Reference: MyGO internal/windows/system.go at 492277acc.
use super::*;
use plico_renderer::ColorScheme;
use windows_sys::{
    Win32::{
        Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        System::{Power::*, Registry::*},
        UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
    },
    w,
};

fn personalize(name: *const u16) -> Option<bool> {
    let mut value = 0u32;
    let mut size = size_of_val(&value) as u32;
    // SAFETY: both strings are static, the output is sized for one DWORD.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    (result == ERROR_SUCCESS).then_some(value != 0)
}

pub(super) fn refresh(h: HWND, m: &mut WindowMetrics) {
    m.color_scheme = personalize(w!("AppsUseLightTheme")).map(|light| {
        if light {
            ColorScheme::Light
        } else {
            ColorScheme::Dark
        }
    });
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let mut animations = 1i32;
    // SAFETY: the structures and scalar outputs match the SPI and DWM attributes.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&raw mut contrast).cast(),
            0,
        );
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animations).cast(),
            0,
        );
        m.high_contrast = contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
        m.reduced_motion = animations == 0;
        m.reduced_transparency =
            m.high_contrast || personalize(w!("EnableTransparency")) == Some(false);
        let dark = i32::from(!m.high_contrast && m.color_scheme == Some(ColorScheme::Dark));
        DwmSetWindowAttribute(
            h,
            DWMWA_USE_IMMERSIVE_DARK_MODE as _,
            (&raw const dark).cast(),
            size_of_val(&dark) as u32,
        );
    }
}

// SetThreadExecutionState is thread scoped. Keep a single request for all windows.
#[derive(Default)]
pub(super) struct DisplayIdle(usize);
impl DisplayIdle {
    pub fn update(&mut self, current: &mut bool, requested: bool) {
        if *current == requested {
            return;
        }
        *current = requested;
        if requested {
            self.0 += 1;
        } else {
            self.0 -= 1;
        }
        if self.0 == usize::from(requested) {
            // SAFETY: applied and released on the owner thread.
            unsafe {
                SetThreadExecutionState(if requested {
                    ES_CONTINUOUS | ES_DISPLAY_REQUIRED
                } else {
                    ES_CONTINUOUS
                });
            }
        }
    }
}

pub(super) struct Icon(HICON);
impl Icon {
    pub fn install(h: HWND, options: &WindowOptions) -> Option<Self> {
        let (size, pixels) = options.icon.as_ref()?.rgba()?;
        let mut bgra = pixels.to_vec();
        for p in bgra.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            let alpha = u16::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
        let mask = vec![0u8; (size.div_ceil(16) * 2 * size) as usize];
        // SAFETY: rgba validates dimensions and length. CreateIcon copies both
        // buffers, and the window borrows the resulting icon until destruction.
        unsafe {
            let icon = CreateIcon(
                null_mut(),
                size as i32,
                size as i32,
                1,
                32,
                mask.as_ptr(),
                bgra.as_ptr(),
            );
            if icon.is_null() {
                return None;
            }
            for slot in [ICON_BIG, ICON_SMALL] {
                SendMessageW(h, WM_SETICON, slot as usize, icon as isize);
            }
            Some(Self(icon))
        }
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: unique, non-shared CreateIcon result.
        unsafe {
            DestroyIcon(self.0);
        }
    }
}
