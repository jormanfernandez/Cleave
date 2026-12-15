use crate::{
    clipboard, ingest, media,
    model::{Asset, Export, Job, Project},
    render,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
};

pub struct Studio {
    pub bin: PathBuf,
    root: PathBuf,
    media_dir: PathBuf,
    known: Mutex<HashMap<String, Asset>>,
    pub cache: media::Cache,
    job: Mutex<Job>,
    cancelled: AtomicBool,
    saving: Mutex<()>,
}

fn safe_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn read_file(path: &Path) -> Result<Project> {
    let p: Project = serde_json::from_slice(&fs::read(path)?)?;
    ensure!(
        safe_id(&p.id) && p.assets.iter().all(|a| safe_id(&a.id)),
        "ID de proyecto inválido"
    );
    Ok(p)
}
fn job(state: &str, msg: &str, output: &str) -> Job {
    Job {
        state: state.into(),
        progress: if state == "done" { 1. } else { 0. },
        message: msg.into(),
        output: output.into(),
    }
}

impl Studio {
    pub fn new(bin: PathBuf, root: PathBuf) -> Result<Self> {
        let home = root.parent().context("Carpeta de proyectos inválida")?;
        fs::create_dir_all(&root)?;
        Ok(Self {
            bin,
            cache: media::Cache::new(home)?,
            media_dir: home.join("Medios"),
            root,
            known: Default::default(),
            job: Mutex::new(job("idle", "", "")),
            cancelled: AtomicBool::new(false),
            saving: Mutex::new(()),
        })
    }
    pub fn busy(&self) -> bool {
        self.job.lock().unwrap().state == "running"
    }
    fn library(&self) -> Result<Value> {
        let mut projects = Vec::new();
        let mut errors = Vec::new();
        for entry in fs::read_dir(&self.root)?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("cleave") {
                continue;
            }
            match read_file(&path) {
                Ok(p) => {
                    let modified = entry
                        .metadata()?
                        .modified()?
                        .duration_since(std::time::UNIX_EPOCH)?
                        .as_millis() as u64;
                    projects.push(json!({"id":p.id,"name":p.name,"modified":modified,"count":p.assets.len(),"notes":p.notes.chars().take(140).collect::<String>()}))
                }
                Err(_) => errors.push(entry.file_name().to_string_lossy().into_owned()),
            }
        }
        projects.sort_by_key(|x| std::cmp::Reverse(x["modified"].as_u64()));
        Ok(json!({"projects":projects,"errors":errors}))
    }
    fn open(&self, id: &str) -> Result<Value> {
        ensure!(safe_id(id), "Proyecto inválido");
        let p = read_file(&self.root.join(format!("{id}.cleave")))?;
        ensure!(id == p.id, "ID incorrecto");
        let mut known = self.known.lock().unwrap();
        let mut missing = Vec::new();
        for a in &p.assets {
            if !Path::new(&a.path).is_file() {
                missing.push(&a.name)
            }
            known.insert(a.id.clone(), a.clone());
        }
        Ok(json!({"project":p,"missing":missing}))
    }
    fn authorize(&self, p: &mut Project) -> Result<()> {
        ensure!(
            safe_id(&p.id) && !p.name.trim().is_empty(),
            "Falta nombre o ID de proyecto"
        );
        let known = self.known.lock().unwrap();
        for a in &mut p.assets {
            let original = known
                .get(&a.id)
                .context("Importá el archivo antes de usarlo")?;
            ensure!(original.path == a.path, "Origen no reconocido");
            *a = original.clone()
        }
        Ok(())
    }
    fn save(&self, mut p: Project) -> Result<Value> {
        self.authorize(&mut p)?;
        let _guard = self.saving.lock().unwrap();
        let path = self.root.join(format!("{}.cleave", p.id));
        let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer(tmp.as_file_mut(), &p)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(&path)?;
        Ok(json!(true))
    }
    pub fn asset(&self, id: &str) -> Result<Asset> {
        self.known
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .context("Archivo desconocido")
    }
    fn register(&self, asset: Asset) -> Asset {
        self.known
            .lock()
            .unwrap()
            .insert(asset.id.clone(), asset.clone());
        asset
    }
    fn import(&self, paths: Vec<PathBuf>) -> Result<Value> {
        let mut assets = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            match media::probe(&self.bin, &path) {
                Ok(a) => assets.push(self.register(a)),
                Err(e) => errors.push(format!(
                    "{} · {e}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
        Ok(json!({"assets":assets,"errors":errors}))
    }
    pub fn upload(&self, name: &str, len: usize, input: &mut dyn Read) -> Result<Asset> {
        let asset = ingest::upload(&self.bin, &self.media_dir, name, len, input)?;
        Ok(self.register(asset))
    }
    fn frame(&self, req: ingest::Frame) -> Result<Value> {
        let source = self.asset(&req.id)?;
        let image = ingest::frame(&self.bin, &self.media_dir, &source, req.time)?;
        Ok(json!(self.register(image)))
    }
    fn save_frame(&self, req: ingest::SaveFrame) -> Result<Value> {
        let asset = self.asset(&req.id)?;
        let source = ingest::stored_png(&self.media_dir, &asset)?;
        let Some(path) = pick_frame_destination(&asset.name) else {
            return Ok(Value::Null);
        };
        ingest::save_copy(source, &path)?;
        Ok(json!(path.to_string_lossy()))
    }
    fn start(self: &Arc<Self>, mut req: Export) -> Result<Value> {
        ensure!(!self.busy(), "Ya hay una exportación activa");
        self.authorize(&mut req.project)?;
        let Some(out) = pick_destination(&req.project.name) else {
            return Ok(Value::Null);
        };
        ensure!(
            !out.exists(),
            "Elegí un nombre nuevo. Cleave protege los archivos existentes."
        );
        let mut status = self.job.lock().unwrap();
        ensure!(status.state != "running", "Ya hay una exportación activa");
        self.cancelled.store(false, Ordering::Relaxed);
        *status = job("running", "Preparando video…", &out.to_string_lossy());
        let studio = self.clone();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                studio.encode(&req, &out)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Error interno de exportación")));
            let final_job = match result {
                Ok(msg) => job("done", &msg, &out.to_string_lossy()),
                Err(_) if studio.cancelled.load(Ordering::Relaxed) => {
                    job("cancelled", "Exportación cancelada", "")
                }
                Err(e) => job("error", &format!("{e:#}"), ""),
            };
            *studio.job.lock().unwrap() = final_job;
        });
        Ok(json!(*status))
    }
    fn encode(&self, req: &Export, out: &Path) -> Result<String> {
        render::render(
            &self.bin.join("ffmpeg.exe"),
            req,
            out,
            &self.cancelled,
            |v| {
                self.job.lock().unwrap().progress = v.clamp(0., 1.);
            },
        )
    }
    pub fn api(self: &Arc<Self>, path: &str, body: &[u8]) -> Result<Value> {
        match path {
            "list" => self.library(),
            "open" => self.open(&serde_json::from_slice::<String>(body)?),
            "save" => self.save(serde_json::from_slice(body)?),
            "import" => self.import(pick_files()),
            "paste" => {
                let req: clipboard::Paste = serde_json::from_slice(body)?;
                match req.paths() {
                    Some(paths) => self.import(paths),
                    None => Ok(Value::Null),
                }
            }
            "frame" => self.frame(serde_json::from_slice(body)?),
            "save-frame" => self.save_frame(serde_json::from_slice(body)?),
            "peaks" => {
                let req: media::PeakRequest = serde_json::from_slice(body)?;
                let asset = self.asset(&req.id)?;
                Ok(json!(self.cache.peaks(&self.bin, &asset, &req)?))
            }
            "proxy" => {
                let a = self.asset(&serde_json::from_slice::<String>(body)?)?;
                self.cache.get(&self.bin, &a, "proxy")?;
                Ok(json!(true))
            }
            "estimate" => {
                let req: Export = serde_json::from_slice(body)?;
                render::estimate(&req.project, &req.preset)
            }
            "export" => self.start(serde_json::from_slice(body)?),
            "job" => Ok(json!(*self.job.lock().unwrap())),
            "cancel" => {
                self.cancelled.store(true, Ordering::Relaxed);
                Ok(json!(true))
            }
            "ping" => Ok(json!(true)),
            "folder" => {
                let path = PathBuf::from(&self.job.lock().unwrap().output);
                ensure!(path.is_file(), "No se encontró el MP4");
                std::process::Command::new("explorer.exe")
                    .arg(format!("/select,{}", path.display()))
                    .spawn()?;
                Ok(json!(true))
            }
            _ => anyhow::bail!("Operación desconocida"),
        }
    }
}

