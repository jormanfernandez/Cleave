use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, Win32WindowHandle, WindowHandle,
};
use std::{num::NonZeroIsize, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::HWND, System::Threading::GetCurrentThreadId, UI::WindowsAndMessaging::*,
};

struct Editor(NonZeroIsize);
impl HasWindowHandle for Editor {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // rfd only passes the non-owning HWND to IModalWindow::Show.
        Ok(unsafe { WindowHandle::borrow_raw(Win32WindowHandle::new(self.0).into()) })
    }
}
impl HasDisplayHandle for Editor {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

fn editor() -> Option<Editor> {
    let hwnd = unsafe { GetForegroundWindow() };
    let handle = NonZeroIsize::new(hwnd as isize)?;
    let mut title = [0u16; 256];
    let mut class = [0u16; 64];
    let len = unsafe { GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32) };
    let n = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) };
    let title = String::from_utf16_lossy(&title[..len as usize]);
    let class = String::from_utf16_lossy(&class[..n as usize]);
    ((class.starts_with("Chrome_WidgetWin_") || class == "CleaveEditor")
        && title.ends_with(" — Cleave"))
    .then_some(Editor(handle))
}

// Only examine the picker thread's windows, never a different app's dialogs.
// The timer runs in the native modal loop and retires on the first visible picker.
unsafe extern "system" fn raise_picker(hwnd: HWND, timer: isize) -> i32 {
    let mut class = [0u16; 32];
    let n = GetClassNameW(hwnd, class.as_mut_ptr(), 32);
    if IsWindowVisible(hwnd) == 0
        || !class[..n as usize]
            .iter()
            .copied()
            .eq("#32770".encode_utf16())
    {
        return 1;
    }
    KillTimer(null_mut(), timer as usize);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
    );
    SetForegroundWindow(hwnd);
    0
}
unsafe extern "system" fn on_timer(_: HWND, _: u32, id: usize, _: u32) {
    EnumThreadWindows(GetCurrentThreadId(), Some(raise_picker), id as isize);
}

pub fn show<T>(open: impl FnOnce(rfd::FileDialog) -> T) -> T {
    let owner = editor();
    let mut dialog = rfd::FileDialog::new();
    if let Some(owner) = &owner {
        dialog = dialog.set_parent(owner)
    }
    let id = unsafe { SetTimer(null_mut(), 0, 40, Some(on_timer)) };
    let result = open(dialog);
    if id != 0 {
        unsafe {
            KillTimer(null_mut(), id);
        }
    }
    result
}

#[cfg(all(test, feature = "native-dialog-tests"))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    static ABOVE: AtomicBool = AtomicBool::new(false);
    unsafe extern "system" fn inspect(hwnd: HWND, _: isize) -> i32 {
        let mut title = [0u16; 80];
        let n = GetWindowTextW(hwnd, title.as_mut_ptr(), 80);
        if !title[..n as usize]
            .iter()
            .copied()
            .eq("Cleave · prueba de selector".encode_utf16())
        {
            return 1;
        }
        ABOVE.store(
            IsWindowVisible(hwnd) != 0
                && (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST) != 0,
            Ordering::Relaxed,
        );
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
        0
    }
    unsafe extern "system" fn check_timer(_: HWND, _: u32, _: usize, _: u32) {
        EnumThreadWindows(GetCurrentThreadId(), Some(inspect), 0);
    }
    #[test]
    #[ignore = "Opens and automatically cancels native Windows file pickers"]
    fn native_open_and_save_are_topmost() {
        for save in [false, true] {
            ABOVE.store(false, Ordering::Relaxed);
            let check = unsafe { SetTimer(null_mut(), 0, 1100, Some(check_timer)) };
            assert_ne!(check, 0);
            let picked = show(|d| {
                let picker = d.set_title("Cleave · prueba de selector");
                if save {
                    picker.save_file()
                } else {
                    picker.pick_file()
                }
            });
            unsafe {
                KillTimer(null_mut(), check);
            }
            assert!(picked.is_none() && ABOVE.load(Ordering::Relaxed));
        }
    }
}
