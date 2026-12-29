use super::{Asset, Project, Studio};
use crate::{ingest, media, model::Clip};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    hash::{DefaultHasher, Hasher},
    io::{Read, Write},
    path::{Component, Path},
};
use uuid::Uuid;

pub(super) const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ASSETS: usize = 4096;
const MAX_CLIPS: usize = 20_000;
// Shared with web/timeline.mjs. This ID is valid for editing and exporting only.
const DRAFT_ID: &str = "00000000000000000000000000000000";

pub(super) fn safe_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn local_path(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return false;
        };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
            return false;
        }
    }
    path.is_absolute()
        && path.components().all(|part| match part {
            Component::ParentDir => false,
            Component::Normal(name) => !name.to_string_lossy().contains([':', '\0']),
            _ => true,
        })
        && path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(ingest::supported_name)
}

#[cfg(windows)]
fn network_drive(path: &Path) -> bool {
    use std::path::Prefix;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return true;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return true;
    };
    let root = [letter as u16, 58, 92, 0];
    // DRIVE_REMOTE includes mapped network shares with a normal drive letter.
    unsafe { GetDriveTypeW(root.as_ptr()) == 4 }
}

pub(crate) fn local_source(path: &Path) -> Result<Option<fs::Metadata>> {
    ensure!(local_path(path), "La ruta no corresponde a un medio local");
    #[cfg(windows)]
    ensure!(
        !network_drive(path),
        "El medio se encuentra en una unidad de red"
    );
    // Check parents before accessing the file to avoid following a redirected directory.
    let mut parts = path.ancestors().collect::<Vec<_>>();
    while let Some(part) = parts.pop() {
        let Ok(meta) = part.symlink_metadata() else {
            return Ok(None);
        };
        ensure!(!meta.is_symlink(), "No se admiten enlaces a otros archivos");
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                ensure!(
                    fs::read_link(part).is_err(),
                    "No se admiten carpetas redirigidas"
                );
            }
        }
        if part == path {
            return Ok(meta.is_file().then_some(meta));
        }
    }
    Ok(None)
}

fn validate_asset(a: &Asset) -> Result<()> {
    ensure!(
        safe_id(&a.id) && local_path(Path::new(&a.path)),
        "Identificador o ruta de medio inválidos"
    );
    ensure!(
        !a.name.is_empty()
            && !a.codec.is_empty()
            && a.bytes > 0
            && a.duration.is_finite()
            && a.duration > 0.
            && a.audio.len() <= 256,
        "Metadatos de medio inválidos"
    );
    let visual = a.width > 0 && a.height > 0 && a.width.max(a.height) <= 65_535;
    let valid = match a.kind.as_str() {
        "video" => visual && (1.0..=240.).contains(&a.fps),
        "image" => visual && a.fps == 0.,
        "audio" => !a.audio.is_empty() && a.fps == 0.,
        _ => false,
    };
    ensure!(valid, "Tipo o dimensiones de medio inválidos");
    Ok(())
}

fn validate_clip(c: &Clip, kind: &str, a: Option<&Asset>) -> Result<()> {
    let linked = match kind {
        "video" => a.is_some_and(|a| a.kind != "audio"),
        "audio" => a.is_some_and(|a| c.stream < a.audio.len()),
        "text" => c.asset.is_empty(),
        _ => false,
    };
    ensure!(
        linked && (c.group.is_empty() || safe_id(&c.group)),
        "Referencia de clip inválida"
    );
    ensure!(
        c.start >= 0.
            && c.offset >= 0.
            && c.duration >= 0.001
            && (c.start + c.offset + c.duration).is_finite()
            && a.is_none_or(|a| a.kind == "image" || c.offset + c.duration <= a.duration + 1e-5),
        "Tiempo de clip inválido"
    );
    ensure!(
        (0.0..=4.).contains(&c.gain)
            && c.valid_transitions(kind)
            && (0.0..=1.).contains(&c.x)
            && (0.0..=1.).contains(&c.y)
            && (0.05..=10.).contains(&c.zoom)
            && (0.001..=100.).contains(&c.stretch_x)
            && (0.001..=100.).contains(&c.stretch_y)
            && (0.0..=20.).contains(&c.blur)
            && (1.0..=30.).contains(&c.size)
            && matches!(c.fit.as_str(), "contain" | "cover")
            && matches!(
                c.filter.as_str(),
                "none" | "mono" | "warm" | "cool" | "vivid"
            ),
        "Ajuste de clip inválido"
    );
    ensure!(
        c.crop.len() == 4
            && c.crop.iter().all(|v| *v >= 0.)
            && c.crop[0] + c.crop[2] <= 0.980000001
            && c.crop[1] + c.crop[3] <= 0.980000001,
        "Recorte inválido"
    );
    Ok(())
}

