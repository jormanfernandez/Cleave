use super::{fail, media, parse, samples::MAX_FRAMES, Session};
use crate::{
    model::{Clip, Export, Preset, Project},
    render::{self, Plan},
    studio::local_source,
    worker::Bounded,
};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(super) struct Expected {
    file: PathBuf,
    project: Project,
    preset: Preset,
    plan: Plan,
    copy: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Query {
    job_id: Option<String>,
    #[serde(default)]
    check_audio: bool,
    #[serde(default)]
    check_titles: bool,
    #[serde(default)]
    offset: usize,
}

impl Session {
    pub(super) fn job_command(&self, op: &str, args: Value) -> Result<Value> {
        let q: Query = parse(args)?;
        let status = self.studio.job.lock().unwrap().clone();
        if q.job_id
            .as_ref()
            .is_some_and(|id| id.is_empty() || id != &status.job_id)
        {
            return fail("UNKNOWN_JOB", "El trabajo no corresponde a esta sesión");
        }
        match op {
            "job" => Ok(json!(status)),
            "wait" => self.wait(),
            "cancel" => self.studio.api("cancel", b"null"),
            "export.verify" => {
                if status.state != "done" {
                    return fail("NOT_READY", "El trabajo debe estar en done");
                }
                let expected = self
                    .last_export
                    .as_ref()
                    .context("Falta la referencia de exportación")?;
                let mut result = expected.check(&self.studio.bin, q.check_audio)?;
                result["jobId"] = json!(status.job_id);
                if q.check_titles {
                    let (checks, next) = expected.titles(self, q.offset)?;
                    if checks.iter().any(|v| v["matches"] != true) {
                        result["ok"] = json!(false);
                    }
                    result["titles"] = json!(checks);
                    result["next"] = json!(next);
                }
                Ok(result)
            }
            _ => unreachable!(),
        }
    }
}

impl Expected {
    pub fn new(req: &Export, file: PathBuf) -> Result<Self> {
        let plan = Plan::new(&req.project, &req.preset)?;
        Ok(Self {
            file,
            copy: plan.can_copy(req),
            plan,
            project: req.project.clone(),
            preset: req.preset.clone(),
        })
    }

    fn check(&self, bin: &Path, audio: bool) -> Result<Value> {
        let meta = local_source(&self.file)?.context("Falta el MP4")?;
        let output=media::command(&bin.join("ffprobe.exe")).args(["-v","error","-protocol_whitelist","file",
            "-show_entries","format=duration:stream=codec_type,codec_name,width,height,nb_frames,channels,sample_rate,duration,start_time,r_frame_rate",
            "-of","json","-i"]).arg(&self.file).bounded(1024*1024,30)?;
        ensure!(output.status.success(), "FFprobe no pudo leer el resultado");
        let info: Value = serde_json::from_slice(&output.stdout)?;
        let streams = info["streams"].as_array().context("Faltan streams")?;
        let video = streams
            .iter()
            .find(|s| s["codec_type"] == "video")
            .context("Falta video")?;
        let sound = streams
            .iter()
            .find(|s| s["codec_type"] == "audio")
            .context("Falta audio")?;
        let p = &self.plan;
        let duration = p.time(p.frames);
        let seconds = |v: &Value| {
            v.as_str()
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(-1.)
        };
        let close = |v: &Value| (seconds(v) - duration).abs() <= (1. / p.fps).max(0.024) + 1e-5;
        let frames = video["nb_frames"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok());
        let fps = video["r_frame_rate"]
            .as_str()
            .and_then(|s| s.split_once('/'))
            .and_then(|(n, d)| Some(n.parse::<f64>().ok()? / d.parse::<f64>().ok()?));
        let checks = json!({
            "dimensions":video["width"]==p.width && video["height"]==p.height,
            "codec":video["codec_name"]==p.codec,
            "duration":close(&video["duration"]) && close(&sound["duration"]) && close(&info["format"]["duration"]),
            "cadence":self.copy || (fps.is_some_and(|v|(v-p.fps).abs()<0.002) && frames==Some(p.frames)),
            "stereo":sound["channels"]==2 && sound["sample_rate"]=="48000" && sound["codec_name"]=="aac"
        });
        let ok = checks.as_object().unwrap().values().all(|v| v == true);
        let mut report = json!({"ok":ok,"checks":checks,"streams":streams,"bytes":meta.len(),"copied":self.copy,"seconds":duration});
        if audio {
            let mut windows = Vec::new();
            let mut audible = [false, false];
            for t in [0., duration * 0.5, (duration - 1.).max(0.)] {
                let rms = self.audio_rms(bin, t)?;
                for (j, value) in rms.iter().enumerate() {
                    audible[j] |= *value > 0.00001
                }
                windows.push(json!({"time":t,"rms":rms}));
            }
            report["audio"] = json!({"windows":windows,"signal":audible});
        }
        Ok(report)
    }

    fn audio_rms(&self, bin: &Path, t: f64) -> Result<[f64; 2]> {
        let out = media::command(&bin.join("ffmpeg.exe"))
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-ss",
                &format!("{t:.6}"),
                "-i",
            ])
            .arg(&self.file)
            .args([
                "-vn", "-t", "1", "-ac", "2", "-ar", "12000", "-f", "s16le", "-",
            ])
            .bounded(65536, 30)?;
        ensure!(
            out.status.success() && out.stdout.len() >= 4,
            "No se pudo decodificar audio"
        );
        let mut power = [0., 0.];
        for (i, s) in out.stdout.chunks_exact(2).enumerate() {
            let v = i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.;
            power[i % 2] += v * v;
        }
        Ok(power.map(|sum| (sum / (out.stdout.len() / 4) as f64).sqrt()))
    }

    fn titles(&self, session: &Session, offset: usize) -> Result<(Vec<Value>, Option<usize>)> {
        let mut req = Export {
            project: self.project.clone(),
            preset: self.preset.clone(),
            titles: Default::default(),
            regions: Default::default(),
        };
        session.images(&mut req, false)?;
        let mut titles = req
            .project
            .clips
            .iter()
            .filter(|c| req.titles.contains_key(&c.id))
            .skip(offset);
        let mut results = Vec::new();
        let temp = tempfile::tempdir()?;
        for c in titles.by_ref().take(MAX_FRAMES) {
            let result = self.compare(&session.studio.bin, &req, c, temp.path())?;
            results.push(result);
        }
        Ok((results, titles.next().map(|_| offset + MAX_FRAMES)))
    }

    // Compare visible glyph pixels with the same Canvas raster used at export.
    fn compare(&self, bin: &Path, req: &Export, c: &Clip, dir: &Path) -> Result<Value> {
        let key = req.titles[&c.id].strip_prefix('@').unwrap_or(&c.id);
        let [x, y, w, h] = req.regions.get(key).context("Falta la región de texto")?;
        let path = dir.join("reference.png");
        fs::write(&path, STANDARD.decode(render::title_data(req, c)?)?)?;
        let frame = |file: &Path, at: Option<f64>| -> Result<Vec<u8>> {
            let mut cmd = media::command(&bin.join("ffmpeg.exe"));
            cmd.args(["-nostdin", "-v", "error", "-protocol_whitelist", "file"]);
            if let Some(t) = at {
                cmd.args(["-ss", &format!("{t:.6}")]);
            }
            let crop = if at.is_some() {
                format!("crop={w}:{h}:{x}:{y},")
            } else {
                String::new()
            };
            let scale=format!("{crop}scale=1024:512:force_original_aspect_ratio=decrease:flags=neighbor,format=rgba");
            let pixels = cmd
                .arg("-i")
                .arg(file)
                .args([
                    "-an",
                    "-frames:v",
                    "1",
                    "-vf",
                    &scale,
                    "-f",
                    "rawvideo",
                    "-",
                ])
                .bounded(1024 * 512 * 4, 60)?;
            ensure!(
                pixels.status.success() && !pixels.stdout.is_empty(),
                "No se pudo comparar el título"
            );
            Ok(pixels.stdout)
        };
        let first = (c.start * self.plan.fps - 1e-6).ceil();
        let after = ((c.start + c.duration) * self.plan.fps - 1e-6).ceil();
        let time = ((first + after - 1.) / 2.).floor().max(first) / self.plan.fps;
        let reference = frame(&path, None)?;
        let actual = frame(&self.file, Some((time - 0.00001).max(0.)))?;
        ensure!(
            reference.len() == actual.len(),
            "Dimensiones de control distintas"
        );
        let mut count = 0u64;
        let mut error = 0u64;
        for (a, b) in reference.chunks_exact(4).zip(actual.chunks_exact(4)) {
            if a[3] >= 245 {
                count += 1;
                for i in 0..3 {
                    error += a[i].abs_diff(b[i]) as u64
                }
            }
        }
        let mae = error as f64 / (3 * count.max(1)) as f64;
        Ok(json!({"id":c.id,"time":time,"pixels":count,"meanError":mae,"matches":count>0&&mae<50.}))
    }
}
