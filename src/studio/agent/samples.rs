//! Source analysis writes only to private, bounded batches under --output-dir.
use super::{fail, media, parse, Asset, Session};
use crate::{storage::MIB, worker::Bounded};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

pub(super) const MAX_FRAMES: usize = 48;
pub(super) const QUOTA: u64 = 512 * MIB;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inspect {
    #[serde(default)]
    media: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sample {
    #[serde(default)]
    media: Value,
    #[serde(default)]
    from: f64,
    to: Option<f64>,
    times: Option<Vec<f64>>,
    step: Option<f64>,
    fps: Option<f64>,
    width: Option<u32>,
    crop: Option<[f64; 4]>,
    #[serde(default)]
    audio: bool,
    #[serde(default)]
    stream: usize,
    sheet: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Extract {
    #[serde(default)]
    media: Value,
    format: String,
    name: String,
    time: Option<f64>,
    from: Option<f64>,
    to: Option<f64>,
    #[serde(default)]
    stream: usize,
}

impl Session {
    pub(super) fn media_command(&mut self, op: &str, args: Value) -> Result<Value> {
        match op {
            "media.inspect" => {
                let req: Inspect = parse(args)?;
                Ok(json!(self.source(&req.media)?))
            }
            "media.export" => self.extract(parse(args)?),
            "media.sample" => self.sample(parse(args)?),
            _ => unreachable!(),
        }
    }

    fn extract(&mut self, req: Extract) -> Result<Value> {
        let a = self.source(&req.media)?;
        let original = media::ext(Path::new(&a.path));
        let ext = match req.format.as_str() {
            "original" => &original,
            "png" | "wav" | "mp4" => &req.format,
            _ => return fail("INVALID_REQUEST", "Use original, png, wav o mp4"),
        };
        let target = self.files.artifact(&req.name, ext)?;
        let mut file = tempfile::Builder::new()
            .suffix(&format!(".{ext}"))
            .tempfile_in(self.files.directory()?)?;
        match req.format.as_str() {
            "original" => {
                ensure!(
                    req.time.is_none() && req.from.is_none() && req.to.is_none() && req.stream == 0,
                    "La copia original es completa"
                );
                let bytes = std::io::copy(&mut fs::File::open(&a.path)?, file.as_file_mut())?;
                ensure!(bytes == a.bytes, "Cambió el tamaño del medio");
            }
            "png" => {
                ensure!(
                    req.from.is_none() && req.to.is_none() && req.stream == 0,
                    "Use time para PNG"
                );
                media::write_frame(&self.studio.bin, &a, req.time.unwrap_or(0.), file.as_file())?;
            }
            _ => {
                ensure!(req.time.is_none(), "Use from y to para intervalos");
                let range = interval(&a, req.from.unwrap_or(0.), req.to)?;
                let ffmpeg = self.studio.bin.join("ffmpeg.exe");
                if req.format == "wav" {
                    sound(&ffmpeg, &a, range, req.stream, file.path())?;
                } else {
                    ensure!(
                        req.stream == 0 && a.kind == "video",
                        "Se requiere video con el audio predeterminado"
                    );
                    let mut cmd = segment(&ffmpeg, &a, range);
                    cmd.args([
                        "-map",
                        "0:V:0",
                        "-map",
                        "0:a:0?",
                        "-c:v",
                        "libx264",
                        "-preset",
                        "veryfast",
                        "-crf",
                        "18",
                        "-pix_fmt",
                        "yuv420p",
                        "-c:a",
                        "aac",
                        "-b:a",
                        "192k",
                        "-movflags",
                        "+faststart",
                        "-f",
                        "mp4",
                    ]);
                    run(&mut cmd, file.path(), 600)?;
                }
            }
        }
        let kind = match req.format.as_str() {
            "png" => "image",
            "wav" => "audio",
            _ => &a.kind,
        };
        let result = self.studio.publish_asset(file, &target, kind)?;
        self.assets.push(result.clone());
        Ok(json!({"path":target,"bytes":result.bytes,"media":result.id,"asset":result}))
    }

    pub(super) fn start_batch(&self) -> Result<TempDir> {
        ensure!(self.sampled_bytes < QUOTA, "Límite de muestras por sesión");
        Ok(tempfile::Builder::new()
            .prefix("cleave-review-")
            .tempdir_in(self.files.directory()?)?)
    }

    pub(super) fn keep_batch(&mut self, batch: TempDir) -> Result<()> {
        let mut bytes = 0;
        for entry in fs::read_dir(batch.path())? {
            bytes += entry?.metadata()?.len();
        }
        if bytes == 0 || self.sampled_bytes + bytes > QUOTA {
            return fail("LIMIT", "Se excedió el espacio de muestras");
        }
        self.sampled_bytes += bytes;
        let _ = batch.keep();
        Ok(())
    }

    fn sample(&mut self, opts: Sample) -> Result<Value> {
        let asset = self.source(&opts.media)?;
        let batch = self.start_batch()?;
        let root = batch.path();
        let ffmpeg = self.studio.bin.join("ffmpeg.exe");
        let width = opts.width.unwrap_or(480);
        let mut frames = Vec::new();
        let mut stamps = Vec::new();
        let (times, next) = if asset.kind == "audio" {
            ensure!(
                opts.audio && opts.times.is_none() && opts.crop.is_none(),
                "Para audio indique audio=true y un intervalo"
            );
            (Vec::new(), None)
        } else {
            opts.schedule(&asset)?
        };
        let mut audio = None;
        if opts.audio {
            let range = interval(&asset, opts.from, next.or(opts.to))?;
            ensure!(
                range.1 - range.0 <= 120.0,
                "Las muestras de audio admiten hasta 120 s"
            );
            let path = root.join("audio.wav");
            sound(&ffmpeg, &asset, range, opts.stream, &path)?;
            audio = Some(json!({"from":range.0,"to":range.1,"path":path}));
        }
        if asset.kind != "audio" {
            let filter = filter(&asset, opts.crop, width)?;
            for time in times {
                let path = frame_file(root, frames.len());
                let actual = capture(&ffmpeg, &asset, time, &filter, &path)?;
                stamps.push(actual);
                frames.push(json!({"requested":time,"time":actual,"path":path}));
            }
        }
        let sheet = sheet(&ffmpeg, root, &stamps, width, opts.sheet)?;
        let result =
            json!({"frames":frames,"sheet":sheet,"audio":audio,"next":next,"directory":root});
        self.keep_batch(batch)?;
        Ok(result)
    }
}

fn interval(a: &Asset, from: f64, to: Option<f64>) -> Result<(f64, f64)> {
    let end = to.unwrap_or(a.duration);
    ensure!(
        from >= 0. && end > from && end <= a.duration + 1e-6,
        "Intervalo fuera del medio"
    );
    Ok((from, end))
}

impl Sample {
    fn schedule(&self, asset: &Asset) -> Result<(Vec<f64>, Option<f64>)> {
        if let Some(times) = &self.times {
            ensure!(
                self.step.is_none()
                    && self.fps.is_none()
                    && !self.audio
                    && self.to.is_none()
                    && self.from == 0.,
                "Use times solo para fotogramas individuales"
            );
            ensure!(
                (1..=MAX_FRAMES).contains(&times.len())
                    && times.iter().all(|&t| (0.0..asset.duration).contains(&t)),
                "Cantidad o tiempo de muestras inválido"
            );
            return Ok((times.clone(), None));
        }
        if asset.kind == "image" {
            return Ok((vec![0.], None));
        }
        let (from, to) = interval(asset, self.from, self.to)?;
        ensure!(
            self.step.is_none() || self.fps.is_none(),
            "Elija step o fps"
        );
        let step = self
            .step
            .or_else(|| self.fps.map(|fps| 1. / fps))
            .unwrap_or(((to - from) / 12.).max(1. / asset.fps));
        ensure!(
            step.is_finite() && step >= 1. / 240.,
            "Cadencia de muestreo inválida"
        );
        let mut times: Vec<_> = (0..=MAX_FRAMES)
            .map(|i| from + step * i as f64)
            .take_while(|t| *t < to - 1e-9)
            .collect();
        let next = if times.len() > MAX_FRAMES {
            times.pop()
        } else {
            None
        };
        Ok((times, next))
    }
}

fn filter(a: &Asset, crop: Option<[f64; 4]>, width: u32) -> Result<String> {
    ensure!((64..=1920).contains(&width), "Ancho fuera de 64–1920");
    let [x, y, w, h] = crop.unwrap_or([0., 0., 1., 1.]);
    ensure!(
        x >= 0. && y >= 0. && w > 0. && h > 0. && x + w <= 1.0000001 && y + h <= 1.0000001,
        "Recorte inválido"
    );
    let px = |n: f64, total: u32| (n * total as f64).round() as u32;
    let (left, top) = (px(x, a.width), px(y, a.height));
    let (cw, ch) = (
        px(w, a.width).min(a.width - left),
        px(h, a.height).min(a.height - top),
    );
    ensure!(cw >= 2 && ch >= 2, "Recorte demasiado pequeño");
    Ok(format!("crop={cw}:{ch}:{left}:{top}:exact=1,scale={width}:1920:force_original_aspect_ratio=decrease:force_divisible_by=2,format=yuvj420p"))
}

fn capture(ffmpeg: &Path, a: &Asset, time: f64, filter: &str, path: &Path) -> Result<f64> {
    let us = (time * 1e6).round() as i64;
    let mut cmd = media::command(ffmpeg);
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-ss",
        &format!("{us}us"),
        "-noaccurate_seek",
        "-copyts",
        "-start_at_zero",
        "-i",
    ])
    .arg(&a.path);
    // Preserve original PTS before sampling the frame already visible at the requested instant.
    let filters=format!("settb=1/1000000,metadata=mode=add:key=sample:value=1,metadata=mode=print:key=sample:file=-,setpts=PTS-{us},fps=30:start_time=0:round=up,{filter}");
    let info = cmd
        .args([
            "-map",
            "0:V:0",
            "-an",
            "-vf",
            &filters,
            "-frames:v",
            "1",
            "-q:v",
            "2",
            "-fps_mode",
            "passthrough",
        ])
        .arg(path)
        .bounded(1024 * 1024, 60)?;
    ensure!(
        info.status.success() && path.is_file(),
        "No se pudo leer la muestra a {time:.3} s"
    );
    let text = std::str::from_utf8(&info.stdout)?;
    let mut pts = text.lines().filter_map(|line| {
        line.split_once("pts:")?
            .1
            .split_whitespace()
            .next()?
            .parse::<i64>()
            .ok()
    });
    let actual = pts
        .clone()
        .filter(|t| *t <= us)
        .max()
        .or_else(|| pts.next())
        .context("Falta PTS")?;
    Ok(actual as f64 / 1e6)
}