fn validate(p: &Project) -> Result<()> {
    ensure!(
        safe_id(&p.id) && !p.name.trim().is_empty(),
        "Nombre o ID de proyecto inválido"
    );
    ensure!(
        p.assets.len() <= MAX_ASSETS && p.clips.len() <= MAX_CLIPS && p.tracks.len() <= MAX_ASSETS,
        "El proyecto supera el límite de medios, pistas o clips"
    );
    ensure!(
        p.valid_canvas()
            && (0.0..=4.).contains(&p.master)
            && p.markers.iter().all(|m| *m >= 0. && m.is_finite()),
        "Ajustes de proyecto inválidos"
    );
    let mut assets = HashMap::new();
    for asset in &p.assets {
        validate_asset(asset)?;
        ensure!(assets.insert(&asset.id, asset).is_none(), "Medio duplicado");
    }
    let mut tracks = HashMap::new();
    for track in &p.tracks {
        ensure!(
            safe_id(&track.id)
                && matches!(track.kind.as_str(), "video" | "audio" | "text")
                && (0.0..=4.).contains(&track.gain)
                && tracks.insert(&track.id, track).is_none(),
            "Pista inválida o duplicada"
        );
    }
    let mut ids = HashSet::new();
    let mut clips = p.clips.iter().collect::<Vec<_>>();
    clips.sort_unstable_by(|a, b| {
        a.track
            .cmp(&b.track)
            .then_with(|| a.start.total_cmp(&b.start))
    });
    let mut previous: Option<&Clip> = None;
    for clip in clips {
        ensure!(
            safe_id(&clip.id) && ids.insert(&clip.id),
            "Clip inválido o duplicado"
        );
        let track = tracks.get(&clip.track).context("Falta una pista")?;
        validate_clip(clip, &track.kind, assets.get(&clip.asset).copied())?;
        ensure!(
            !previous
                .is_some_and(|c| c.track == clip.track && clip.start < c.start + c.duration - 1e-5),
            "Hay clips superpuestos en una misma pista"
        );
        previous = Some(clip);
    }
    Ok(())
}

pub(super) fn decode(bytes: &[u8]) -> Result<Project> {
    ensure!(bytes.len() <= MAX_BYTES, "El proyecto supera los 16 MiB");
    Ok(serde_json::from_slice(bytes)?)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_BYTES as u64,
        "Archivo de proyecto inválido o demasiado grande"
    );
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)?
        .take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_BYTES, "El proyecto supera los 16 MiB");
    Ok(bytes)
}

fn revision(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    hash.write(bytes);
    hash.finish()
}

pub(super) fn changed_on_disk(path: &Path, expected: Option<u64>) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(expected.is_none_or(|rev| {
            read(path)
                .map(|bytes| revision(&bytes) != rev)
                .unwrap_or(true)
        })),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(expected.is_some()),
        Err(e) => Err(e.into()),
    }
}

pub(super) fn write_project(p: &Project, path: &Path, replace: bool) -> Result<u64> {
    let bytes = serde_json::to_vec(p)?;
    ensure!(bytes.len() <= MAX_BYTES, "El proyecto supera los 16 MiB");
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Destino inválido")?)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    if replace {
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(revision(&bytes))
}

