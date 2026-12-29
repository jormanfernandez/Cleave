//! Composition and export. Only numeric values and known filters enter the graph.
//! Media paths are passed as individual process arguments.

mod adapters;
mod graph;
mod passes;
mod plan;
mod process;
mod retry;
#[cfg(test)]
mod tests;
mod visual;

use crate::model::{Export, Preset, Project};
use adapters::Driver;
pub use adapters::Encoders;
use anyhow::{ensure, Context, Result};
pub(crate) use plan::Plan;
use std::{
    fs,
    ops::Range,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

pub fn estimate(
    encoders: &Encoders,
    project: &Project,
    preset: &Preset,
) -> Result<serde_json::Value> {
    let plan = Plan::new(project, preset)?;
    let mut value = serde_json::to_value(&plan)?;
    value["encoders"] = if preset.mode == "lossless" {
        serde_json::json!({"preferred": Driver::Cpu, "hardware": []})
    } else {
        encoders.options(&plan.codec, preset.mode == "target")
    };
    if preset.mode == "lossless" {
        value["bytes"] = serde_json::Value::Null;
        value["bitrate"] = serde_json::Value::Null;
    }
    Ok(value)
}

pub fn validate_encoder(encoders: &Encoders, request: &Export) -> Result<()> {
    let plan = Plan::new(&request.project, &request.preset)?;
    if plan.driver.is_some() {
        encoders.candidates(&plan.codec, plan.driver, request.preset.mode == "target")?;
    }
    Ok(())
}

pub(crate) fn title_data<'a>(req: &'a Export, clip: &crate::model::Clip) -> Result<&'a str> {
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

/// Short local proofs use the same layer order, cadence and audio mix as the MP4.
pub(crate) fn preview(
    bin: &Path,
    req: &Export,
    plan: &Plan,
    range: Range<u64>,
    width: u32,
    output: &Path,
    still: bool,
) -> Result<()> {
    use crate::worker::Bounded;
    let dir = tempfile::tempdir()?;
    let mut cmd = crate::media::command(&bin.join("ffmpeg.exe"));
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-abort_on",
        "empty_output_stream",
    ]);
    let path = if still {
        graph::VideoPath::VideoOnly
    } else {
        graph::VideoPath::Compose(None)
    };
    graph::compose(&mut cmd, req, plan, range, dir.path(), path)?;
    let scale = (width as f64 / plan.width as f64)
        .min(1920. / plan.height as f64)
        .min(1.);
    let even = |n| ((n as f64 * scale / 2.).round() as u32).max(1) * 2;
    cmd.args([
        "-s:v",
        &format!("{}x{}", even(plan.width), even(plan.height)),
        "-fps_mode:v",
        "passthrough",
    ]);
    if still {
        cmd.args(["-frames:v", "1", "-q:v", "2", "-pix_fmt", "yuvj420p"]);
    } else {
        cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "19",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-movflags",
            "+faststart",
        ]);
    }
    let result = cmd.arg(output).bounded(0, 120)?;
    ensure!(
        result.status.success() && output.metadata()?.len() > 0,
        "No se pudo componer la vista previa"
    );
    Ok(())
}

pub struct Progress {
    pub fraction: f64,
    pub phase: &'static str,
    pub engine: &'static str,
}

