use super::adapters::Driver;
use crate::model::{Asset, Export, Preset, Project};
use anyhow::{bail, ensure, Result};
use serde::Serialize;

pub(super) const AUDIO_RATE: u64 = 192_000;
pub(super) const SAMPLE_RATE: f64 = 48_000.0;

#[derive(Clone, Serialize)]
pub(crate) struct Plan {
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub bitrate: u64,
    pub bytes: u64,
    pub fps: f64,
    #[serde(skip)]
    pub frames: u64,
    #[serde(skip)]
    pub(super) driver: Option<Driver>,
    #[serde(skip)]
    pub(super) scaler: &'static str,
}

impl Plan {
    pub fn new(project: &Project, preset: &Preset) -> Result<Self> {
        let driver = encoder(preset)?;
        let scaler = scale_filter(preset)?;
        let video = project.assets.iter().find(|a| a.kind == "video");
        let source = video.or_else(|| project.assets.iter().find(|a| a.kind == "image"));
        let (width, height) = dimensions(project, source, preset)?;
        let fps = video.map(|v| v.fps).filter(|&f| f > 0.).unwrap_or(30.);
        ensure!(
            (1.0..=240.0).contains(&fps),
            "Frecuencia de video fuera del rango de 1 a 240 fps"
        );
        let codec = match preset.codec.as_str() {
            "auto" if preset.mode == "lossless" => "h264",
            "auto" => match video.map(|a| a.codec.as_str()) {
                Some("av1") => "av1",
                Some("hevc" | "h265") => "hevc",
                _ => "h264",
            },
            "h264" | "hevc" | "av1" => &preset.codec,
            _ => bail!("Códec de salida no válido"),
        };
        ensure!(
            preset.mode != "lossless" || codec == "h264",
            "El video sin pérdida requiere H.264"
        );
        ensure!(
            (preset.mode == "target") == preset.target_mb.is_some(),
            "Revisa el tamaño objetivo en MB"
        );
        let duration = checked_duration(project)?;
        let frames = (duration * fps - 1e-6).ceil() as u64;
        let seconds = frames as f64 / fps;
        let (bitrate, bytes) = if let Some(mb) = preset.target_mb {
            size_budget(mb, seconds)?
        } else if preset.mode == "lossless" {
            // The exact size of a lossless stream is unknown until encoding.
            (0, 0)
        } else {
            let rate = target_rate(video, width, height, fps, codec, &preset.mode)?;
            (
                rate,
                ((rate + AUDIO_RATE) as f64 * seconds / 8.).round() as u64,
            )
        };
        Ok(Self {
            width,
            height,
            codec: codec.into(),
            bitrate,
            bytes,
            fps,
            frames,
            driver,
            scaler,
        })
    }

    pub fn time(&self, frames: u64) -> f64 {
        frames as f64 / self.fps
    }

    // Only the complete source is safe to copy. Cuts may start between keyframes.
    pub fn can_copy(&self, request: &Export) -> bool {
        let p = &request.project;
        let mut visible = p.clips.iter().filter(|c| {
            p.tracks
                .iter()
                .any(|t| t.id == c.track && !t.muted && t.kind != "audio")
        });
        let Some(c) = visible.next() else {
            return false;
        };
        let Some(a) = p.assets.iter().find(|a| a.id == c.asset) else {
            return false;
        };
        request.preset.encoder == "auto"
            && request.preset.mode == "balanced"
            && visible.next().is_none()
            && a.kind == "video"
            && !a.hdr
            && a.path.to_ascii_lowercase().ends_with(".mp4")
            && a.codec == self.codec
            && self.width == a.width
            && self.height == a.height
            && self.fps == a.fps
            && c.offset == 0.
            && c.start == 0.
            && c.duration == a.duration
            && p.clips
                .iter()
                .all(|other| other.start + other.duration <= a.duration + 1e-6)
            && c.blur == 0.
            && !c.has_transitions()
            && c.filter == "none"
            && c.x == 0.5
            && c.y == 0.5
            && c.zoom == 1.
            && c.stretch_x == 1.
            && c.stretch_y == 1.
            && c.crop == [0.; 4]
            && matches!(c.fit.as_str(), "contain" | "cover")
    }
}

fn checked_duration(project: &Project) -> Result<f64> {
    let mut duration = 0_f64;
    ensure!(
        (0.0..=4.).contains(&project.master)
            && project.tracks.iter().all(|t| (0.0..=4.).contains(&t.gain)),
        "Volumen fuera de rango"
    );
    for clip in &project.clips {
        ensure!(
            (0.0..=4.).contains(&clip.gain),
            "Volumen del clip fuera de rango"
        );
        ensure!(
            clip.start >= 0.
                && clip.offset >= 0.
                && clip.duration > 0.
                && (clip.start + clip.offset + clip.duration).is_finite(),
            "Tiempo de clip inválido"
        );
        duration = duration.max(clip.start + clip.duration);
    }
    ensure!(duration <= 86_400., "El proyecto supera las 24 horas");
    Ok(duration)
}

