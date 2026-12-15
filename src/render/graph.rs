use super::{
    plan::{Plan, SAMPLE_RATE},
    visual,
};
use crate::model::{Asset, Clip, Export, Track};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    fs,
    ops::Range,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(PartialEq)]
struct Input {
    path: PathBuf,
    offset_us: u64,
    duration_us: u64,
    start_us: u64,
}

struct Slice {
    start: f64,
    duration: f64,
    offset: f64,
}

impl Slice {
    fn new(plan: &Plan, clip: &Clip, range: &Range<u64>) -> Option<Self> {
        let from = plan.time(range.start);
        let start = clip.start.max(from);
        let end = (clip.start + clip.duration).min(plan.time(range.end));
        (end - start > 0.000001).then_some(Self {
            start: start - from,
            duration: end - start,
            offset: clip.offset + start - clip.start,
        })
    }
}

#[derive(Default)]
struct Graph {
    inputs: Vec<Input>,
    chains: Vec<String>,
    audio: Vec<String>,
    video: Option<String>,
    accelerated_input: Option<usize>,
    copied_video: Option<(usize, f64)>,
}

impl Graph {
    fn add_input(&mut self, path: PathBuf, slice: &Slice, still: bool) -> usize {
        let input = Input {
            path,
            // Repeated footage at different timeline positions must not share a
            // decoder: framesync would buffer the entire second copy in RAM.
            start_us: if still {
                0
            } else {
                (slice.start * 1e6).round() as u64
            },
            offset_us: if still {
                0
            } else {
                (slice.offset * 1e6).round() as u64
            },
            duration_us: if still {
                0
            } else {
                (slice.duration * 1e6).round() as u64
            },
        };
        // Reuse the demuxer when image and audio have the same in/out points.
        if let Some(i) = self.inputs.iter().position(|v| *v == input) {
            return i;
        }
        self.inputs.push(input);
        self.inputs.len() - 1
    }

    fn chain(&mut self, value: String) -> String {
        let label = format!("[f{}]", self.chains.len());
        self.chains.push(value + &label);
        label
    }

    fn background(&mut self, plan: &Plan, frames: u64) -> String {
        if let Some(v) = &self.video {
            return v.clone();
        }
        self.chain(format!(
            "color=black:s={}x{}:r={:.8},trim=end_frame={frames},format=yuv420p",
            plan.width, plan.height, plan.fps
        ))
    }

    fn add_visual(
        &mut self,
        plan: &Plan,
        frames: u64,
        slice: &Slice,
        input: usize,
        source: Option<&Asset>,
        clip: &Clip,
    ) -> Result<()> {
        let first = (slice.start * plan.fps - 1e-6).ceil() as u64;
        let last = (((slice.start + slice.duration) * plan.fps - 1e-6).ceil() as u64)
            .max(first + 1)
            .min(frames);
        if first >= last {
            return Ok(());
        }
        let layer = if let Some(asset) = source {
            visual::layer(plan, clip, asset)?
        } else {
            visual::Layer {
                x: 0,
                y: 0,
                width: plan.width,
                height: plan.height,
                filters: "scale=iw:ih:out_color_matrix=bt709:out_range=tv,format=yuva420p,setsar=1"
                    .into(),
            }
        };
        let moving = source.is_some_and(|s| s.kind == "video");
        // Keep only one hardware decode queue alive. Multiple 4K queues can
        // consume VRAM even for clips that have not reached the playhead yet.
        if source.is_some_and(|s| {
            moving
                && !s.hdr
                && s.width.max(s.height) >= 1920
                && matches!(s.codec.as_str(), "av1" | "hevc" | "h264")
        }) {
            self.accelerated_input.get_or_insert(input);
        }
        let base = moving
            && self.video.is_none()
            && first == 0
            && last == frames
            && layer.x == 0
            && layer.y == 0
            && layer.width == plan.width
            && layer.height == plan.height;
        let mut filters = format!("[{input}:V:0]");
        if moving {
            filters.push_str(&format!(
                "fps={:.8}:start_time=0:round=near:eof_action=pass,setpts=PTS-STARTPTS+{first},",
                plan.fps
            ));
        }
        filters.push_str(&layer.filters);
        // A continuous base clip avoids compositing over a full-resolution black canvas.
        if base {
            filters.push_str(&format!(
                ",tpad=stop_mode=clone:stop=-1,trim=end_frame={frames}"
            ));
            self.video = Some(self.chain(filters));
        } else {
            let bg = self.background(plan, frames);
            let fg = self.chain(filters);
            self.video = Some(self.chain(format!(
                "{bg}{fg}overlay=x={}:y={}:eval=init:enable='gte(n,{first})*lt(n,{last})'",
                layer.x, layer.y
            )));
        }
        Ok(())
    }

    fn add_audio(
        &mut self,
        slice: &Slice,
        input: usize,
        clip: &Clip,
        track: &Track,
        asset: &Asset,
    ) -> Result<()> {
        ensure!(
            clip.stream < asset.audio.len(),
            "Falta una pista de audio en {}",
            asset.name
        );
        ensure!(
            (0.0..=4.).contains(&clip.gain) && (0.0..=4.).contains(&track.gain),
            "Ganancia fuera de rango"
        );
        let gain = track.gain * clip.gain;
        let delay = (slice.start * SAMPLE_RATE).round() as u64;
        let samples = (slice.duration * SAMPLE_RATE).round() as u64;
        let audio = self.chain(format!(
            "[{input}:a:{}]aresample=48000:async=1:first_pts=0,\
             aformat=sample_fmts=fltp:channel_layouts=stereo,\
             atrim=end_sample={samples},asetpts=N/SR/TB,\
             volume={gain:.7},adelay={delay}S:all=1",
            clip.stream
        ));
        self.audio.push(audio);
        Ok(())
    }

