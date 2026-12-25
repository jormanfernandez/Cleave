//! Private JSON Lines transport. Only the launcher grants file access.
mod editing;
mod files;
mod preview;
mod samples;
mod verify;

use crate::{
    media,
    model::{Asset, Export, Preset, Project},
    studio::{local_source, Studio},
};
use anyhow::{ensure, Context, Result};
use files::Files;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

const MAX_LINE: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
struct Fault(&'static str, String);
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
impl std::error::Error for Fault {}

fn fail<T>(code: &'static str, message: &str) -> Result<T> {
    Err(Fault(code, message.to_owned()).into())
}

fn parse<T: DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|e| Fault("INVALID_REQUEST", e.to_string()).into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderOptions {
    project: Option<Project>,
    preset: Option<Preset>,
    name: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize)]
struct Images {
    titles: HashMap<String, String>,
    regions: HashMap<String, [u32; 4]>,
    #[serde(default)]
    layout: Vec<Value>,
}

struct Session {
    studio: Arc<Studio>,
    home: PathBuf,
    files: Files,
    assets: Vec<Asset>,
    draft: Option<Project>,
    revision: u64,
    disk: Option<u64>,
    sampled_bytes: u64,
    last_export: Option<verify::Expected>,
}

impl Session {
    fn import(&mut self) -> Result<()> {
        if self.assets.is_empty() {
            ensure!(!self.files.inputs.is_empty(), "Falta --input");
            self.assets = self
                .files
                .inputs
                .iter()
                .map(|p| self.studio.import_one(p))
                .collect::<Result<_>>()?;
        }
        Ok(())
    }

    fn source(&mut self, selector: &Value) -> Result<Asset> {
        self.import()?;
        let asset = match selector {
            Value::Null if self.files.inputs.len() == 1 => self.assets.first(),
            Value::String(id) => self.assets.iter().find(|a| a.id == *id),
            _ => selector.as_u64().and_then(|n| self.assets.get(n as usize)),
        };
        let Some(asset) = asset else {
            return fail(
                "UNKNOWN_MEDIA",
                "Indique media con el índice de entrada o el ID importado",
            );
        };
        check_source(asset)?;
        Ok(asset.clone())
    }

    fn current(&mut self) -> Result<Project> {
        if let Some(p) = &self.draft {
            return Ok(p.clone());
        }
        let asset = self.source(&Value::Null)?;
        let p: Project = self.canvas(json!({"action":"draft","asset":asset}))?;
        self.draft = Some(p.clone());
        Ok(p)
    }

    fn canvas<T: DeserializeOwned>(&self, input: Value) -> Result<T> {
        #[cfg(windows)]
        {
            crate::window::canvas::request(&self.home, &self.studio.bin, input)
        }
        #[cfg(not(windows))]
        {
            let _ = input;
            anyhow::bail!("El lienzo requiere WebView2")
        }
    }

    fn prepare(&mut self, project: Option<Project>, preset: Option<Preset>) -> Result<Export> {
        let mut p = if let Some(mut project) = project {
            self.import()?;
            bind(&mut project, &self.assets)?;
            project
        } else {
            self.current()?
        };
        self.studio.authorize(&mut p)?;
        for asset in &p.assets {
            check_source(asset)?;
        }
        let preset = preset.unwrap_or_else(|| Preset {
            resolution: 0,
            width: None,
            height: None,
            scaler: None,
            target_mb: None,
            codec: "auto".into(),
            encoder: "auto".into(),
            mode: "balanced".into(),
        });
        Ok(Export {
            project: p,
            preset,
            titles: HashMap::new(),
            regions: HashMap::new(),
        })
    }

    fn images(&self, req: &mut Export, measure: bool) -> Result<Vec<Value>> {
        if !req.project.clips.iter().any(|c| c.asset.is_empty()) {
            return Ok(vec![]);
        }
        let plan = crate::render::Plan::new(&req.project, &req.preset)?;
        let images: Images = self.canvas(json!({
            "action":"images","project":req.project,"size":[plan.width, plan.height],"measure":measure
        }))?;
        req.titles = images.titles;
        req.regions = images.regions;
        Ok(images.layout)
    }

    fn export(&mut self, opts: RenderOptions) -> Result<Value> {
        if self.studio.busy() {
            return fail("BUSY", "Ya hay una exportación activa");
        }
        let out = self.files.destination(opts.name.as_deref())?;
        let mut req = self.prepare(opts.project, opts.preset)?;
        let expected = verify::Expected::new(&req, out.clone())?;
        self.images(&mut req, false)?;
        let job = self.studio.start(req, |_| Ok(Some(out)))?;
        self.last_export = Some(expected);
        Ok(job)
    }