fn segment(ffmpeg: &Path, a: &Asset, (from, to): (f64, f64)) -> Command {
    let mut cmd = media::command(ffmpeg);
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-xerror",
        "-y",
        "-protocol_whitelist",
        "file",
        "-ss",
        &format!("{from:.6}"),
        "-i",
    ])
    .arg(&a.path)
    .args([
        "-t",
        &format!("{:.6}", to - from),
        "-map_metadata",
        "-1",
        "-map_chapters",
        "-1",
    ]);
    cmd
}

fn sound(ffmpeg: &Path, a: &Asset, range: (f64, f64), stream: usize, path: &Path) -> Result<()> {
    ensure!(stream < a.audio.len(), "Falta la pista de audio");
    let mut cmd = segment(ffmpeg, a, range);
    cmd.args([
        "-vn",
        "-map",
        &format!("0:a:{stream}"),
        "-af",
        "aresample=48000:async=1:first_pts=0,apad",
        "-ac",
        "2",
        "-ar",
        "48000",
        "-c:a",
        "pcm_s16le",
        "-f",
        "wav",
    ]);
    run(&mut cmd, path, 120)
}

fn run(cmd: &mut Command, path: &Path, seconds: u64) -> Result<()> {
    let output = cmd.arg(path).bounded(0, seconds)?;
    ensure!(
        output.status.success() && path.metadata()?.len() > 0,
        "FFmpeg no generó la muestra"
    );
    Ok(())
}

