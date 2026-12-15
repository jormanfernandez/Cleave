//! Composition and export. Only numeric values and known filters enter the graph.
//! Media paths are passed as individual process arguments.

mod graph;
mod plan;
mod process;
#[cfg(test)]
mod tests;
mod visual;

use crate::model::{Export, Preset, Project};
use anyhow::{ensure, Context, Result};
use plan::Plan;
use std::{
    fs,
    ops::Range,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub fn estimate(project: &Project, preset: &Preset) -> Result<serde_json::Value> {
    Ok(serde_json::to_value(Plan::new(project, preset)?)?)
}

fn title_data<'a>(req: &'a Export, clip: &crate::model::Clip) -> Result<&'a str> {
    let data = req.titles.get(&clip.id).context("Falta el título")?;
    let png = match data.strip_prefix('@') {
        Some(key) => req
            .titles
            .get(key)
            .context("Referencia de título inválida")?,
        None => data,
    };
    ensure!(!png.starts_with('@'), "Referencia de título circular");
    Ok(png)
}

pub fn render(
    ffmpeg: &Path,
    request: &Export,
    output: &Path,
    cancelled: &AtomicBool,
    progress: impl Fn(f64),
) -> Result<String> {
    let plan = Plan::new(&request.project, &request.preset)?;
    ensure!(
        plan.frames > 0,
        "Agregá al menos un clip a la línea de tiempo"
    );
    ensure!(!output.exists(), "Ya existe un archivo en el destino");
    let parent = output.parent().context("Destino inválido")?;
    let temp = tempfile::Builder::new()
        .prefix("cleave-")
        .tempdir_in(parent)?;
    let stage = tempfile::NamedTempFile::new_in(temp.path())?;
    let render = Render {
        ffmpeg,
        request,
        plan,
        temp: temp.path(),
        output: stage.path(),
        cancelled,
    };
    let hardware = request.preset.encoder != "cpu";
    let engine = render.run(hardware, &progress).or_else(|error| {
        let amf_failure = error.to_string().to_lowercase().contains("amf");
        if request.preset.encoder != "auto" || !amf_failure || cancelled.load(Ordering::Relaxed) {
            return Err(error);
        }
        render
            .run(false, &progress)
            .context("Fallaron el codificador AMD y la alternativa por CPU")
    })?;
    ensure!(!cancelled.load(Ordering::Relaxed), "Exportación cancelada");
    ensure!(
        stage.as_file().metadata()?.len() > 0,
        "FFmpeg no generó datos"
    );
    let result = format!(
        "{} × {} · {} · {} · AAC estéreo",
        render.plan.width,
        render.plan.height,
        render.plan.codec.to_uppercase(),
        engine
    );
    stage
        .persist_noclobber(output)
        .context("No se pudo guardar el MP4")?;
    progress(1.);
    Ok(result)
}

struct Render<'a> {
    ffmpeg: &'a Path,
    request: &'a Export,
    plan: Plan,
    temp: &'a Path,
    output: &'a Path,
    cancelled: &'a AtomicBool,
}