    fn command(&mut self, op: &str, args: Value) -> Result<Value> {
        match op {
            "capabilities" => {
                parse::<Empty>(args)?;
                Ok(json!({
                    "version":env!("CARGO_PKG_VERSION"), "protocol":1,
                    "operations":["capabilities","import","draft","estimate","export","job","cancel","wait",
                      "media.inspect","media.sample","media.add","media.insert","media.export",
                      "project.create","project.open","project.get","project.save","project.preview",
                      "titles.apply","export.verify","describe"],
                    "inputs":self.files.inputs.len(),"library":self.files.library,
                    "limits":{"lineBytes":MAX_LINE,"frames":samples::MAX_FRAMES,"sampleBytes":samples::QUOTA}
                }))
            }
            "describe" => {
                parse::<Empty>(args)?;
                Ok(json!({"guide":include_str!("../../docs/MODO_AGENTE.md")}))
            }
            "import" => {
                parse::<Empty>(args)?;
                self.import()?;
                Ok(json!({"assets":self.assets}))
            }
            "draft" => {
                parse::<Empty>(args)?;
                Ok(json!(self.current()?))
            }
            "project.create" | "project.open" | "project.get" | "project.save" | "media.add"
            | "media.insert" | "titles.apply" => self.edit(op, args),
            "media.sample" | "media.inspect" | "media.export" => self.media_command(op, args),
            "project.preview" => self.preview(parse(args)?),
            "estimate" => {
                let opts: RenderOptions = parse(args)?;
                let req = self.prepare(opts.project, opts.preset)?;
                crate::render::estimate(&self.studio.encoders, &req.project, &req.preset)
            }
            "export" => self.export(parse(args)?),
            "job" | "cancel" | "wait" | "export.verify" => self.job_command(op, args),
            _ => fail("UNKNOWN_OPERATION", "Operación desconocida"),
        }
    }

    fn wait(&self) -> Result<Value> {
        while self.studio.busy() {
            thread::sleep(Duration::from_millis(100));
        }
        self.studio.api("job", b"null")
    }

    fn respond(&mut self, bytes: &[u8]) -> Value {
        let mut id = Value::Null;
        let mut execute = || -> Result<Value> {
            if bytes.len() as u64 > MAX_LINE {
                return fail("LIMIT", "Solicitud demasiado grande");
            }
            let mut fields: serde_json::Map<String, Value> = serde_json::from_slice(bytes)?;
            id = fields.remove("id").unwrap_or_default();
            let op = fields.remove("op").context("Falta op")?;
            if let Some(rev) = fields.remove("revision") {
                if rev.as_u64() != Some(self.revision) {
                    return fail("REVISION_CONFLICT", "La revisión de sesión cambió");
                }
            }
            self.command(
                op.as_str().context("op debe ser un texto")?,
                Value::Object(fields),
            )
        };
        match execute() {
            Ok(result) => json!({"id":id,"result":result,"revision":self.revision}),
            Err(e) => {
                let code = if let Some(fault) = e.downcast_ref::<Fault>() {
                    fault.0
                } else if e.is::<serde_json::Error>() {
                    "INVALID_REQUEST"
                } else if e.is::<std::io::Error>() {
                    "IO"
                } else {
                    "OPERATION_FAILED"
                };
                json!({"id":id,"code":code,"error":self.studio.language().error(&e),"revision":self.revision})
            }
        }
    }
}

fn check_source(asset: &Asset) -> Result<()> {
    let meta = local_source(Path::new(&asset.path))?.context("Falta el medio original")?;
    ensure!(meta.len() == asset.bytes, "Cambió el tamaño del medio");
    Ok(())
}

// A saved project can have different IDs. Only rebind known paths, never probe
// paths embedded in a client message or trust its media metadata.
fn bind(project: &mut Project, sources: &[Asset]) -> Result<()> {
    let allowed: HashMap<_, _> = sources.iter().map(|a| (&a.path, a)).collect();
    let mut ids = HashMap::new();
    for a in &mut project.assets {
        let asset = allowed.get(&a.path).context("Medio fuera de --input")?;
        ensure!(a.bytes == asset.bytes, "Cambió el tamaño del medio");
        ensure!(
            !a.id.is_empty() && ids.insert(a.id.clone(), asset.id.clone()).is_none(),
            "Medio duplicado"
        );
        *a = (*asset).clone();
    }
    for c in &mut project.clips {
        if !c.asset.is_empty() {
            c.asset = ids
                .get(&c.asset)
                .context("Referencia de clip inválida")?
                .clone();
        }
    }
    Ok(())
}

pub fn run(args: impl Iterator<Item = OsString>) -> Result<()> {
    let files = Files::parse(args)?;
    let (studio, home) = crate::studio()?;
    let mut session = Session {
        studio,
        home,
        files,
        assets: Vec::new(),
        draft: None,
        revision: 0,
        disk: None,
        sampled_bytes: 0,
        last_export: None,
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if (&mut input)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            break;
        }
        let reply = session.respond(&line);
        writeln!(output, "{reply}")?;
        output.flush()?;
        if line.len() as u64 > MAX_LINE {
            break;
        }
    }
    session.wait()?;
    Ok(())
}
