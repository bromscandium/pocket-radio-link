use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow};
use windows::core::{HSTRING, PCWSTR};

pub const TITLE: &str = "Pocket Radio Link";

pub fn find() -> Option<HWND> {
    let title = HSTRING::from(TITLE);
    unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok() }
}

pub fn show() -> bool {
    let Some(hwnd) = find() else { return false };
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
    true
}

pub fn hide() {
    if let Some(hwnd) = find() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
    }
}
