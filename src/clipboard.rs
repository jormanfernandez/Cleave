use crate::ingest;
use serde::Deserialize;
use std::{ffi::OsStr, path::PathBuf};

#[derive(Deserialize)]
pub struct Paste {
    files: Vec<FileInfo>,
}

#[derive(Deserialize)]
struct FileInfo {
    name: String,
    size: u64,
}

impl Paste {
    pub fn paths(&self) -> Option<Vec<PathBuf>> {
        if self.files.is_empty()
            || self
                .files
                .iter()
                .any(|file| !ingest::supported_name(&file.name))
        {
            return None;
        }
        let paths = clipboard_paths(self.files.len())?;
        self.matches(&paths).then_some(paths)
    }

    fn matches(&self, paths: &[PathBuf]) -> bool {
        self.files.len() == paths.len()
            && self.files.iter().zip(paths).all(|(file, path)| {
                path.is_absolute()
                    && path.file_name() == Some(OsStr::new(&file.name))
                    && path
                        .metadata()
                        .is_ok_and(|info| info.is_file() && info.len() == file.size)
            })
    }
}

fn clipboard_paths(count: usize) -> Option<Vec<PathBuf>> {
    #[cfg(debug_assertions)]
    if std::env::var_os("CLEAVE_TEST_HOME").is_some() {
        return std::env::var_os("CLEAVE_TEST_CLIPBOARD")
            .map(|files| std::env::split_paths(&files).collect());
    }
    #[cfg(windows)]
    return windows::file_drop(count);
    #[cfg(not(windows))]
    {
        let _ = count;
        None
    }
}

#[cfg(windows)]
mod windows {
    use std::{
        ffi::{c_void, OsString},
        os::windows::ffi::OsStringExt,
        path::PathBuf,
        ptr::null_mut,
    };

    const CF_HDROP: u32 = 15;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(owner: *mut c_void) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }

    #[link(name = "shell32")]
    extern "system" {
        fn DragQueryFileW(drop: *mut c_void, index: u32, buffer: *mut u16, len: u32) -> u32;
    }

    struct Clipboard;

    impl Drop for Clipboard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }

    pub fn file_drop(expected: usize) -> Option<Vec<PathBuf>> {
        // The system owns HDROP while the clipboard is open. Copy just the
        // names and release the clipboard before reading metadata or probing.
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return None;
            }
            let _clipboard = Clipboard;
            let drop = GetClipboardData(CF_HDROP);
            if drop.is_null() {
                return None;
            }
            let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0);
            if count as usize != expected {
                return None;
            }
            let mut paths = Vec::with_capacity(expected);
            for i in 0..count {
                let len = DragQueryFileW(drop, i, null_mut(), 0);
                if !(1..32768).contains(&len) {
                    return None;
                }
                let mut name = vec![0; len as usize + 1];
                if DragQueryFileW(drop, i, name.as_mut_ptr(), len + 1) != len {
                    return None;
                }
                paths.push(OsString::from_wide(&name[..len as usize]).into());
            }
            Some(paths)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_the_complete_drop_with_matching_names_and_lengths() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let files = [dir.path().join("foto á.png"), dir.path().join("video.mp4")];
        std::fs::write(&files[0], b"image")?;
        std::fs::write(&files[1], b"video")?;
        let paste = Paste {
            files: vec![
                FileInfo {
                    name: "foto á.png".into(),
                    size: 5,
                },
                FileInfo {
                    name: "video.mp4".into(),
                    size: 5,
                },
            ],
        };
        assert!(paste.matches(&files));
        assert!(!paste.matches(&files[..1]));
        assert!(!paste.matches(&[files[0].clone(), files[0].clone()]));
        std::fs::write(&files[1], b"changed")?;
        assert!(!paste.matches(&files));
        Ok(())
    }
}
