use super::{fail, media};
use crate::{
    ingest,
    studio::{local_source, projects::safe_id},
};
use anyhow::{bail, ensure, Context, Result};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Files {
    pub inputs: Vec<PathBuf>,
    pub library: bool,
    pub project_id: Option<String>,
    output: Option<PathBuf>,
    directory: Option<PathBuf>,
}

impl Files {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self> {
        let mut files = Self::default();
        ensure!(
            args.next().is_some_and(|v| v == "--agent"),
            "Use --agent primero"
        );
        while let Some(flag) = args.next() {
            if flag == "--library" && !files.library {
                files.library = true;
                continue;
            }
            let value = args.next().context("Falta el valor del argumento")?;
            if flag == "--project-id" && files.project_id.is_none() {
                let id = value
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("ID inválido"))?;
                ensure!(safe_id(&id), "ID de proyecto inválido");
                files.project_id = Some(id);
                continue;
            }
            let path = PathBuf::from(value);
            ensure!(path.is_absolute(), "Use rutas absolutas");
            if flag == "--input" {
                ensure!(
                    files.inputs.len() < 4096,
                    "Demasiados medios en el proyecto"
                );
                files.inputs.push(path);
            } else if flag == "--output" && files.output.is_none() {
                files.output = Some(path);
            } else if flag == "--output-dir" && files.directory.is_none() {
                files.directory = Some(path);
            } else {
                bail!(
                    "Argumento desconocido o repetido: {}",
                    flag.to_string_lossy()
                );
            }
        }
        Ok(files)
    }

    pub fn directory(&self) -> Result<&Path> {
        let dir = self.directory.as_deref().context("Falta --output-dir")?;
        local_source(&dir.join("sample.png"))?;
        ensure!(dir.is_dir(), "La carpeta de salida debe existir");
        Ok(dir)
    }

    pub fn artifact(&self, name: &str, ext: &str) -> Result<PathBuf> {
        ensure!(
            ingest::supported_name(name)
                && !name.starts_with('.')
                && media::ext(Path::new(name)) == ext,
            "Nombre de salida inválido, se requiere un archivo .{ext}"
        );
        let stem = name
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_ascii_uppercase();
        ensure!(
            !matches!(
                stem.as_str(),
                "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
            ) && !(stem.len() == 4
                && (stem.starts_with("LPT") || stem.starts_with("COM"))
                && stem.as_bytes()[3].is_ascii_digit()),
            "Nombre de archivo reservado"
        );
        let path = self.directory()?.join(name);
        fresh(&path)?;
        Ok(path)
    }

    pub fn destination(&self, name: Option<&str>) -> Result<PathBuf> {
        if let Some(name) = name {
            ensure!(self.output.is_none(), "No combine name con --output");
            return self.artifact(name, "mp4");
        }
        let path = self
            .output
            .as_ref()
            .context("Falta --output o name con --output-dir")?;
        ensure!(media::ext(path) == "mp4", "El destino debe ser MP4");
        fresh(path)?;
        Ok(path.clone())
    }
}

fn fresh(path: &Path) -> Result<()> {
    local_source(path)?;
    ensure!(path.parent().is_some_and(Path::is_dir), "Carpeta inválida");
    if path.try_exists()? {
        return fail(
            "OUTPUT_EXISTS",
            "Elegí un nombre nuevo. Cleave protege los archivos existentes.",
        );
    }
    Ok(())
}
