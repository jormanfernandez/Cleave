//! A Win32 owner lets the editor finish (or cancel) a manual save before WM_CLOSE.
mod browser;
pub(crate) mod canvas;
use crate::studio::DropInbox;
#[cfg(all(test, feature = "native-dialog-tests"))]
mod tests;
use anyhow::{ensure, Result};
use std::{
    cell::{Cell, RefCell},
    path::Path,
    sync::mpsc,
    thread,
};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const EXIT: u32 = WM_APP + 1;
thread_local! {
    static VIEW: RefCell<Option<ICoreWebView2Controller>> = const { RefCell::new(None) };
    static READY: Cell<bool> = const { Cell::new(false) };
}

pub fn launch(
    url: &str,
    home: &Path,
    bin: &Path,
    drops: DropInbox,
) -> Option<thread::JoinHandle<()>> {
    let (tx, rx) = mpsc::channel();
    let profile = home.join("Ventana").join("WebView2");
    let loader = bin.join("WebView2Loader.dll");
    let url = url.to_owned();
    let handle = thread::spawn(move || {
        if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() } {
            return;
        }
        if let Err(e) = run(&url, &profile, &loader, tx, drops) {
            eprintln!("WebView2: {e:#}");
        }
        VIEW.with(|slot| {
            if let Some(view) = slot.take() {
                let _ = unsafe { view.Close() };
            }
        });
        unsafe { CoUninitialize() }
    });
    rx.recv().ok().map(|()| handle)
}

fn run(
    url: &str,
    profile: &Path,
    loader: &Path,
    started: mpsc::Sender<()>,
    drops: DropInbox,
) -> Result<()> {
    let hwnd = frame()?;
    crate::taskbar::attach_native(hwnd);
    let view = browser::create(hwnd, url, profile, loader, drops)?;
    resize(hwnd, &view)?;
    unsafe { view.SetIsVisible(true)? };
    VIEW.with(|slot| slot.replace(Some(view)));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        started.send(())?;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn frame() -> Result<HWND> {
    unsafe {
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(events),
            hInstance: instance.into(),
            lpszClassName: w!("CleaveEditor"),
            // MAKEINTRESOURCEW(1) selects the icon embedded in Cleave.exe.
            hIcon: LoadIconW(instance, PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        ensure!(
            RegisterClassW(&class) != 0,
            "No se pudo registrar la ventana"
        );
        let dpi = GetDpiForSystem() as i32;
        let width = (1500 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN) - 42);
        let height = (940 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) - 90);
        Ok(CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Cleave"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            None,
            None,
            instance,
            None,
        )?)
    }
}

fn resize(hwnd: HWND, view: &ICoreWebView2Controller) -> windows::core::Result<()> {
    let mut rect = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut rect)?;
        view.SetBounds(rect)
    }
}

unsafe extern "system" fn events(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let view = VIEW.try_with(|slot| slot.borrow().clone()).ok().flatten();
    match msg {
        WM_GETMINMAXINFO => {
            let limits = &mut *(l.0 as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd) as i32;
            limits.ptMinTrackSize.x = 810 * dpi / 96;
            limits.ptMinTrackSize.y = 570 * dpi / 96;
        }
        WM_DPICHANGED => {
            let rect = &*(l.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        WM_SIZE if w.0 != SIZE_MINIMIZED as usize => {
            if let Some(view) = view {
                let _ = resize(hwnd, &view);
            }
        }
        WM_SETFOCUS => {
            if let Some(view) = view {
                let _ = view.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        }
        WM_CLOSE if READY.get() => {
            if let Some(view) = view {
                if view
                    .CoreWebView2()
                    .and_then(|web| web.PostWebMessageAsString(w!("close")))
                    .is_ok()
                {
                    return LRESULT(0);
                }
            }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        EXIT => {
            let _ = DestroyWindow(hwnd);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    LRESULT(0)
}
