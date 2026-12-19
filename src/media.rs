use crate::model::{Asset, Audio};
use crate::worker::Bounded;
use crate::{
    storage::{Store, CAP, MIB},
    worker,
};
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};
use uuid::Uuid;

pub const EXTENSIONS: &[&str] = &[
    "mp4", "mov", "m4v", "mkv", "webm", "avi", "png", "jpg", "jpeg", "bmp", "webp", "mp3", "m4a",
    "wav", "aac", "ogg", "opus", "flac",
];

pub fn command(path: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c.stdin(Stdio::null()).stderr(Stdio::null());
    c
}

fn number(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|n| n.is_finite())
        .unwrap_or_default()
}

fn rate(v: &Value) -> Option<f64> {
    let (n, d) = v.as_str()?.split_once('/')?;
    let fps = n.parse::<f64>().ok()? / d.parse::<f64>().ok()?;
    (1.0..=240.0).contains(&fps).then_some(fps)
}

fn is_image(path: &Path, codec: &str) -> Result<bool> {
    let extension = ext(path);
    let valid = match extension.as_str() {
        "png" => matches!(codec, "png" | "apng"),
        "bmp" | "webp" => codec == extension,
        "jpeg" | "jpg" => codec == "mjpeg",
        _ => return Ok(false),
    };
    ensure!(
        valid,
        "El contenido no corresponde a la extensión de la imagen"
    );
    Ok(true)
}

pub fn probe(bin: &Path, path: &Path) -> Result<Asset> {
    ensure!(path.is_file(), "No se encontró el archivo.");
    let result = command(&bin.join("ffprobe.exe"))
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-show_entries",
            "format=duration,bit_rate:stream=codec_type,codec_name,channels,width,height,bit_rate,duration,r_frame_rate,avg_frame_rate,color_transfer,pix_fmt,color_space,color_range:stream_disposition=attached_pic:stream_tags=title:stream_side_data=rotation",
            "-of",
            "json",
            "-i",
        ])
        .arg(path)
        .bounded(1024*1024,30)
        .context("No se pudo ejecutar ffprobe")?;
    ensure!(result.status.success(), "Formato dañado o incompatible");
    let doc: Value = serde_json::from_slice(&result.stdout)?;
    let streams = doc["streams"].as_array().context("Sin pistas")?;
    let v = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let audio: Vec<_> = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .enumerate()
        .map(|(i, a)| Audio {
            codec: a["codec_name"].as_str().unwrap_or("").into(),
            label: a["tags"]["title"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| match a["channels"].as_u64().filter(|n| *n > 0) {
                    Some(channels) => format!("Audio {} · {channels} ch", i + 1),
                    None => format!("Audio {}", i + 1),
                }),
            bitrate: number(&a["bit_rate"]) as u64,
        })
        .collect();
    let first = v.unwrap_or(&Value::Null);
    let mut width = number(&first["width"]) as u32;
    let mut height = number(&first["height"]) as u32;
    let rotation = first["side_data_list"]
        .as_array()
        .and_then(|list| list.iter().find_map(|s| s["rotation"].as_i64()))
        .unwrap_or(0);
    if rotation.rem_euclid(180) == 90 {
        std::mem::swap(&mut width, &mut height)
    }
    let codec = first["codec_name"]
        .as_str()
        .or_else(|| audio.first().map(|a| a.codec.as_str()))
        .unwrap_or("");
    let image = is_image(path, codec)?;
    let kind = match (v.is_some(), image, audio.is_empty()) {
        (true, true, _) => "image",
        (true, _, _) => "video",
        (false, _, false) => "audio",
        _ => bail!("Sin video ni audio compatible"),
    };
    // FFprobe can report success and an inferred codec for a broken image.
    ensure!(
        !codec.is_empty() && (kind == "audio" || (width > 0 && height > 0)),
        "Formato dañado o incompatible"
    );
    let duration = number(&doc["format"]["duration"]).max(number(&first["duration"]));
    ensure!(image || duration > 0.0, "Duración desconocida");
    let bitrate = number(&first["bit_rate"]) as u64;
    let total = number(&doc["format"]["bit_rate"]) as u64;
    Ok(Asset {
        id: Uuid::new_v4().simple().to_string(),
        path: path.to_string_lossy().into_owned(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        kind: kind.into(),
        width,
        height,
        display_checked: true,
        direct_compatible: rotation == 0
            && first["pix_fmt"] == "yuv420p"
            && first["color_range"] == "tv"
            && first["color_space"] == "bt709"
            && first["color_transfer"] == "bt709",
        codec: codec.into(),
        bitrate: if kind == "video" && bitrate == 0 {
            total.saturating_sub(audio.iter().map(|a| a.bitrate).sum())
        } else if kind == "audio" {
            total
        } else {
            bitrate
        },
        fps: if kind == "video" {
            rate(&first["r_frame_rate"])
                .or_else(|| rate(&first["avg_frame_rate"]))
                .unwrap_or(30.)
        } else {
            0.
        },
        duration: if image { 5. } else { duration },
        audio,
        bytes: fs::metadata(path)?.len(),
        hdr: matches!(
            first["color_transfer"].as_str(),
            Some("smpte2084" | "arib-std-b67")
        ),
    })
}