pub fn render(
    encoders: &Encoders,
    request: &Export,
    output: &Path,
    cancelled: &AtomicBool,
    progress: impl Fn(Progress),
) -> Result<String> {
    let plan = Plan::new(&request.project, &request.preset)?;
    ensure!(
        plan.frames > 0,
        "Agregá al menos un clip a la línea de tiempo"
    );
    ensure!(!output.exists(), "Ya existe un archivo en el destino");
    ensure!(!cancelled.load(Ordering::Relaxed), "Exportación cancelada");
    let parent = output.parent().context("Destino inválido")?;
    let temp = tempfile::Builder::new()
        .prefix("cleave-")
        .tempdir_in(parent)?;
    let stage = tempfile::NamedTempFile::new_in(temp.path())?;
    let render = Render {
        ffmpeg: &encoders.ffmpeg,
        request,
        plan,
        temp: temp.path(),
        output: stage.path(),
        cancelled,
    };
    let ranges = render.ranges()?;
    let engine = if ranges.len() == 1 && render.plan.can_copy(request) {
        render.run(&ranges, Driver::Cpu, true, &progress)?
    } else {
        let target = request.preset.mode == "target";
        let candidates = encoders.candidates(&render.plan.codec, render.plan.driver, target)?;
        retry::drivers(&candidates, cancelled, |driver| {
            if target && driver != Driver::Cpu {
                render.gpu_target(&ranges, driver, &progress)
            } else {
                render.run(&ranges, driver, false, &progress)
            }
        })?
    };
    ensure!(!cancelled.load(Ordering::Relaxed), "Exportación cancelada");
    let size = stage.as_file().metadata()?.len();
    ensure!(size > 0, "FFmpeg no generó datos");
    let result = format!(
        "{} × {} · {} · {} · AAC estéreo · {:.2} MB",
        render.plan.width,
        render.plan.height,
        render.plan.codec.to_uppercase(),
        engine,
        size as f64 / 1_000_000.
    );
    progress(Progress {
        fraction: 0.995,
        phase: "publishing",
        engine,
    });
    stage
        .persist_noclobber(output)
        .context("No se pudo guardar el MP4")?;
    progress(Progress {
        fraction: 1.,
        phase: "publishing",
        engine,
    });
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
    fn run(
        &self,
        ranges: &[Range<u64>],
        driver: Driver,
        copy: bool,
        progress: &impl Fn(Progress),
    ) -> Result<&'static str> {
        let multiple = ranges.len() > 1;
        let mut manifest = String::new();
        let seconds = self.plan.time(self.plan.frames);
        let direct = if driver != Driver::Cpu && !multiple && cfg!(windows) {
            self.direct_filters(driver)
        } else {
            None
        };
        let mut on_gpu = false;
        for (i, range) in ranges.iter().enumerate() {
            ensure!(
                !self.cancelled.load(Ordering::Relaxed),
                "Exportación cancelada"
            );
            let name = format!("part{i}.mp4");
            let part = self.temp.join(&name);
            let start = self.plan.time(range.start);
            let duration = self.plan.time(range.end - range.start);
            let report = |t: f64, phase| {
                let share = if multiple { 0.94 } else { 0.995 };
                progress(Progress {
                    fraction: share * (start + t.min(duration)) / seconds,
                    phase,
                    engine: if copy {
                        "Video sin recodificar"
                    } else {
                        driver.label()
                    },
                });
            };
            let segment = multiple.then_some(part.as_path());
            if self.request.preset.mode == "target" && driver == Driver::Cpu {
                self.two_pass(range.clone(), segment, report)?;
            } else {
                let phase = if copy { "copying" } else { "encoding" };
                on_gpu = self.encode(
                    range.clone(),
                    driver,
                    copy,
                    direct.as_deref(),
                    segment,
                    |t| report(t, phase),
                )?;
            }
            manifest.push_str(&format!("file '{name}'\nduration {duration:.9}\n"));
        }
        if multiple {
            self.join(manifest, |t| {
                progress(Progress {
                    fraction: 0.94 + 0.055 * (t / seconds).min(1.),
                    phase: "joining",
                    engine: driver.label(),
                })
            })?;
        }
        Ok(if copy {
            "Video sin recodificar"
        } else if on_gpu {
            driver.direct_label()
        } else {
            driver.label()
        })
    }

    fn direct_filters(&self, driver: Driver) -> Option<String> {
        let p = &self.request.project;
        let mut visuals = p.clips.iter().filter(|c| {
            p.tracks
                .iter()
                .any(|t| t.id == c.track && !t.muted && t.kind != "audio")
        });
        let c = visuals.next()?;
        let a = p.assets.iter().find(|a| a.id == c.asset)?;
        // On the 720p benchmark, software decoding fed AMF faster and avoided
        // quality dips with direct D3D11 surfaces. Keep hardware encoding.
        if self.request.preset.mode == "target"
            && driver == Driver::Amd
            && a.width.max(a.height) < 1920
        {
            return None;
        }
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
            || c.has_transitions()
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
        if self.request.preset.mode == "quality" || self.request.preset.scaler.is_some() {
            return None;
        }
        driver.scale(w, h)
    }

    fn encode(
        &self,
        range: Range<u64>,
        driver: Driver,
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
                    driver,
                    &self.request.preset.mode,
                    matches!(video, VideoPath::Direct(..)),
                );
            }
            process::output(&mut cmd, part.unwrap_or(self.output), part.is_some());
            process::run(cmd, self.cancelled, &report)
        };
        if copy {
            return attempt(VideoPath::Copy).map(|_| false);
        }
        retry::paths(driver, direct, self.cancelled, attempt)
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