pub(super) fn read_file(path: &Path) -> Result<(Project, u64)> {
    let bytes = read(path)?;
    let p = decode(&bytes)?;
    validate(&p)?;
    ensure!(
        p.id != DRAFT_ID && path.file_stem() == Some(p.id.as_ref()),
        "ID de archivo incorrecto"
    );
    Ok((p, revision(&bytes)))
}

#[derive(Deserialize)]
pub(super) struct Activation {
    id: String,
    token: String,
}

#[derive(Default)]
struct Catalog {
    id: String,
    token: String,
    revision: Option<u64>,
    known: HashMap<String, Asset>,
    paths: HashMap<String, String>,
    // Only files created by Cleave for a draft. Imported originals never enter this map.
    temporary: HashMap<String, tempfile::TempPath>,
    bytes: usize,
}

impl Catalog {
    fn insert(&mut self, asset: Asset) -> Result<()> {
        self.insert_after(asset, || Ok(()))
    }

    fn insert_after(&mut self, asset: Asset, publish: impl FnOnce() -> Result<()>) -> Result<()> {
        let size = serde_json::to_vec(&asset)?.len();
        // Keep entries removed by undo until another project is accepted.
        ensure!(
            self.known.len() < 2 * MAX_ASSETS && self.bytes + size <= 2 * MAX_BYTES,
            "La sesión alcanzó su límite de medios. Guardá y reabrí el proyecto."
        );
        publish()?;
        self.bytes += size;
        self.paths.insert(asset.path.clone(), asset.id.clone());
        self.known.insert(asset.id.clone(), asset);
        Ok(())
    }

    fn from_project(p: &Project, revision: u64) -> Result<Self> {
        let mut catalog = Self {
            id: p.id.clone(),
            token: Uuid::new_v4().simple().to_string(),
            revision: Some(revision),
            ..Self::default()
        };
        for asset in &p.assets {
            catalog.insert(asset.clone())?;
        }
        Ok(catalog)
    }
}

#[derive(Default)]
pub(super) struct Registry {
    active: Catalog,
    pending: VecDeque<Catalog>,
}

impl Registry {
    fn revision_for(&self, id: &str) -> Option<u64> {
        if self.active.id == id {
            return self.active.revision;
        }
        self.pending
            .iter()
            .rev()
            .find(|c| c.id == id)
            .and_then(|c| c.revision)
    }

    fn get(&self, id: &str) -> Option<&Asset> {
        self.active
            .known
            .get(id)
            .or_else(|| self.pending.iter().rev().find_map(|c| c.known.get(id)))
    }

    fn stage(&mut self, catalog: Catalog) -> Result<()> {
        for asset in catalog.known.values() {
            ensure!(
                self.get(&asset.id).is_none_or(|a| a.path == asset.path),
                "Un identificador de medio corresponde a otro archivo"
            );
        }
        // The UI can discard a slow open response. Keep the active undo history until it confirms.
        if self.pending.len() == 2 {
            self.pending.pop_front();
        }
        self.pending.push_back(catalog);
        Ok(())
    }

    fn activate(&mut self, req: Activation) -> Result<()> {
        ensure!(safe_id(&req.id), "ID de proyecto inválido");
        if req.id != DRAFT_ID
            && self.active.id == req.id
            && (req.token.is_empty() || self.active.token == req.token)
        {
            return Ok(());
        }
        if req.token.is_empty() {
            self.active = Catalog {
                id: req.id,
                ..Catalog::default()
            };
        } else {
            let index = self
                .pending
                .iter()
                .position(|c| c.id == req.id && c.token == req.token)
                .context("La apertura ya no está disponible. Volvé a abrir el proyecto.")?;
            self.active = self.pending.remove(index).unwrap();
        }
        Ok(())
    }

    fn register(&mut self, asset: Asset) -> Result<Asset> {
        validate_asset(&asset)?;
        if let Some(saved) = self
            .active
            .paths
            .get(&asset.path)
            .and_then(|id| self.active.known.get(id))
        {
            return Ok(saved.clone());
        }
        self.active.insert(asset.clone())?;
        Ok(asset)
    }
}

