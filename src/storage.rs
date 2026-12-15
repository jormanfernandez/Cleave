use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant, SystemTime},
};

pub const MIB: u64 = 1024 * 1024;
pub const CAP: u64 = 1024 * MIB;
const LOG_LIMIT: u64 = 64 * 1024;
const LOG: &str = "fallos-v1.log";
const LEASE: &str = ".cleave-session-v1";
const RETENTION: Duration = Duration::from_secs(14 * 86400);

fn linked(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}

fn regular(path: &Path) -> Option<fs::Metadata> {
    fs::symlink_metadata(path)
        .ok()
        .filter(|m| m.is_file() && !linked(m))
}

// Count only on explicit request. Skip junctions and never traverse imported paths.
fn bytes(dir: &Path) -> u64 {
    let mut pending = vec![dir.to_owned()];
    let mut size = 0u64;
    while let Some(path) = pending.pop() {
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        if linked(&meta) {
            continue;
        }
        if meta.is_file() {
            size = size.saturating_add(meta.len());
            continue;
        }
        if let Ok(items) = fs::read_dir(path) {
            pending.extend(items.flatten().map(|e| e.path()))
        }
    }
    size
}

fn cache_file(name: &str) -> bool {
    let Some((id, ext)) = name.split_once('-') else {
        return false;
    };
    let valid_id = id == "work" || (id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit()));
    let audio = ext
        .strip_suffix(".m4a")
        .is_some_and(|n| n.parse::<usize>().is_ok());
    valid_id && (matches!(ext, "thumb.jpg" | "preview.mp4") || audio)
}

fn files(dir: &Path) -> impl Iterator<Item = (PathBuf, u64)> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if !cache_file(p.file_name()?.to_str()?) {
                return None;
            }
            Some((p.clone(), regular(&p)?.len()))
        })
}
fn purge(dir: &Path) {
    for (p, _) in files(dir) {
        let _ = fs::remove_file(p);
    }
}
fn old_enough(m: &fs::Metadata, age: Duration) -> bool {
    m.modified()
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d >= age)
}

// A live process holds the marker locked until its last worker has finished.
// Never recursively delete arbitrary directories, even when a name looks familiar.
fn reap(home: &Path, current: &Path) {
    for entry in fs::read_dir(home).into_iter().flatten().flatten() {
        let dir = entry.path();
        let name = entry.file_name();
        let Some(suffix) = name.to_str().and_then(|s| s.strip_prefix("preview-")) else {
            continue;
        };
        if dir == current || suffix.len() != 6 || !suffix.bytes().all(|c| c.is_ascii_alphanumeric())
        {
            continue;
        }
        let Ok(meta) = dir.symlink_metadata() else {
            continue;
        };
        if linked(&meta) || !meta.is_dir() {
            continue;
        }
        let marker = dir.join(LEASE);
        if regular(&marker).is_some() {
            let Ok(lease) = File::options().read(true).write(true).open(&marker) else {
                continue;
            };
            if lease.try_lock().is_err() {
                continue;
            }
            purge(&dir);
            drop(lease);
            let _ = fs::remove_file(marker);
        } else if !marker.exists() && old_enough(&meta, Duration::from_secs(86400)) {
            // v0.2 had no marker. Only remove known artifacts from stale sessions.
            purge(&dir);
        } else {
            continue;
        }
        let _ = fs::remove_dir(dir);
    }
}

#[derive(Default)]
struct State {
    reserved: u64,
    used: u64,
    recent: HashMap<PathBuf, Instant>,
}
pub struct Store {
    _lease: File,
    session: tempfile::TempDir,
    state: Mutex<State>,
    home: PathBuf,
}

pub struct Space<'a> {
    store: &'a Store,
    pub limit: u64,
}
impl Space<'_> {
    pub fn publish(mut self, tmp: &Path, dest: &Path) -> Result<()> {
        let bytes = fs::metadata(tmp)?.len();
        ensure!(
            bytes > 0 && bytes < self.limit.saturating_sub(65536),
            "La vista previa excede la cuota de caché"
        );
        let mut state = self.store.state.lock().unwrap();
        fs::rename(tmp, dest)?;
        state.used += bytes;
        state.reserved -= self.limit;
        self.limit = 0;
        state.recent.insert(dest.into(), Instant::now());
        Ok(())
    }
}
impl Drop for Space<'_> {
    fn drop(&mut self) {
        if self.limit != 0 {
            self.store.state.lock().unwrap().reserved -= self.limit;
        }
    }
}