    fn finish(&mut self, plan: &Plan, range: Range<u64>, master: f64) -> Result<()> {
        ensure!(
            (0.0..=4.).contains(&master),
            "Volumen general fuera de rango"
        );
        let at = |n| (plan.time(n) * SAMPLE_RATE).round() as u64;
        let samples = if let Some((_, duration)) = self.copied_video {
            (duration * SAMPLE_RATE).round() as u64
        } else {
            let frames = range.end - range.start;
            let video = self.background(plan, frames);
            // Layer inputs can outlast the final frame of the timeline.
            self.chains.push(format!(
                "{video}trim=end_frame={frames},format=yuv420p[vout]"
            ));
            at(range.end) - at(range.start)
        };
        let mix = match self.audio.len() {
            0 => "anullsrc=r=48000:cl=stereo,".into(),
            1 => self.audio[0].clone(),
            n => format!(
                "{}amix=inputs={n}:normalize=0:duration=longest,",
                self.audio.join("")
            ),
        };
        self.chains.push(format!(
            "{mix}volume={master:.7},alimiter=limit=0.97:level=0:latency=1,\
             apad=whole_len={samples},atrim=end_sample={samples},asetpts=N/SR/TB[aout]"
        ));
        Ok(())
    }

    fn apply(&self, cmd: &mut Command, temp: &Path, accelerate: bool) -> Result<()> {
        for (index, input) in self.inputs.iter().enumerate() {
            cmd.args(["-protocol_whitelist", "file"]);
            if accelerate && self.accelerated_input == Some(index) {
                cmd.args(["-hwaccel", "d3d11va"]);
            } else {
                cmd.args(["-threads", if self.inputs.len() > 2 { "3" } else { "0" }]);
            }
            if input.offset_us > 0 {
                cmd.args(["-ss", &format!("{}us", input.offset_us)]);
            }
            if input.duration_us > 0 && !self.copied_video.is_some_and(|(i, _)| i == index) {
                cmd.args(["-t", &format!("{}us", input.duration_us)]);
            }
            cmd.arg("-i").arg(&input.path);
        }
        let file = temp.join("graph.txt");
        fs::write(&file, self.chains.join(";\n"))?;
        let map = self
            .copied_video
            .map_or_else(|| "[vout]".into(), |(i, _)| format!("{i}:V:0"));
        cmd.arg("-/filter_complex")
            .arg(file)
            .args(["-map", &map, "-map", "[aout]"]);
        Ok(())
    }
}

fn write_title(
    req: &Export,
    plan: &Plan,
    clip: &Clip,
    temp: &Path,
    index: usize,
) -> Result<PathBuf> {
    let data = req
        .titles
        .get(&clip.id)
        .context("Falta la imagen del título")?;
    let png = STANDARD
        .decode(data)
        .context("Título con codificación inválida")?;
    ensure!(
        png.starts_with(b"\x89PNG\r\n\x1a\n")
            && png.len() > 24
            && &png[12..16] == b"IHDR"
            && png[16..20] == plan.width.to_be_bytes()
            && png[20..24] == plan.height.to_be_bytes(),
        "El tamaño del título no coincide con el de la exportación"
    );
    let path = temp.join(format!("title{index}.png"));
    fs::write(&path, png)?;
    Ok(path)
}

pub(super) fn compose(
    cmd: &mut Command,
    req: &Export,
    plan: &Plan,
    range: Range<u64>,
    temp: &Path,
    accelerate: bool,
    copy: bool,
) -> Result<()> {
    let p = &req.project;
    let mut graph = Graph::default();
    for track in p.tracks.iter().rev().filter(|t| !t.muted) {
        for clip in p.clips.iter().filter(|c| c.track == track.id) {
            let Some(slice) = Slice::new(plan, clip, &range) else {
                continue;
            };
            if track.kind == "text" {
                let path = write_title(req, plan, clip, temp, graph.inputs.len())?;
                let input = graph.add_input(path, &slice, true);
                graph.add_visual(plan, range.end - range.start, &slice, input, None, clip)?;
                continue;
            }
            let asset = p
                .assets
                .iter()
                .find(|a| a.id == clip.asset)
                .context("Falta un archivo en la biblioteca")?;
            let is_image = asset.kind == "image";
            ensure!(
                is_image || slice.offset + slice.duration <= asset.duration + 0.001,
                "El corte supera la duración de {}",
                asset.name
            );
            let path = PathBuf::from(&asset.path);
            ensure!(path.is_file(), "No se encuentra {}", asset.name);
            let input = graph.add_input(path, &slice, is_image);
            if track.kind == "audio" {
                graph.add_audio(&slice, input, clip, track, asset)?;
            } else if copy {
                graph.copied_video = Some((input, asset.duration));
            } else {
                ensure!(
                    track.kind == "video" && (asset.kind == "video" || is_image),
                    "Tipo de pista incompatible"
                );
                graph.add_visual(
                    plan,
                    range.end - range.start,
                    &slice,
                    input,
                    Some(asset),
                    clip,
                )?;
            }
        }
    }
    graph.finish(plan, range, p.master)?;
    graph.apply(cmd, temp, accelerate)
}
