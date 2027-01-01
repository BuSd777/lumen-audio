//! Best-effort Windows 11 corners for both native windows.
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    },
};

pub(super) fn round_corners(hwnd: HWND) -> Result<(), i32> {
    let preference = DWMWCP_ROUND;
    // SAFETY: The caller supplies a live Tauri HWND. DWM copies the correctly sized
    // preference synchronously; no pointer to this stack value is retained.
    let result = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
    };
    if result < 0 { Err(result) } else { Ok(()) }
}