impl Store {
    pub fn new(home: &Path) -> Result<Self> {
        let session = tempfile::Builder::new()
            .prefix("preview-")
            .tempdir_in(home)?;
        let lease = File::create_new(session.path().join(LEASE))?;
        lease.try_lock()?;
        let store = Self {
            _lease: lease,
            session,
            state: Mutex::default(),
            home: home.into(),
        };
        store.maintain();
        Ok(store)
    }
    pub fn path(&self) -> &Path {
        self.session.path()
    }
    pub fn touch(&self, path: &Path) -> bool {
        let mut state = self.state.lock().unwrap();
        if regular(path).is_none() {
            return false;
        }
        state.recent.insert(path.into(), Instant::now());
        true
    }
    pub fn reserve(&self, want: u64) -> Result<Space<'_>> {
        ensure!(want <= CAP, "La vista previa supera el límite de 1 GiB");
        let mut state = self.state.lock().unwrap();
        ensure!(
            state.reserved + want <= CAP,
            "Otra vista previa está usando el espacio disponible. Reintentá en unos instantes."
        );
        let available = CAP - state.reserved - want;
        // Each session starts empty. Reconcile with disk only on eviction, not
        // for every thumbnail in a large library.
        if state.used > available {
            let mut items: Vec<_> = files(self.path())
                .filter(|(p, _)| {
                    !p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("work-")
                })
                .collect();
            state.used = items.iter().map(|(_, size)| *size).sum();
            items.sort_by_key(|(p, _)| state.recent.get(p).copied());
            for (path, size) in items {
                if state.used <= available {
                    break;
                }
                if fs::remove_file(&path).is_ok() {
                    state.used -= size;
                    state.recent.remove(&path);
                }
            }
        }
        ensure!(
            state.used <= available,
            "Espacio de caché en uso. Pausá la reproducción e intentá de nuevo."
        );
        state.reserved += want;
        Ok(Space {
            store: self,
            limit: want,
        })
    }
    pub fn maintain(&self) {
        reap(&self.home, self.path());
        let log = self.home.join(LOG);
        if regular(&log).is_some_and(|m| m.len() > LOG_LIMIT || old_enough(&m, RETENTION)) {
            let _ = fs::remove_file(log);
        }
        if let Ok(state) = self.state.try_lock() {
            if state.reserved == 0 {
                for (p, _) in files(self.path()) {
                    if p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("work-")
                    {
                        let _ = fs::remove_file(p);
                    }
                }
            }
        }
    }
    pub fn clear(&self) -> Result<Value> {
        {
            let mut state = self.state.lock().unwrap();
            ensure!(
                state.reserved == 0,
                "Hay medios en preparación. Volvé a intentar cuando termine la vista previa."
            );
            purge(self.path());
            state.used = files(self.path()).map(|(_, size)| size).sum();
            state.recent.clear();
            let log = self.home.join(LOG);
            if regular(&log).is_some() {
                fs::remove_file(log)?;
            }
        }
        self.maintain();
        Ok(self.stats())
    }
    pub fn stats(&self) -> Value {
        let preview = files(self.path()).map(|(_, size)| size).sum::<u64>();
        json!({"cache":preview,"limit":CAP,"errors":regular(&self.home.join(LOG)).map_or(0,|m|m.len()),
        "media":bytes(&self.home.join("Medios")),"profile":bytes(&self.home.join("Ventana")),
        "projects":bytes(&self.home.join("Proyectos"))})
    }
    pub fn fault(&self, kind: &'static str) {
        let _ = fault(&self.home, kind);
    }
}