#[cfg(windows)]
fn pick_files() -> Vec<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(files) = std::env::var_os("CLEAVE_FIXTURES") {
        return std::env::split_paths(&files).collect();
    }
    crate::dialogs::show(|dialog| {
        dialog
            .set_title("Importar a Cleave")
            .add_filter("Multimedia", media::EXTENSIONS)
            .pick_files()
    })
    .unwrap_or_default()
}
#[cfg(windows)]
fn pick_frame_destination(name: &str) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    {
        if let Some(path) = std::env::var_os("CLEAVE_TEST_FRAME_OUTPUT") {
            return (!path.is_empty()).then(|| PathBuf::from(path).with_extension("png"));
        }
        if std::env::var_os("CLEAVE_TEST_HOME").is_some() {
            return None;
        }
    }
    let file = crate::dialogs::show(|dialog| {
        dialog
            .set_title("Guardar fotograma con un nombre nuevo")
            .add_filter("Imagen PNG", &["png"])
            .set_file_name(name)
            .save_file()
    })?;
    Some(file.with_extension("png"))
}
#[cfg(not(windows))]
fn pick_frame_destination(_: &str) -> Option<PathBuf> {
    None
}
#[cfg(windows)]
fn pick_destination(name: &str) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(output) = std::env::var_os("CLEAVE_TEST_OUTPUT") {
        return Some(output.into());
    }
    let clean: String = name
        .chars()
        .filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c))
        .take(100)
        .collect();
    let file = crate::dialogs::show(|dialog| {
        dialog
            .set_title("Exportar MP4 con un nombre nuevo")
            .add_filter("Video MP4", &["mp4"])
            .set_file_name(format!("{clean}.mp4"))
            .save_file()
    })?;
    Some(file.with_extension("mp4"))
}
#[cfg(not(windows))]
fn pick_files() -> Vec<PathBuf> {
    vec![]
}
#[cfg(not(windows))]
fn pick_destination(_: &str) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_local_ids() {
        assert!(!safe_id("../secret"));
        assert!(!safe_id(&"x".repeat(32)));
        assert!(safe_id(&"2ab3".repeat(8)));
    }
}