fn encoder(preset: &Preset) -> Result<Option<Driver>> {
    let driver = Driver::selection(&preset.encoder)?;
    if preset.mode == "lossless" {
        ensure!(
            matches!(driver, None | Some(Driver::Cpu)),
            "Este perfil requiere CPU"
        );
        return Ok(Some(Driver::Cpu));
    }
    Ok(driver)
}

fn scale_filter(preset: &Preset) -> Result<&'static str> {
    match preset.scaler.as_deref() {
        None | Some("lanczos") => Ok("lanczos+accurate_rnd"),
        Some("spline") => Ok("spline+accurate_rnd"),
        Some("neighbor") => Ok("neighbor"),
        _ => bail!("Filtro de escala inválido"),
    }
}

fn size_budget(mb: f64, seconds: f64) -> Result<(u64, u64)> {
    ensure!(
        mb.is_finite() && mb > 0. && seconds > 0.,
        "Revisa el tamaño objetivo en MB"
    );
    let bytes = mb * 1_000_000.;
    // Leave space for MP4 headers, sample tables and AAC. Encoders use whole kb/s.
    let rate = ((bytes * 0.985 - 2048.) * 8. / seconds - AUDIO_RATE as f64) / 1000.;
    ensure!(
        rate >= 64.,
        "El tamaño objetivo es demasiado pequeño para esta duración"
    );
    ensure!(
        rate <= 240_000.,
        "El tamaño objetivo supera el límite de 240 Mb/s"
    );
    Ok((rate.floor() as u64 * 1000, bytes.round() as u64))
}

// Match timeline.mjs even at odd-pixel boundaries after normalizing margins.
fn even(x: f64) -> u32 {
    ((x / 2. + 1e-8).round().max(1.) * 2.) as u32
}

fn dimensions(project: &Project, asset: Option<&Asset>, preset: &Preset) -> Result<(u32, u32)> {
    let resolution = preset.resolution;
    let ratio = project.ratio;
    ensure!(
        matches!(resolution, 0 | 720 | 1080 | 1440 | 2160),
        "Resolución desconocida"
    );
    ensure!(project.valid_canvas(), "Relación de aspecto inválida");
    let (w, h) = asset
        .filter(|a| a.width > 0 && a.height > 0)
        .map(|a| (a.width, a.height))
        .unwrap_or((1920, 1080));
    let ratio = if ratio == 0. {
        w as f64 / h as f64
    } else {
        ratio
    };
    let short = if resolution == 0 {
        project.canvas_short_side.unwrap_or(w.min(h) as f64)
    } else {
        resolution as f64
    };
    let (width, height) = match (preset.width, preset.height) {
        (None, None) if ratio >= 1. => (even(short * ratio), even(short)),
        (None, None) => (even(short), even(short / ratio)),
        _ if resolution != 0 => bail!("Elige una resolución o dimensiones personalizadas"),
        (Some(w), None) => (w, even(w as f64 / ratio)),
        (None, Some(h)) => (even(h as f64 * ratio), h),
        (Some(w), Some(h)) => {
            ensure!(
                even(w as f64 / ratio) == h || even(h as f64 * ratio) == w,
                "Las dimensiones deben mantener la proporción del lienzo"
            );
            (w, h)
        }
    };
    ensure!(
        width % 2 == 0 && height % 2 == 0,
        "El ancho y el alto deben ser pares"
    );
    ensure!(
        (2..=8192).contains(&width)
            && (2..=8192).contains(&height)
            && width * height <= 8192 * 4320,
        "Resolución fuera de rango. Elegí otra proporción o un tamaño menor"
    );
    Ok((width, height))
}

fn target_rate(
    video: Option<&Asset>,
    w: u32,
    h: u32,
    fps: f64,
    codec: &str,
    mode: &str,
) -> Result<u64> {
    let pixels = (w * h) as f64;
    let factor = match mode {
        "balanced" => 1.,
        "quality" => 1.55,
        "small" => 0.60,
        _ => bail!("Perfil de exportación inválido"),
    };
    let base = if let Some(v) = video.filter(|v| v.bitrate > 0 && v.width > 0 && v.height > 0) {
        // Detail and motion cost less than linearly when the pixel count changes.
        let scale = (pixels / (v.width as f64 * v.height as f64)).powf(0.75);
        let codec_factor = match (v.codec.as_str(), codec) {
            ("av1", "h264") => 1.6,
            ("av1", "hevc") => 1.15,
            ("hevc" | "h265", "h264") => 1.4,
            ("hevc" | "h265", "av1") => 0.88,
            ("h264", "av1") => 0.68,
            ("h264", "hevc") => 0.78,
            _ => 1.,
        };
        v.bitrate as f64 * scale * codec_factor
    } else {
        let bpp = match codec {
            "av1" => 0.065,
            "hevc" => 0.08,
            _ => 0.115,
        };
        pixels * fps * bpp
    };
    Ok((base * factor).round().clamp(128_000., 240_000_000.) as u64)
}