pub fn ext(path: &Path) -> String {
    path.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
}

pub fn write_frame(bin: &Path, source: &Asset, time: f64, target: &fs::File) -> Result<()> {
    ensure!(
        source.kind == "video",
        "Elegí un video para extraer un fotograma"
    );
    ensure!(
        (0.0..source.duration).contains(&time),
        "Tiempo fuera del video"
    );
    ensure!(Path::new(&source.path).is_file(), "Falta el video original");

    // Keep the pre-roll after seeking. Rounding PTS up makes the sample at
    // zero select the last frame at or before the requested instant, even at VFR.
    let result = command(&bin.join("ffmpeg.exe"))
        .args(["-nostdin", "-v", "error", "-protocol_whitelist", "file"])
        .args(["-ss", &format!("{time:.6}"), "-noaccurate_seek", "-i"])
        .arg(&source.path)
        .args(["-map", "0:V:0", "-vf", "fps=1:start_time=0:round=up"])
        .args([
            "-frames:v",
            "1",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdout(target.try_clone()?)
        .bounded(0, 60)
        .context("No se pudo iniciar FFmpeg")?;
    ensure!(
        result.status.success() && target.metadata()?.len() > 0,
        "No se pudo extraer el fotograma de {}",
        source.name
    );
    Ok(())
}

pub fn mime(path: &Path) -> &'static str {
    match ext(path).as_str() {
        "mp4" | "mov" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "bmp" => "image/bmp",
        "webp" => "image/webp",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

pub struct Cache {
    pub store: Store,
    slots: [Mutex<()>; 4],
}

#[derive(serde::Deserialize)]
pub struct PeakRequest {
    pub id: String,
    stream: usize,
    block: u32,
}

// Reduce 10 ms of 12 kHz signed mono PCM to one unsigned peak. Work only on
// the visible minute so zooming into an hour-long capture stays inexpensive.
fn envelope(pcm: &[u8]) -> Vec<u8> {
    pcm.chunks(240)
        .map(|chunk| {
            let peak = chunk
                .as_chunks::<2>()
                .0
                .iter()
                .map(|s| i16::from_le_bytes(*s).unsigned_abs())
                .max()
                .unwrap_or(0);
            (peak / 128).min(255) as u8
        })
        .collect()
}

impl Cache {
    pub fn new(base: &Path) -> Result<Self> {
        Ok(Self {
            store: Store::new(base)?,
            slots: Default::default(),
        })
    }
    pub fn peaks(&self, bin: &Path, a: &Asset, req: &PeakRequest) -> Result<Vec<u8>> {
        let from = u64::from(req.block) * 60;
        ensure!(
            req.stream < a.audio.len() && (from as f64) < a.duration,
            "Pista o tiempo inválido"
        );
        let _guard = self.slots[3].lock().unwrap();
        let result = command(&bin.join("ffmpeg.exe"))
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-ss",
                &from.to_string(),
                "-t",
                "60",
                "-i",
            ])
            .arg(&a.path)
            .args([
                "-map",
                &format!("0:a:{}", req.stream),
                "-vn",
                "-af",
                "aresample=12000:async=1:first_pts=0",
                "-ac",
                "1",
                "-t",
                "60",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .bounded(1_500_000, 60)?;
        ensure!(result.status.success(), "No se pudo leer el audio");
        Ok(envelope(&result.stdout))
    }
    pub fn get(&self, bin: &Path, a: &Asset, kind: &str) -> Result<PathBuf> {
        let source = Path::new(&a.path);
        ensure!(source.is_file(), "Falta el archivo original");
        if kind == "media" {
            return Ok(source.into());
        }
        let mut cmd = command(&bin.join("ffmpeg.exe"));
        cmd.args([
            "-nostdin",
            "-y",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-i",
        ])
        .arg(source);
        let (name, slot) = match kind {
            "thumb" => {
                cmd.args([
                    "-frames:v",
                    "1",
                    "-vf",
                    "scale=224:140:force_original_aspect_ratio=decrease",
                    "-q:v",
                    "4",
                    "-update",
                    "1",
                ]);
                ("thumb.jpg".to_string(), 0)
            }
            "proxy" => {
                cmd.args(["-map","0:v:0","-an","-vf","scale=1280:720:force_original_aspect_ratio=decrease:force_divisible_by=2,fps=30","-c:v","libx264","-preset","veryfast","-crf","22","-pix_fmt","yuv420p","-threads","4"]);
                ("preview.mp4".to_string(), 1)
            }
            _ => {
                let i: usize = kind
                    .strip_prefix("audio-")
                    .context("Recurso inválido")?
                    .parse()?;
                ensure!(i < a.audio.len(), "Pista inexistente");
                cmd.args([
                    "-vn",
                    "-map",
                    &format!("0:a:{i}"),
                    "-af",
                    "aresample=async=1:first_pts=0",
                    "-ac",
                    "2",
                    "-ar",
                    "48000",
                    "-c:a",
                    "aac",
                    "-b:a",
                    "192k",
                ]);
                (format!("{i}.m4a"), 2)
            }
        };
        let dest = self.store.path().join(format!("{}-{name}", a.id));
        if self.store.touch(&dest) {
            return Ok(dest);
        }
        let _guard = self.slots[slot].lock().unwrap();
        if !self.store.touch(&dest) {
            let tmp = dest.with_file_name(format!("work-{name}"));
            let want = match slot {
                0 => MIB,
                1 => ((a.duration * 425_000.) as u64)
                    .saturating_add(4 * MIB)
                    .min(CAP - 64 * MIB),
                _ => ((a.duration * 26_000.) as u64).saturating_add(MIB),
            };
            let space = self.store.reserve(want)?;
            let _partial = worker::Partial(tmp.clone());
            if slot == 1 {
                let rate = (space.limit as f64 * 7.0 / a.duration).min(3_000_000.) as u64;
                ensure!(
                    rate >= 300_000,
                    "La vista compatible de este video superaría 1 GiB"
                );
                cmd.args([
                    "-maxrate",
                    &rate.to_string(),
                    "-bufsize",
                    &(rate * 2).to_string(),
                ]);
            }
            cmd.args(["-fs", &(space.limit - 65536).to_string()])
                .arg(&tmp);
            let res = cmd.bounded(0, if slot == 0 { 30 } else { 3600 })?;
            ensure!(
                res.status.success(),
                "No se pudo preparar la vista previa de {}",
                a.name
            );
            space.publish(&tmp, &dest)?;
        }
        Ok(dest)
    }
}

pub fn byte_range(header: Option<&str>, len: u64) -> Option<(u64, u64)> {
    if len == 0 {
        return None;
    }
    let Some(header) = header else {
        return Some((0, len - 1));
    };
    let (from, to) = header.strip_prefix("bytes=")?.split_once('-')?;
    let first = if from.is_empty() {
        len.saturating_sub(to.parse().ok()?)
    } else {
        from.parse().ok()?
    };
    let last = if to.is_empty() || from.is_empty() {
        len - 1
    } else {
        to.parse::<u64>().ok()?.min(len - 1)
    };
    (first <= last).then_some((first, last))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measures_peaks_including_negative_full_scale() {
        let mut pcm = vec![0; 720];
        pcm[240..242].copy_from_slice(&i16::MIN.to_le_bytes());
        pcm[718..720].copy_from_slice(&16384i16.to_le_bytes());
        assert_eq!(envelope(&pcm), [0, 255, 128]);
    }
    #[test]
    fn seeks_in_large_recordings() {
        assert_eq!(
            byte_range(Some("bytes=9000000000-"), 12000000000),
            Some((9000000000, 11999999999))
        );
        assert_eq!(byte_range(Some("bytes=-2"), 9), Some((7, 8)));
        assert_eq!(byte_range(Some("bytes=42-"), 9), None);
        assert_eq!(byte_range(Some("bytes=1-44"), 9), Some((1, 8)));
    }
}
