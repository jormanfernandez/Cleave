//! Give the Edge app window a stable launcher instead of pinning a session URL.
use std::{env, thread, time::Duration};
use windows::{
    core::{w, Result, GUID, PROPVARIANT},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        System::{
            Com::{
                CoInitializeEx, CoUninitialize,
                StructuredStorage::{PropVariantChangeType, PVCHF_DEFAULT},
                COINIT_APARTMENTTHREADED,
            },
            Variant::VT_LPWSTR,
        },
        UI::{
            Shell::{
                PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow, PROPERTYKEY},
                SetCurrentProcessExplicitAppUserModelID,
            },
            WindowsAndMessaging::{
                EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId,
                IsWindowVisible,
            },
        },
    },
};

const APP_ID: &str = "Cleave.Editor";
const fn key(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid,
    }
}
const COMMAND: PROPERTYKEY = key(2);
const ICON: PROPERTYKEY = key(3);
const LABEL: PROPERTYKEY = key(4);
const ID: PROPERTYKEY = key(5);

fn set(store: &IPropertyStore, property: &PROPERTYKEY, text: &str) -> Result<()> {
    let mut value = PROPVARIANT::default();
    unsafe {
        PropVariantChangeType(
            &mut value,
            &PROPVARIANT::from(text),
            PVCHF_DEFAULT,
            VT_LPWSTR,
        )?;
        store.SetValue(property, &value)
    }
}

fn configure(store: &IPropertyStore, exe: &str) -> Result<()> {
    set(store, &COMMAND, &format!("\"{exe}\""))?;
    set(store, &ICON, &format!("{exe},0"))?;
    set(store, &LABEL, &format!("@{exe},-101"))?;
    // Setting ID last lets Explorer pick up the relaunch properties together.
    set(store, &ID, APP_ID)?;
    unsafe { store.Commit() }
}

pub fn attach_native(hwnd: HWND) {
    let Ok(exe) = env::current_exe() else { return };
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("Cleave.Editor"));
        if let Ok(store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) {
            let _ = configure(&store, &exe.to_string_lossy());
        }
    }
}

struct WindowSearch {
    process: u32,
    suffix: String,
    exe: String,
    done: bool,
}

impl WindowSearch {
    fn matches(&self, pid: u32, id: &str) -> bool {
        // A second launch can reuse Edge's existing profile process. In that
        // case require the new session's unique suffix in the Edge app ID.
        id.starts_with("MSEdge.127.0.0.1_") && (pid == self.process || id.contains(&self.suffix))
    }
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
    let mut buf = [0u16; 256];
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let n = GetClassNameW(hwnd, &mut buf) as usize;
    if !String::from_utf16_lossy(&buf[..n]).starts_with("Chrome_WidgetWin_") {
        return BOOL(1);
    }
    let n = GetWindowTextW(hwnd, &mut buf) as usize;
    let title = String::from_utf16_lossy(&buf[..n]);
    if title != "Cleave" && !title.ends_with(" — Cleave") {
        return BOOL(1);
    }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let Ok(store) = SHGetPropertyStoreForWindow::<_, IPropertyStore>(hwnd) else {
        return BOOL(1);
    };
    // EnumWindows invokes the callback synchronously on the owning thread.
    let search = &mut *(data.0 as *mut WindowSearch);
    let id = store.GetValue(&ID).unwrap_or_default().to_string();
    if search.matches(pid, &id) {
        search.done = configure(&store, &search.exe).is_ok();
    }
    BOOL::from(!search.done)
}

pub fn attach(process: u32, url: &str) {
    let Ok(exe) = env::current_exe() else { return };
    let Some(suffix) = url.get(url.len().saturating_sub(10)..) else {
        return;
    };
    let mut search = WindowSearch {
        process,
        suffix: suffix.into(),
        exe: exe.to_string_lossy().into(),
        done: false,
    };
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(w!("Cleave.Editor"));
    }
    thread::spawn(move || {
        if unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() } {
            return;
        }
        for _ in 0..40 {
            thread::sleep(Duration::from_millis(250));
            let data = LPARAM((&raw mut search) as isize);
            unsafe {
                let _ = EnumWindows(Some(visit), data);
            }
            if search.done {
                break;
            }
        }
        unsafe { CoUninitialize() }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relaunch_only_targets_our_local_edge_window() {
        let s = WindowSearch {
            process: 10,
            suffix: "abcd12345/".into(),
            exe: String::new(),
            done: false,
        };
        assert!(s.matches(10, "MSEdge.127.0.0.1_123456789/.Ventana.Default"));
        assert!(s.matches(20, "MSEdge.127.0.0.1_abcd12345/.Ventana.Default"));
        assert!(!s.matches(20, "MSEdge.127.0.0.1_123456789/.Ventana.Default"));
        assert!(!s.matches(10, "MSEdge.Default"));
    }
}
