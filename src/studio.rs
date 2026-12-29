pub(crate) mod agent;
mod drops;
mod projects;
pub(crate) use drops::DropInbox;
pub(crate) use projects::local_source;

use crate::{
    clipboard, ingest,
    locale::Language,
    media,
    model::{Asset, Export, Job, Project},
    render,
};
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
};

pub struct Studio {
    pub bin: PathBuf,
    pub drops: DropInbox,
    root: PathBuf,
    media_dir: PathBuf,
    registry: Mutex<projects::Registry>,
    pub cache: media::Cache,
    encoders: render::Encoders,
    job: Mutex<Job>,
    cancelled: AtomicBool,
    language: Mutex<Language>,
}

fn job(state: &str, msg: &str, output: &str) -> Job {
    Job {
        job_id: String::new(),
        phase: state.into(),
        engine: String::new(),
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
            drops: DropInbox::default(),
            encoders: render::Encoders::new(&bin.join("ffmpeg.exe")),
            bin,
            cache: media::Cache::new(home)?,
            media_dir: home.join("Medios"),
            language: Mutex::new(Language::load(home)),
            root,
            registry: Default::default(),
            job: Mutex::new(job("idle", "", "")),
            cancelled: AtomicBool::new(false),
        })
    }
    pub fn language(&self) -> Language {
        *self.language.lock().unwrap()
    }
    fn set_language(&self, code: &str) -> Result<Value> {
        let next = Language::parse(code)?;
        let mut current = self.language.lock().unwrap();
        if next != *current {
            next.save(
                self.root
                    .parent()
                    .context("Carpeta de proyectos inválida")?,
            )?;
            *current = next;
        }
        Ok(json!(true))
    }
    pub fn busy(&self) -> bool {
        self.job.lock().unwrap().state == "running"
    }
    fn import(&self, paths: Vec<PathBuf>) -> Result<Value> {
        let mut assets = Vec::new();
        let mut errors = Vec::new();
        for path in paths {
            match self.import_one(&path) {
                Ok(a) => assets.push(a),
                Err(e) => errors.push(format!(
                    "{} · {}",
                    path.file_name().unwrap_or_default().to_string_lossy(),
                    self.language().message(&e.to_string())
                )),
            }
        }
        Ok(json!({"assets":assets,"errors":errors}))
    }
    pub fn upload(&self, name: &str, len: usize, input: &mut dyn Read) -> Result<Asset> {
        let asset = ingest::upload(&self.bin, &self.media_dir, name, len, input)?;
        self.register_generated(asset)
    }
    fn frame(&self, req: ingest::Frame) -> Result<Value> {
        let source = self.asset(&req.id)?;
        let image = ingest::frame(
            &self.bin,
            &self.media_dir,
            &source,
            req.time,
            self.language(),
        )?;
        Ok(json!(self.register_generated(image)?))
    }
    fn save_frame(&self, req: ingest::SaveFrame) -> Result<Value> {
        let asset = self.asset(&req.id)?;
        let source = ingest::stored_png(&self.media_dir, &asset)?;
        let Some(path) = pick_frame_destination(&asset.name, self.language()) else {
            return Ok(Value::Null);
        };
        ingest::save_copy(source, &path)?;
        Ok(json!(path.to_string_lossy()))
    }
    fn start(
        self: &Arc<Self>,
        mut req: Export,
        destination: impl FnOnce(&mut Export) -> Result<Option<PathBuf>>,
    ) -> Result<Value> {
        ensure!(!self.busy(), "Ya hay una exportación activa");
        self.authorize(&mut req.project)?;
        render::validate_encoder(&self.encoders, &req)?;
        let Some(out) = destination(&mut req)? else {
            return Ok(Value::Null);
        };
        self.start_at(req, out)
    }
    fn start_at(self: &Arc<Self>, req: Export, out: PathBuf) -> Result<Value> {
        let lang = self.language();
        ensure!(
            !out.exists(),
            "Elegí un nombre nuevo. Cleave protege los archivos existentes."
        );
        let mut status = self.job.lock().unwrap();
        ensure!(status.state != "running", "Ya hay una exportación activa");
        self.cancelled.store(false, Ordering::Relaxed);
        *status = job(
            "running",
            lang.pick("Preparando video…", "Preparing video…"),
            &out.to_string_lossy(),
        );
        status.job_id = uuid::Uuid::new_v4().simple().to_string();
        status.phase = "preparing".into();
        let studio = self.clone();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                studio.encode(&req, &out)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("Error interno de exportación")));
            let mut final_job = match result {
                Ok(msg) => job("done", &lang.export_summary(msg), &out.to_string_lossy()),
                Err(_) if studio.cancelled.load(Ordering::Relaxed) => {
                    job("cancelled", &lang.message("Exportación cancelada"), "")
                }
                Err(e) => job("error", &lang.error(&e), ""),
            };
            let mut status = studio.job.lock().unwrap();
            final_job.job_id = std::mem::take(&mut status.job_id);
            final_job.engine = std::mem::take(&mut status.engine);
            *status = final_job;
        });
        Ok(json!(*status))
    }
    fn encode(&self, req: &Export, out: &Path) -> Result<String> {
        let lang = self.language();
        render::render(&self.encoders, req, out, &self.cancelled, |v| {
            let mut job = self.job.lock().unwrap();
            job.progress = v.fraction.clamp(0., 1.);
            if job.engine != v.engine {
                job.engine = v.engine.into();
            }
            if job.phase != v.phase {
                job.phase = v.phase.into();
                job.message = match v.phase {
                    "copying" => lang.pick("Copiando video…", "Copying video…"),
                    "optimizing" => lang.pick("Optimizando con la GPU…", "Optimizing on the GPU…"),
                    "adjusting" => lang.pick(
                        "Ajustando el tamaño desde el original…",
                        "Adjusting size from the original…",
                    ),
                    "analysis" => lang.pick(
                        "Pasada 1 de 2 · Analizando video…",
                        "Pass 1 of 2 · Analyzing video…",
                    ),
                    "secondPass" => lang.pick(
                        "Pasada 2 de 2 · Codificando video…",
                        "Pass 2 of 2 · Encoding video…",
                    ),
                    "joining" => lang.pick("Uniendo segmentos…", "Joining segments…"),
                    "publishing" => lang.pick("Guardando MP4…", "Saving MP4…"),
                    _ => lang.pick("Codificando video…", "Encoding video…"),
                }
                .into();
            }
        })
    }
    pub fn api(self: &Arc<Self>, path: &str, body: &[u8]) -> Result<Value> {
        match path {
            "language" => self.set_language(serde_json::from_slice(body)?),
            "storage" => Ok(self.cache.store.stats()),
            "clear-cache" => self.cache.store.clear(),
            "fault" => {
                let kind = match serde_json::from_slice::<&str>(body) {
                    Ok("preview-stall") => "preview-stall",
                    Ok("preview-error") => "preview-error",
                    _ => "ui-unhandled",
                };
                self.cache.store.fault(kind);
                Ok(json!(true))
            }
            "list" => self.library(),
            "delete-projects" => self.delete_projects(serde_json::from_slice(body)?),
            "open" => self.open(&serde_json::from_slice::<String>(body)?),
            "activate" => self.activate(serde_json::from_slice(body)?),
            "save" => self.save(projects::decode(body)?),
            "import" => self.import(pick_files(self.language())),
            "drop" => self.import(self.drops.take(serde_json::from_slice::<String>(body)?)?),
            "extensions" => Ok(json!(media::EXTENSIONS)),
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
                let mut req: Export = serde_json::from_slice(body)?;
                self.authorize(&mut req.project)?;
                render::estimate(&self.encoders, &req.project, &req.preset)
            }
            "export" => self.start(serde_json::from_slice(body)?, |req| {
                Ok(pick_destination(&req.project.name, self.language()))
            }),
            "job" => Ok(json!(*self.job.lock().unwrap())),
            "cancel" => {
                self.cancelled.store(true, Ordering::Relaxed);
                Ok(json!(true))
            }
            "ping" => Ok(json!(true)),
            "folder" | "media-folder" => {
                let path = if path == "media-folder" {
                    let asset = self.asset(&serde_json::from_slice::<String>(body)?)?;
                    let path = PathBuf::from(asset.path);
                    local_source(&path)?.context("No se encontró el archivo original")?;
                    path
                } else {
                    let path = PathBuf::from(&self.job.lock().unwrap().output);
                    ensure!(path.is_file(), "No se encontró el MP4");
                    path
                };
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
fn pick_files(lang: Language) -> Vec<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(files) = std::env::var_os("CLEAVE_FIXTURES") {
        return std::env::split_paths(&files).collect();
    }
    crate::dialogs::show(|dialog| {
        dialog
            .set_title(lang.pick("Importar a Cleave", "Import into Cleave"))
            .add_filter(lang.pick("Multimedia", "Media files"), media::EXTENSIONS)
            .pick_files()
    })
    .unwrap_or_default()
}
#[cfg(windows)]
fn pick_frame_destination(name: &str, lang: Language) -> Option<PathBuf> {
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
            .set_title(lang.pick(
                "Guardar fotograma con un nombre nuevo",
                "Save frame with a new name",
            ))
            .add_filter(lang.pick("Imagen PNG", "PNG image"), &["png"])
            .set_file_name(name)
            .save_file()
    })?;
    Some(file.with_extension("png"))
}
#[cfg(not(windows))]
fn pick_frame_destination(_: &str, _: Language) -> Option<PathBuf> {
    None
}
#[cfg(windows)]
fn pick_destination(name: &str, lang: Language) -> Option<PathBuf> {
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
            .set_title(lang.pick(
                "Exportar MP4 con un nombre nuevo",
                "Export MP4 with a new name",
            ))
            .add_filter(lang.pick("Video MP4", "MP4 video"), &["mp4"])
            .set_file_name(format!("{clean}.mp4"))
            .save_file()
    })?;
    Some(file.with_extension("mp4"))
}
#[cfg(not(windows))]
fn pick_files(_: Language) -> Vec<PathBuf> {
    vec![]
}
#[cfg(not(windows))]
fn pick_destination(_: &str, _: Language) -> Option<PathBuf> {
    None
}