impl Render<'_> {
    fn run(&self, hardware: bool, progress: &impl Fn(f64)) -> Result<&'static str> {
        let ranges = self.ranges()?;
        let multiple = ranges.len() > 1;
        let copy = !multiple && self.plan.can_copy(self.request);
        let mut manifest = String::new();
        let seconds = self.plan.time(self.plan.frames);
        let direct = if hardware && !copy && !multiple && cfg!(windows) {
            self.direct_filters()
        } else {
            None
        };
        let mut on_gpu = false;
        for (i, range) in ranges.into_iter().enumerate() {
            ensure!(
                !self.cancelled.load(Ordering::Relaxed),
                "Exportación cancelada"
            );
            let name = format!("part{i}.mp4");
            let part = self.temp.join(&name);
            let start = self.plan.time(range.start);
            let duration = self.plan.time(range.end - range.start);
            let report = |t: f64| {
                let share = if multiple { 0.94 } else { 0.995 };
                progress(share * (start + t.min(duration)) / seconds);
            };
            on_gpu = self.encode(
                range,
                hardware,
                copy,
                direct.as_deref(),
                multiple.then_some(&part),
                report,
            )?;
            manifest.push_str(&format!("file '{name}'\nduration {duration:.9}\n"));
        }
        if multiple {
            self.join(manifest, |t| progress(0.94 + 0.055 * (t / seconds).min(1.)))?;
        }
        Ok(if copy {
            "Video sin recodificar"
        } else if on_gpu {
            "AMD AMF · D3D11 directo"
        } else if hardware {
            "AMD AMF"
        } else {
            "CPU"
        })
    }

    fn direct_filters(&self) -> Option<String> {
        let p = &self.request.project;
        let mut visuals = p.clips.iter().filter(|c| {
            p.tracks
                .iter()
                .any(|t| t.id == c.track && !t.muted && t.kind != "audio")
        });
        let c = visuals.next()?;
        let a = p.assets.iter().find(|a| a.id == c.asset)?;
        let (w, h) = (self.plan.width, self.plan.height);
        if visuals.next().is_some()
            || a.kind != "video"
            || a.hdr
            || !a.direct_compatible
            || !matches!(a.codec.as_str(), "av1" | "h264" | "hevc")
            || c.start != 0.
            || c.offset < 0.
            || c.duration + 1e-6
                < p.clips
                    .iter()
                    .map(|v| v.start + v.duration)
                    .fold(0., f64::max)
            || c.filter != "none"
            || c.blur != 0.
            || c.x != 0.5
            || c.y != 0.5
            || c.zoom != 1.
            || c.stretch_x != 1.
            || c.stretch_y != 1.
            || c.crop != [0.; 4]
            || !matches!(c.fit.as_str(), "contain" | "cover")
            || w > a.width
            || h > a.height
            || u64::from(a.width) * u64::from(h) != u64::from(a.height) * u64::from(w)
        {
            return None;
        }
        if (w, h) == (a.width, a.height) {
            return Some("setsar=1".into());
        }
        if self.request.preset.mode == "quality" {
            return None;
        }
        Some(format!("vpp_amf=w={w}:h={h}:scale_type=bicubic,setsar=1"))
    }

    fn encode(
        &self,
        range: Range<u64>,
        hardware: bool,
        copy: bool,
        direct: Option<&str>,
        part: Option<&Path>,
        report: impl Fn(f64),
    ) -> Result<bool> {
        use graph::VideoPath;
        let attempt = |video| {
            let mut cmd = process::command(self.ffmpeg);
            graph::compose(
                &mut cmd,
                self.request,
                &self.plan,
                range.clone(),
                self.temp,
                video,
            )?;
            if matches!(video, VideoPath::Copy) {
                cmd.args(["-c:v", "copy"]);
            } else {
                process::encode(
                    &mut cmd,
                    &self.plan,
                    hardware,
                    self.request.preset.mode == "quality",
                    matches!(video, VideoPath::Direct(_)),
                );
            }
            process::output(&mut cmd, part.unwrap_or(self.output), part.is_some());
            process::run(cmd, self.cancelled, &report)
        };
        if copy {
            return attempt(VideoPath::Copy).map(|_| false);
        }
        let accelerate = hardware && cfg!(windows);
        if let Some(filters) = direct {
            match attempt(VideoPath::Direct(filters)) {
                Ok(()) => return Ok(true),
                Err(e) if self.cancelled.load(Ordering::Relaxed) => return Err(e),
                Err(e) => {
                    let message = e.to_string().to_ascii_lowercase();
                    if ![
                        "d3d11",
                        "amf",
                        "hwaccel",
                        "hardware device",
                        "hwframe",
                        "device setup",
                        "formats supported",
                    ]
                    .iter()
                    .any(|k| message.contains(k))
                    {
                        return Err(e);
                    }
                }
            }
        }
        attempt(VideoPath::Compose { accelerate })
            .or_else(|error| {
                let message = error.to_string().to_ascii_lowercase();
                if !accelerate
                    || !["d3d11", "hwaccel", "device setup", "hardware device"]
                        .iter()
                        .any(|s| message.contains(s))
                {
                    return Err(error);
                }
                attempt(VideoPath::Compose { accelerate: false })
            })
            .map(|_| false)
    }

    fn join(&self, manifest: String, report: impl Fn(f64)) -> Result<()> {
        let file = self.temp.join("parts.ffconcat");
        fs::write(&file, manifest)?;
        let mut cmd = process::command(self.ffmpeg);
        cmd.args(["-f", "concat", "-safe", "1", "-i"])
            .arg(file)
            .args(["-map", "0:v:0", "-map", "0:a:0", "-c:v", "copy"]);
        process::output(&mut cmd, self.output, false);
        process::run(cmd, self.cancelled, report)
    }

    // Bound the number of simultaneously open 4K decoders on long edits.
    // Split only at clip boundaries and join encoded video without re-encoding.
    fn ranges(&self) -> Result<Vec<Range<u64>>> {
        let p = &self.request.project;
        let mut starts = Vec::new();
        for clip in &p.clips {
            let track = p
                .tracks
                .iter()
                .find(|t| t.id == clip.track)
                .context("Falta una pista")?;
            if track.muted {
                continue;
            }
            let first = (clip.start * self.plan.fps - 1e-6).ceil() as u64;
            let end = ((clip.start + clip.duration) * self.plan.fps - 1e-6).ceil() as u64;
            starts.push((first, end, if track.kind == "video" { 4 } else { 1 }));
        }
        starts.sort_unstable();
        let mut result = Vec::new();
        let mut start = 0;
        let mut active = Vec::new();
        let mut weight = 0;
        for (frame, end, cost) in starts {
            if weight + cost > 32 && frame > start && frame < self.plan.frames {
                result.push(start..frame);
                start = frame;
                active.retain(|&(stop, _)| stop > start);
                weight = active.iter().map(|&(_, w)| w).sum();
            }
            active.push((end, cost));
            weight += cost;
        }
        result.push(start..self.plan.frames);
        Ok(result)
    }
}