// No filenames, paths, media, raw stderr or user text. Frequent repeats are coalesced.
fn fault(home: &Path, kind: &'static str) -> Result<()> {
    static LAST: Mutex<Option<(&'static str, Instant)>> = Mutex::new(None);
    let Ok(mut last) = LAST.try_lock() else {
        return Ok(());
    };
    if last.is_some_and(|(k, t)| k == kind && t.elapsed() < Duration::from_secs(60)) {
        return Ok(());
    }
    let path = home.join(LOG);
    if path.exists() && regular(&path).is_none() {
        return Ok(());
    }
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs();
    let line = format!("{now} {} {kind}\n", env!("CARGO_PKG_VERSION"));
    let mut file = File::options()
        .create(true)
        .read(true)
        .append(true)
        .open(&path)?;
    file.try_lock().context("Diagnóstico ocupado")?;
    if file.metadata()?.len() + line.len() as u64 > LOG_LIMIT {
        file.set_len(0)?;
    }
    file.write_all(line.as_bytes())?;
    *last = Some((kind, Instant::now()));
    Ok(())
}
pub fn panic_hook(home: PathBuf) {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = fault(&home, "rust-panic");
        prev(info)
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    const FILE: &str = "abcdabcdabcdabcdabcdabcdabcdabcd-thumb.jpg";
    #[test]
    fn sweep_skips_active_foreign_and_originals() -> Result<()> {
        let home = tempfile::tempdir()?;
        let a = Store::new(home.path())?;
        let original = home.path().join("Medios");
        fs::create_dir(&original)?;
        fs::write(original.join(FILE), "keep")?;
        fs::write(a.path().join(FILE), "active")?;
        let stale = home.path().join("preview-abc123");
        fs::create_dir(&stale)?;
        File::create(stale.join(LEASE))?;
        fs::write(stale.join(FILE), "drop")?;
        fs::write(stale.join("unknown"), "keep")?;
        let b = Store::new(home.path())?;
        b.clear()?;
        assert!(a.path().join(FILE).exists() && original.join(FILE).exists());
        assert!(stale.join("unknown").exists() && !stale.join(FILE).exists());
        Ok(())
    }
    #[test]
    fn reservations_protect_work_and_clean_old_entries() -> Result<()> {
        let home = tempfile::tempdir()?;
        let s = Store::new(home.path())?;
        let tmp = s.path().join("work-thumb.jpg");
        fs::write(&tmp, "older")?;
        s.reserve(MIB)?.publish(&tmp, &s.path().join(FILE))?;
        assert_eq!(s.stats()["cache"], 5);
        let space = s.reserve(CAP)?;
        assert!(!s.path().join(FILE).exists());
        assert!(s.reserve(1).is_err() && s.clear().is_err());
        drop(space);
        fs::write(s.path().join(FILE), "recent")?;
        s.fault("test");
        assert!(s.stats()["errors"].as_u64().unwrap() > 0);
        let cleared = s.clear()?;
        assert_eq!(cleared["cache"], 0);
        assert_eq!(cleared["errors"], 0);
        Ok(())
    }
    #[test]
    fn published_previews_only_charge_real_bytes_and_evict_least_recent() -> Result<()> {
        let home = tempfile::tempdir()?;
        let s = Store::new(home.path())?;
        let tmp = s.path().join("work-thumb.jpg");
        let a = s.path().join(FILE);
        let b = s.path().join(FILE.replace("abcd", "1234"));
        for dest in [&a, &b] {
            fs::write(&tmp, "12345")?;
            s.reserve(MIB)?.publish(&tmp, dest)?;
        }
        std::thread::sleep(Duration::from_millis(2));
        assert!(s.touch(&a));
        let _space = s.reserve(CAP - 5)?;
        assert!(a.exists() && !b.exists());
        Ok(())
    }
    #[test]
    fn diagnostic_limit_and_expiry_are_enforced_on_open() -> Result<()> {
        let home = tempfile::tempdir()?;
        let file = home.path().join(LOG);
        fs::write(&file, vec![0u8; LOG_LIMIT as usize + 1])?;
        let store = Store::new(home.path())?;
        assert!(!file.exists());
        fs::write(&file, b"previous error")?;
        File::options()
            .write(true)
            .open(&file)?
            .set_modified(SystemTime::now() - RETENTION - Duration::from_secs(3600))?;
        store.maintain();
        assert!(!file.exists());
        Ok(())
    }
}
