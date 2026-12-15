use anyhow::{bail, ensure, Result};
use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

static EXITING: AtomicBool = AtomicBool::new(false);

pub fn stop() {
    EXITING.store(true, Ordering::Release)
}
pub struct Partial(pub PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub struct Process {
    pub child: Child,
    #[cfg(windows)]
    _job: Option<std::os::windows::io::OwnedHandle>,
}
impl Process {
    pub fn new(child: Child) -> Self {
        #[cfg(windows)]
        let job = own_child(&child);
        Self {
            child,
            #[cfg(windows)]
            _job: job,
        }
    }
}

// If Windows closes Cleave abruptly, an assigned decoder or encoder must not
// outlive it. Processes in a restrictive parent job still use normal Drop.
#[cfg(windows)]
fn own_child(child: &Child) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if handle.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut bounds = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        bounds.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&raw const bounds).cast(),
            std::mem::size_of_val(&bounds) as u32,
        ) == 0
        {
            return None;
        }
        if AssignProcessToJobObject(handle, child.as_raw_handle()) == 0 {
            return None;
        }
        Some(job)
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

pub trait Bounded {
    fn bounded(&mut self, limit: usize, seconds: u64) -> Result<Output>;
}

impl Bounded for Command {
    fn bounded(&mut self, limit: usize, seconds: u64) -> Result<Output> {
        ensure!(!EXITING.load(Ordering::Acquire), "Cleave se está cerrando");
        if limit > 0 {
            self.stdout(Stdio::piped());
        }
        let mut child = Process::new(self.spawn()?);
        let reader = child.child.stdout.take().map(|pipe| {
            thread::spawn(move || {
                let mut bytes = Vec::new();
                pipe.take(limit as u64 + 1).read_to_end(&mut bytes)?;
                Ok::<_, std::io::Error>(bytes)
            })
        });
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.child.try_wait()? {
                break status;
            }
            if EXITING.load(Ordering::Acquire) || start.elapsed().as_secs() >= seconds {
                drop(child);
                if let Some(reader) = reader {
                    let _ = reader.join();
                }
                bail!("Se interrumpió la preparación del medio")
            }
            thread::sleep(Duration::from_millis(
                if start.elapsed().as_millis() < 500 {
                    12
                } else {
                    125
                },
            ));
        };
        let stdout = match reader {
            Some(reader) => reader
                .join()
                .map_err(|_| anyhow::anyhow!("Fallo al leer el medio"))??,
            None => vec![],
        };
        ensure!(
            stdout.len() <= limit,
            "Los metadatos superan el límite admitido"
        );
        Ok(Output {
            status,
            stdout,
            stderr: vec![],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires bin/ffmpeg.exe"]
    fn timeout_kills_and_reaps_looping_decoder() {
        let now = Instant::now();
        let result = crate::media::command(PathBuf::from("bin/ffmpeg.exe").as_path())
            .args([
                "-re",
                "-f",
                "lavfi",
                "-i",
                "color=s=64x64:r=1",
                "-f",
                "null",
                "-",
            ])
            .bounded(0, 1);
        assert!(result.is_err());
        assert!(now.elapsed() < Duration::from_secs(5));
    }
}