pub(super) fn frame_file(root: &Path, index: usize) -> PathBuf {
    root.join(format!("frame-{index:03}.jpg"))
}

pub(super) fn sheet(
    ffmpeg: &Path,
    root: &Path,
    times: &[f64],
    width: u32,
    enabled: Option<bool>,
) -> Result<Option<PathBuf>> {
    if times.len() < 2 || !enabled.unwrap_or(true) {
        return Ok(None);
    }
    let columns = times.len().min(4);
    let rows = times.len().div_ceil(columns);
    let size = width.clamp(160, 480);
    let mut filter=format!("scale={size}:{size}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad=iw:ih+24");
    for (i, t) in times.iter().enumerate() {
        filter.push_str(&format!(",drawtext=font=Consolas:fontsize=15:fontcolor=white:text='{t:.3} s':x=5:y=h-19:enable='eq(n,{i})'"));
    }
    filter.push_str(&format!(",tile={columns}x{rows}:padding=2,format=yuvj420p"));
    let mut cmd = media::command(ffmpeg);
    cmd.current_dir(root).args([
        "-nostdin",
        "-v",
        "error",
        "-framerate",
        "1",
        "-i",
        "frame-%03d.jpg",
        "-vf",
        &filter,
        "-frames:v",
        "1",
        "-q:v",
        "2",
    ]);
    let path = root.join("sheet.jpg");
    run(&mut cmd, &path, 60)?;
    Ok(Some(path))
}
