//! Best-effort Windows 11 frame policy; Mini's shape belongs to its CSS capsule.
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND, DwmSetWindowAttribute,
    },
};

pub(super) fn round_corners(hwnd: HWND) -> Result<(), i32> {
    set_corners(hwnd, DWMWCP_ROUND)
}

pub(super) fn square_corners(hwnd: HWND) -> Result<(), i32> {
    set_corners(hwnd, DWMWCP_DONOTROUND)
}

fn set_corners(hwnd: HWND, preference: DWM_WINDOW_CORNER_PREFERENCE) -> Result<(), i32> {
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

pub(super) fn transparent_mini_frame(hwnd: HWND) -> Result<(), i32> {
    let preference = DWMWCP_DONOTROUND;
    let border = DWMWA_COLOR_NONE;
    // SAFETY: Both values have the ABI-prescribed size and outlive the
    // synchronous DWM calls. Older Windows versions can reject these hints.
    let (corners, color) = unsafe {
        (
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&preference as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            ),
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&border as *const u32).cast(),
                std::mem::size_of::<u32>() as u32,
            ),
        )
    };
    if corners < 0 {
        Err(corners)
    } else if color < 0 {
        Err(color)
    } else {
        Ok(())
    }
}
