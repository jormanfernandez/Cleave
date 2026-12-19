use super::{bind, fail, parse, Empty, Session};
use crate::{
    model::{Asset, Project},
    studio::projects,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Create {
    name: String,
    #[serde(default)]
    media: Value,
    #[serde(default)]
    empty: bool,
    project: Option<Project>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Add {
    #[serde(default)]
    media: Value,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Placement {
    #[serde(default, skip_serializing)]
    media: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    track: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration: Option<f64>,
    #[serde(default)]
    offset: f64,
    #[serde(default)]
    new_track: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Batch {
    items: Vec<Value>,
    #[serde(default)]
    dry_run: bool,
    exclusive: Option<bool>,
}

#[derive(Deserialize)]
struct Candidate {
    project: Project,
    #[serde(flatten)]
    report: serde_json::Map<String, Value>,
}

impl Session {
    pub(super) fn edit(&mut self, op: &str, args: Value) -> Result<Value> {
        match op {
            "project.create" => self.create(parse(args)?),
            "project.open" => {
                parse::<Empty>(args)?;
                self.open()
            }
            "project.save" => {
                parse::<Empty>(args)?;
                self.save()
            }
            "project.get" => {
                parse::<Empty>(args)?;
                Ok(json!({"project":self.current()?}))
            }
            "media.add" => {
                let input: Add = parse(args)?;
                let asset = self.source(&input.media)?;
                self.add(asset)
            }
            "media.insert" => self.insert(parse(args)?),
            "titles.apply" => self.apply(parse(args)?),
            _ => unreachable!(),
        }
    }

    fn create(&mut self, opts: Create) -> Result<Value> {
        ensure!(self.revision == 0, "Ya hay un proyecto activo");
        ensure!(
            !opts.name.trim().is_empty() && opts.name.chars().count() <= 120,
            "Nombre inválido"
        );
        let p = if let Some(mut p) = opts.project {
            ensure!(
                !opts.empty && opts.media.is_null(),
                "Use project sin media ni empty"
            );
            self.import()?;
            bind(&mut p, &self.assets)?;
            p.id = Uuid::new_v4().simple().to_string();
            p.name = opts.name;
            p
        } else {
            ensure!(
                !opts.empty || opts.media.is_null(),
                "No combine media y empty"
            );
            let asset = if opts.empty {
                None
            } else {
                Some(self.source(&opts.media)?)
            };
            self.canvas(json!({"action":"draft","name":opts.name,"asset":asset}))?
        };
        self.accept(p, false)
    }

    fn open(&mut self) -> Result<Value> {
        ensure!(self.revision == 0, "Ya hay un proyecto activo");
        let id = self
            .files
            .project_id
            .as_ref()
            .context("Falta --project-id")?;
        let path = self.studio.root.join(format!("{id}.cleave"));
        let (mut p, rev) = projects::read_file(&path)?;
        if !p.assets.is_empty() {
            self.import()?;
            bind(&mut p, &self.assets)?;
        }
        let value = self.accept(p, false)?;
        self.disk = Some(rev);
        Ok(value)
    }

    fn accept(&mut self, mut p: Project, dry: bool) -> Result<Value> {
        self.studio.authorize(&mut p)?;
        ensure!(
            serde_json::to_vec(&p)?.len() <= projects::MAX_BYTES,
            "El proyecto supera los 16 MiB"
        );
        let result = json!({"projectId":p.id,"name":p.name,"mediaCount":p.assets.len(),
            "clipCount":p.clips.len(),"dryRun":dry,"tracks":p.tracks});
        if !dry {
            self.draft = Some(p);
            self.revision += 1;
        }
        Ok(result)
    }

    fn save(&mut self) -> Result<Value> {
        if !self.files.library {
            return fail(
                "PERMISSION",
                "Inicie el agente con --library para guardar el proyecto",
            );
        }
        let p = self
            .draft
            .as_ref()
            .context("Falta project.create o project.open")?;
        ensure!(
            p.id != "0".repeat(32),
            "Use project.create para guardar un borrador con nombre"
        );
        let path = self.studio.root.join(format!("{}.cleave", p.id));
        let _guard = self.studio.project_lock()?;
        if projects::changed_on_disk(&path, self.disk)? {
            return fail(
                "REVISION_CONFLICT",
                "El proyecto cambió en disco. Vuelva a abrirlo en otra sesión.",
            );
        }
        let rev = projects::write_project(p, &path, self.disk.is_some())?;
        self.disk = Some(rev);
        Ok(json!({"projectId":p.id,"path":path,"diskRevision":format!("{rev:016x}")}))
    }

    fn add(&mut self, asset: Asset) -> Result<Value> {
        let mut project = self
            .draft
            .clone()
            .context("Falta project.create o project.open")?;
        let added = !project.assets.iter().any(|a| a.id == asset.id);
        if added {
            project.assets.push(asset.clone());
            self.accept(project, false)?;
        }
        Ok(json!({"asset":asset,"added":added}))
    }

    fn insert(&mut self, opts: Placement) -> Result<Value> {
        let asset = self.source(&opts.media)?;
        let project = self
            .draft
            .as_ref()
            .context("Falta project.create o project.open")?;
        let mut placement = serde_json::to_value(opts)?;
        placement["asset"] = json!(asset);
        self.change(
            json!({"action":"insert","project":project,"placement":placement}),
            false,
        )
    }

    fn apply(&mut self, batch: Batch) -> Result<Value> {
        ensure!(
            (1..=1000).contains(&batch.items.len()),
            "Se requieren entre 1 y 1000 títulos"
        );
        let project = self
            .draft
            .as_ref()
            .context("Falta project.create o project.open")?;
        self.change(
            json!({"action":"apply","project":project,"items":batch.items,
            "exclusive":batch.exclusive.unwrap_or(true)}),
            batch.dry_run,
        )
    }

    fn change(&mut self, request: Value, dry: bool) -> Result<Value> {
        let candidate: Candidate = self
            .canvas(request)
            .map_err(|e| super::Fault("INVALID_EDIT", e.to_string()))?;
        let mut result = self.accept(candidate.project, dry)?;
        result.as_object_mut().unwrap().extend(candidate.report);
        Ok(result)
    }
}