fn reload_orientation(a: &mut Asset, size: u64, probe: impl FnOnce() -> Result<Asset>) {
    if a.display_checked || a.kind != "video" || a.bytes != size {
        return;
    }
    if let Ok(info) = probe() {
        if info.kind == "video" && info.bytes == size && validate_asset(&info).is_ok() {
            a.width = info.width;
            a.height = info.height;
            a.display_checked = true;
            a.direct_compatible = info.direct_compatible;
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Removal {
    id: String,
    revision: String,
}

fn summary(entry: &fs::DirEntry) -> Result<Value> {
    let (p, rev) = read_file(&entry.path())?;
    let modified = entry
        .metadata()?
        .modified()?
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis() as u64;
    Ok(
        json!({"id":p.id,"name":p.name,"modified":modified,"revision":format!("{rev:016x}"),
            "count":p.assets.len(),"notes":p.notes.chars().take(140).collect::<String>()}),
    )
}

impl Studio {
    pub(super) fn library(&self) -> Result<Value> {
        let mut projects = Vec::new();
        let mut errors = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            if entry.path().extension().and_then(|s| s.to_str()) != Some("cleave") {
                continue;
            }
            match summary(&entry) {
                Ok(p) => projects.push(p),
                Err(_) => errors.push(entry.file_name().to_string_lossy().into_owned()),
            }
        }
        projects.sort_by_key(|x| std::cmp::Reverse(x["modified"].as_u64()));
        Ok(json!({"projects":projects,"errors":errors}))
    }

    pub(super) fn delete_projects(&self, selected: Vec<Removal>) -> Result<Value> {
        ensure!(!selected.is_empty(), "Elegí al menos un proyecto");
        let _lock = self.project_lock()?;
        let mut ids = HashSet::new();
        // Validate the entire confirmed selection before deleting any document.
        // Projects created in another window after listing are never included.
        for item in &selected {
            ensure!(
                item.id != DRAFT_ID && safe_id(&item.id) && ids.insert(&item.id),
                "Selección de proyectos inválida"
            );
            let path = self.root.join(format!("{}.cleave", item.id));
            let (_, rev) = read_file(&path).context("La lista cambió. Volvé a abrir Proyectos.")?;
            ensure!(
                format!("{rev:016x}") == item.revision,
                "Un proyecto cambió en otra ventana. Revisá la lista antes de eliminarlo."
            );
        }
        let mut deleted = Vec::new();
        for item in &selected {
            if fs::remove_file(self.root.join(format!("{}.cleave", item.id))).is_ok() {
                deleted.push(&item.id);
            }
        }
        Ok(json!({"deleted":deleted}))
    }

    pub(super) fn open(&self, id: &str) -> Result<Value> {
        ensure!(safe_id(id), "Proyecto inválido");
        self.cache.store.maintain();
        let (mut p, rev) = read_file(&self.root.join(format!("{id}.cleave")))?;
        let mut missing = Vec::new();
        for a in &mut p.assets {
            let path = std::path::PathBuf::from(&a.path);
            if let Some(meta) = local_source(&path)? {
                reload_orientation(a, meta.len(), || media::probe(&self.bin, &path));
            } else {
                missing.push(a.name.clone());
            }
        }
        let catalog = Catalog::from_project(&p, rev)?;
        let token = catalog.token.clone();
        self.registry.lock().unwrap().stage(catalog)?;
        Ok(json!({"project":p,"missing":missing,"token":token}))
    }

    pub(super) fn activate(&self, req: Activation) -> Result<Value> {
        self.registry.lock().unwrap().activate(req)?;
        Ok(json!(true))
    }

    pub(super) fn authorize(&self, p: &mut Project) -> Result<()> {
        ensure!(
            p.assets.len() <= MAX_ASSETS,
            "Demasiados medios en el proyecto"
        );
        let mut ids = HashSet::new();
        let registry = self.registry.lock().unwrap();
        for a in &mut p.assets {
            ensure!(ids.insert(a.id.clone()), "Medio duplicado");
            let original = registry
                .get(&a.id)
                .context("Importá el archivo antes de usarlo")?;
            ensure!(original.path == a.path, "Origen no reconocido");
            *a = original.clone();
        }
        drop(registry);
        validate(p)
    }

    pub fn asset(&self, id: &str) -> Result<Asset> {
        self.registry
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .context("Archivo desconocido")
    }

    pub(super) fn register(&self, asset: Asset) -> Result<Asset> {
        self.registry.lock().unwrap().register(asset)
    }

    pub(super) fn publish_asset(
        &self,
        file: tempfile::NamedTempFile,
        target: &Path,
        expected_kind: &str,
    ) -> Result<Asset> {
        let mut asset = media::probe(&self.bin, file.path())?;
        ensure!(asset.kind == expected_kind, "Falta la pista solicitada");
        asset.path = target.to_string_lossy().into_owned();
        asset.name = target
            .file_name()
            .context("Falta el nombre del medio")?
            .to_string_lossy()
            .into_owned();
        validate_asset(&asset)?;
        let mut registry = self.registry.lock().unwrap();
        ensure!(
            !registry.active.paths.contains_key(&asset.path),
            "El medio ya está registrado"
        );
        registry.active.insert_after(asset.clone(), || {
            file.persist_noclobber(target)?;
            Ok(())
        })?;
        Ok(asset)
    }

    pub(super) fn register_generated(&self, asset: Asset) -> Result<Asset> {
        let file = Path::new(&asset.path);
        ensure!(
            safe_id(&asset.id)
                && file.parent() == Some(&self.media_dir)
                && file.file_stem() == Some(asset.id.as_ref()),
            "Medio generado inválido"
        );
        let pending = tempfile::TempPath::try_from_path(&asset.path)?;
        let mut registry = self.registry.lock().unwrap();
        let asset = registry.register(asset)?;
        registry.active.temporary.insert(asset.id.clone(), pending);
        Ok(asset)
    }

    pub(super) fn import_one(&self, path: &Path) -> Result<Asset> {
        ensure!(
            media::EXTENSIONS.contains(&media::ext(path).as_str()),
            "Formato no admitido"
        );
        local_source(path)?.context("No se encontró el archivo")?;
        self.register(media::probe(&self.bin, path)?)
    }

    pub(super) fn project_lock(&self) -> Result<File> {
        let path = self
            .root
            .parent()
            .context("Carpeta de proyectos inválida")?
            .join(".cleave-projects-v1.lock");
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.lock()
            .context("No se pudo bloquear el guardado de proyectos")?;
        Ok(lock)
    }

    pub(super) fn save(&self, mut p: Project) -> Result<Value> {
        ensure!(
            p.id != DRAFT_ID,
            "Guardá la edición rápida como un proyecto nuevo"
        );
        self.authorize(&mut p)?;
        let _lock = self.project_lock()?;
        let expected = self.registry.lock().unwrap().revision_for(&p.id);
        let mut path = self.root.join(format!("{}.cleave", p.id));
        let conflict = changed_on_disk(&path, expected)?;
        if conflict {
            p.id = Uuid::new_v4().simple().to_string();
            p.name.push_str(
                self.language()
                    .pick(" (copia por conflicto)", " (conflict copy)"),
            );
            path = self.root.join(format!("{}.cleave", p.id));
        }
        let saved = write_project(&p, &path, !conflict && expected.is_some())?;
        let mut registry = self.registry.lock().unwrap();
        for a in &p.assets {
            if let Some(mut path) = registry.active.temporary.remove(&a.id) {
                path.disable_cleanup(true);
            }
        }
        registry.active.revision = Some(saved);
        registry.active.id = p.id.clone();
        Ok(if conflict {
            json!({"conflict":true, "id":p.id,"name":p.name})
        } else {
            json!(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn id() -> String {
        Uuid::new_v4().simple().to_string()
    }

    fn project() -> Project {
        Project {
            id: id(),
            name: "Proyecto".into(),
            notes: String::new(),
            ratio: 0.,
            canvas_short_side: None,
            master: 1.,
            assets: vec![],
            tracks: vec![],
            clips: vec![],
            markers: vec![],
        }
    }

    fn video(dir: &Path) -> Asset {
        serde_json::from_value(json!({
            "id":id(),"name":"video.mp4","path":dir.join("video.mp4"),"kind":"video","width":1920,"height":1080,
            "codec":"h264","bitrate":1000000,"fps":30.0,"duration":5.0,"audio":[],"bytes":7,"hdr":false
        })).unwrap()
    }

    fn studio(dir: &Path) -> Result<Arc<Studio>> {
        Ok(Arc::new(Studio::new(
            dir.join("bin"),
            dir.join("Proyectos"),
        )?))
    }

    fn open(s: &Studio, id: &str) -> Result<Project> {
        let result = s.open(id)?;
        s.activate(Activation {
            id: id.into(),
            token: result["token"].as_str().unwrap().into(),
        })?;
        Ok(serde_json::from_value(result["project"].clone())?)
    }

    #[test]
    fn draft_can_export_but_cannot_be_saved_opened_or_deleted() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let mut draft = project();
        draft.id = DRAFT_ID.to_owned();
        s.authorize(&mut draft)?;
        assert!(s.save(draft.clone()).is_err());
        assert_eq!(fs::read_dir(&s.root)?.count(), 0);
        let path = s.root.join(format!("{DRAFT_ID}.cleave"));
        fs::write(&path, serde_json::to_vec(&draft)?)?;
        assert!(s.open(DRAFT_ID).is_err());
        assert!(s.library()?["projects"].as_array().unwrap().is_empty());
        for id in [DRAFT_ID, "../video.mp4", ""] {
            let request = json!([{"id":id, "revision":"0000000000000000"}]);
            assert!(s
                .api("delete-projects", &serde_json::to_vec(&request)?)
                .is_err());
        }
        assert!(path.exists());
        Ok(())
    }

    #[test]
    fn bulk_deletion_checks_revisions_and_only_removes_confirmed_documents() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let mut original = project();
        original.name = "Sin título".to_owned();
        let source = s.register(video(dir.path()))?;
        fs::write(&source.path, b"content")?;
        original.assets.push(source.clone());
        s.save(original.clone())?;
        let second = project();
        s.save(second.clone())?;
        let selection = |s: &Studio| -> Result<Vec<Removal>> {
            Ok(serde_json::from_value(s.library()?["projects"].clone())?)
        };
        let stale = selection(&s)?;
        let b = studio(dir.path())?;
        let mut changed = open(&b, &second.id)?;
        changed.notes = "Cambios posteriores".into();
        b.save(changed)?;
        assert!(s.delete_projects(stale).is_err());
        let selected = selection(&s)?;
        assert_eq!(selected.len(), 2);
        let late = project();
        b.save(late.clone())?;
        let invalid = s.root.join("invalid.cleave");
        fs::write(&invalid, b"not a project")?;
        let result = s.delete_projects(selected)?;
        assert_eq!(result["deleted"].as_array().unwrap().len(), 2);
        assert_eq!(s.library()?["projects"][0]["id"], late.id);
        assert!(invalid.exists());
        assert_eq!(fs::read(source.path)?, b"content");
        Ok(())
    }

    #[test]
    fn closing_releases_only_unsaved_generated_files_and_resets_the_draft() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let reset = || {
            s.activate(Activation {
                id: DRAFT_ID.to_owned(),
                token: String::new(),
            })
        };
        reset()?;
        fs::create_dir_all(&s.media_dir)?;
        let make = || -> Result<Asset> {
            let mut a = video(dir.path());
            a.path = s
                .media_dir
                .join(format!("{}.mp4", a.id))
                .to_string_lossy()
                .into_owned();
            fs::write(&a.path, b"content")?;
            s.register_generated(a)
        };
        let temp = make()?;
        reset()?;
        assert!(!Path::new(&temp.path).exists());
        assert!(s.asset(&temp.id).is_err());
        let mut saved = project();
        let keep = make()?;
        saved.assets.push(keep.clone());
        s.save(saved.clone())?;
        let discard = make()?;
        reset()?;
        assert!(!Path::new(&discard.path).exists());
        assert!(Path::new(&keep.path).exists());
        assert_eq!(open(&s, &saved.id)?.assets[0].id, keep.id);
        Ok(())
    }

    #[test]
    fn accepts_only_local_ids() {
        assert!(!safe_id("../secret"));
        assert!(!safe_id(&"x".repeat(32)));
        assert!(safe_id(&"2ab3".repeat(8)));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_nonlocal_and_nonmedia_paths_before_io() {
        for invalid in [
            r"\\server\foo\video.mp4",
            r"\\?\UNC\server\share\a.mp4",
            r"\\.\device\a.mp4",
            r"C:video.mp4",
            r"C:\bar\..\video.mp4",
            r"C:\notes.txt",
            r"C:\doc.txt:video.mp4",
        ] {
            assert!(!local_path(Path::new(invalid)), "{invalid}");
        }
        assert!(local_path(Path::new(r"C:\videos\video.mp4")));
    }

    #[test]
    fn stale_save_creates_a_copy_then_updates_that_copy() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = studio(dir.path())?;
        let b = studio(dir.path())?;
        let mut original = project();
        original.assets.push(a.register(video(dir.path()))?);
        a.save(original.clone())?;
        let mut edited = open(&b, &original.id)?;
        original.notes = "Cambios de A".into();
        assert_eq!(a.save(original.clone())?, true);
        edited.notes = "Cambios de B".into();
        let result = b.save(edited.clone())?;
        assert_eq!(result["conflict"], true);
        edited.id = result["id"].as_str().unwrap().into();
        edited.name = result["name"].as_str().unwrap().into();
        assert_ne!(edited.id, original.id);
        assert_eq!(open(&a, &original.id)?.notes, original.notes);
        assert_eq!(open(&a, &edited.id)?.notes, edited.notes);
        edited.notes = "Nueva edición".into();
        assert_eq!(b.save(edited.clone())?, true);
        assert_eq!(open(&a, &edited.id)?.notes, edited.notes);
        assert_eq!(fs::read_dir(&a.root)?.count(), 2);
        Ok(())
    }

    #[test]
    fn simultaneous_saves_do_not_lose_an_edit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = studio(dir.path())?;
        let b = studio(dir.path())?;
        let mut first = project();
        a.save(first.clone())?;
        let mut second = open(&b, &first.id)?;
        first.name = "A".into();
        second.name = "B".into();
        let other = std::thread::spawn(move || b.save(second));
        let left = a.save(first)?;
        let right = other.join().unwrap()?;
        assert_ne!(left == true, right == true);
        let projects = a.library()?["projects"].as_array().unwrap().clone();
        assert_eq!(projects.len(), 2);
        for name in ["A", "B"] {
            assert!(projects
                .iter()
                .any(|p| p["name"].as_str().unwrap().starts_with(name)));
        }
        Ok(())
    }

    #[test]
    fn invalid_projects_do_not_register_assets_or_replace_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let mut p = project();
        let asset = video(dir.path());
        p.assets = vec![asset.clone(), asset.clone()];
        let path = s.root.join(format!("{}.cleave", p.id));
        let bytes = serde_json::to_vec(&p)?;
        fs::write(&path, &bytes)?;
        assert!(s.open(&p.id).is_err());
        assert!(s.asset(&asset.id).is_err());
        assert_eq!(fs::read(&path)?, bytes);
        p.assets.pop();
        p.assets[0].width = 0;
        assert!(validate(&p).is_err());
        p.assets[0] = asset;
        p.assets[0].path = "../wrong.mp4".into();
        assert!(validate(&p).is_err());
        File::create(&path)?.set_len(MAX_BYTES as u64 + 1)?;
        assert!(s.open(&p.id).is_err());
        assert_eq!(s.library()?["errors"].as_array().unwrap().len(), 1);
        Ok(())
    }

    #[test]
    fn validates_legacy_clips_and_track_references() -> Result<()> {
        let mut p = project();
        let track_id = id();
        p.tracks.push(serde_json::from_value(json!({
            "id":track_id, "kind":"text", "name":"Título", "gain":1, "muted":false, "locked":false
        }))?);
        let mut c: Clip = serde_json::from_value(json!({
            "id":id(), "group":"", "track":track_id, "asset":"", "stream":0,
            "start":0, "offset":0, "duration":4, "x":0.5, "y":0.5, "zoom":1,
            "fit":"contain", "crop":[0,0,0,0], "filter":"none", "blur":0,
            "gain":1, "text":"Título", "size":6, "color":"#ffffff", "box":false
        }))?;
        p.clips.push(c.clone());
        validate(&p)?;
        c.id = id();
        p.clips.push(c);
        assert!(validate(&p).is_err());
        p.clips[1].start = 4.;
        validate(&p)?;
        p.clips[1].track = id();
        assert!(validate(&p).is_err());
        Ok(())
    }

    #[test]
    fn an_existing_project_without_a_known_revision_is_never_replaced() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let p = project();
        let path = s.root.join(format!("{}.cleave", p.id));
        fs::write(&path, b"existing")?;
        assert_eq!(s.save(p)?["conflict"], true);
        assert_eq!(fs::read(&path)?, b"existing");
        Ok(())
    }

    #[test]
    fn registry_reuses_imports_and_keeps_undo_on_cancelled_open() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = studio(dir.path())?;
        let b = studio(dir.path())?;
        let first = a.register(video(dir.path()))?;
        for _ in 0..8 {
            assert_eq!(a.register(video(dir.path()))?.id, first.id);
        }
        assert_eq!(a.registry.lock().unwrap().active.known.len(), 1);
        let mut original = project();
        original.assets.push(first.clone());
        a.save(original.clone())?;
        original.assets.clear();
        a.save(original.clone())?;
        let other = project();
        b.save(other.clone())?;
        for _ in 0..4 {
            a.open(&other.id)?;
        }
        assert_eq!(a.registry.lock().unwrap().pending.len(), 2);
        assert_eq!(a.asset(&first.id)?.path, first.path);
        original.assets.push(first.clone());
        a.save(original)?;
        open(&a, &other.id)?;
        assert!(a.asset(&first.id).is_err());
        Ok(())
    }

    #[test]
    fn old_videos_only_refresh_dimensions_for_matching_files() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut a = video(dir.path());
        let mut probed = video(dir.path());
        (probed.width, probed.height) = (1080, 1920);
        probed.direct_compatible = true;
        let old_id = a.id.clone();
        assert!(!a.display_checked);
        reload_orientation(&mut a, 6, || panic!("changed file"));
        reload_orientation(&mut a, 7, || Ok(probed));
        assert!(a.display_checked && a.direct_compatible);
        assert_eq!(a.id, old_id);
        assert_eq!((a.width, a.height), (1080, 1920));
        reload_orientation(&mut a, 7, || panic!("already checked"));
        Ok(())
    }

    #[test]
    fn missing_originals_do_not_rewrite_legacy_documents() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = studio(dir.path())?;
        let mut p = project();
        p.assets.push(video(dir.path()));
        let path = s.root.join(format!("{}.cleave", p.id));
        let mut legacy = serde_json::to_value(&p)?;
        legacy["assets"][0]
            .as_object_mut()
            .unwrap()
            .remove("display_checked");
        let bytes = serde_json::to_vec_pretty(&legacy)?;
        fs::write(&path, &bytes)?;
        assert_eq!(s.open(&p.id)?["missing"], json!(["video.mp4"]));
        assert_eq!(fs::read(path)?, bytes);
        Ok(())
    }
}
