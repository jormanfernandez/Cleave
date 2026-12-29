use super::{
    adapters::Driver,
    plan::{Plan, SAMPLE_RATE},
    visual,
};
use crate::model::{Asset, Clip, Export, Track};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    collections::{HashMap, HashSet},
    fs,
    ops::Range,
    path::{Path, PathBuf},
    process::Command,
};

#[cfg(test)]
mod tests;
mod transitions;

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
struct Graph<'a> {
    inputs: Vec<Input>,
    chains: Vec<String>,
    audio: Vec<String>,
    video: Option<String>,
    accelerated_input: Option<usize>,
    copied_video: Option<(usize, f64)>,
    preroll: HashSet<usize>,
    title_inputs: HashMap<&'a str, usize>,
    regions: HashMap<usize, [u32; 4]>,
    direct: Option<&'a str>,
    video_only: bool,
}

impl<'a> Graph<'a> {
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

    fn title_input(
        &mut self,
        req: &'a Export,
        plan: &Plan,
        clip: &'a Clip,
        slice: &Slice,
        temp: &Path,
    ) -> Result<usize> {
        let data = super::title_data(req, clip)?;
        let id = req.titles[&clip.id].strip_prefix('@').unwrap_or(&clip.id);
        if let Some(&index) = self.title_inputs.get(id) {
            return Ok(index);
        }
        let region = req
            .regions
            .get(id)
            .copied()
            .unwrap_or([0, 0, plan.width, plan.height]);
        let [x, y, w, h] = region;
        ensure!(
            w > 0
                && h > 0
                && w <= plan.width
                && h <= plan.height
                && x <= plan.width - w
                && y <= plan.height - h
                && [x, y, w, h].iter().all(|v| v % 2 == 0),
            "Área de título inválida"
        );
        let path = write_title(data, w, h, temp, self.inputs.len())?;
        let index = self.add_input(path, slice, true);
        self.regions.insert(index, region);
        self.title_inputs.insert(id, index);
        Ok(index)
    }

    fn media_input(&mut self, asset: &Asset, slice: &Slice) -> Result<usize> {
        let image = asset.kind == "image";
        ensure!(
            image || slice.offset + slice.duration <= asset.duration + 0.001,
            "El corte supera la duración de {}",
            asset.name
        );
        let path = PathBuf::from(&asset.path);
        let metadata =
            fs::metadata(&path).with_context(|| format!("No se encuentra {}", asset.name))?;
        ensure!(metadata.is_file(), "No se encuentra {}", asset.name);
        ensure!(
            asset.bytes == 0 || metadata.len() == asset.bytes,
            "Cambió el tamaño de {}. Volvé a importar el archivo antes de exportar",
            asset.name
        );
        Ok(self.add_input(path, slice, image))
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
        let video = source.filter(|s| s.kind == "video");
        if self.direct.is_some() {
            ensure!(
                video.is_some() && self.video.is_none() && first == 0 && last == frames,
                "La ruta directa requiere una sola capa de video continua"
            );
            self.accelerated_input = Some(input);
        }
        let layer = match (self.direct, source) {
            (Some(filters), _) => canvas_layer(plan, filters),
            (None, Some(asset)) => visual::layer(plan, clip, asset)?,
            (None, None) => {
                let [x, y, width, height] = self.regions[&input];
                visual::Layer {
                    x: x.into(),
                    y: y.into(),
                    width,
                    height,
                    filters:
                        "scale=iw:ih:out_color_matrix=bt709:out_range=tv,format=yuva420p,setsar=1"
                            .into(),
                }
            }
        };
        let base = video.is_some()
            && !clip.has_transitions()
            && self.video.is_none()
            && first == 0
            && last == frames
            && layer.x == 0
            && layer.y == 0
            && layer.width == plan.width
            && layer.height == plan.height;
        let mut filters = format!("[{input}:V:0]");
        if let Some(asset) = video {
            // Keep one hardware decode queue even on timelines with many 4K clips.
            if !asset.hdr
                && asset.width.max(asset.height) >= 1920
                && matches!(asset.codec.as_str(), "av1" | "hevc" | "h264")
            {
                self.accelerated_input.get_or_insert(input);
            }
            if self.inputs[input].offset_us > 0 {
                self.preroll.insert(input);
            }
            filters.push_str(&cadence(plan, slice, asset.fps, first, last));
            if !layer.filters.is_empty() {
                filters.push(',');
            }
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
            let mut motion = None;
            if clip.has_transitions() {
                if video.is_none() {
                    filters.push_str(&format!(
                        ",loop=loop=-1:size=1,trim=end_frame={}",
                        last - first
                    ));
                }
                motion = self.transitions(&mut filters, layer.x, clip, slice, plan, first);
            }
            let fg = self.chain(filters);
            let eval = if motion.is_some() { "frame" } else { "init" };
            let x = motion.unwrap_or_else(|| layer.x.to_string());
            self.video = Some(self.chain(format!(
                "{bg}{fg}overlay=x='{x}':y={}:eval={eval}:enable='gte(n,{first})*lt(n,{last})'",
                layer.y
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
        let fades = transitions::audio(clip, slice);
        let audio = self.chain(format!(
            "[{input}:a:{}]aresample=48000:async=1:first_pts=0,\
             aformat=sample_fmts=fltp:channel_layouts=stereo,\
             atrim=end_sample={samples},asetpts=N/SR/TB,\
             volume={gain:.7}{fades},adelay={delay}S:all=1",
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
            let format = if self.direct.is_some() {
                ""
            } else {
                ",format=yuv420p"
            };
            self.chains
                .push(format!("{video}trim=end_frame={frames}{format}[vout]"));
            at(range.end) - at(range.start)
        };
        if self.video_only {
            return Ok(());
        }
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

    fn apply(&self, cmd: &mut Command, temp: &Path, decoder: Option<Driver>) -> Result<()> {
        for (index, input) in self.inputs.iter().enumerate() {
            cmd.args(["-protocol_whitelist", "file"]);
            if let Some(driver) = decoder.filter(|_| self.accelerated_input == Some(index)) {
                driver.decode(cmd, self.direct.is_some());
            } else {
                cmd.args(["-threads", if self.inputs.len() > 2 { "3" } else { "0" }]);
            }
            if input.offset_us > 0 {
                cmd.args(["-ss", &format!("{}us", input.offset_us)]);
            }
            if self.preroll.contains(&index) {
                // -t would include the pre-roll and can truncate the requested tail.
                // trim / atrim bound each branch of this input instead.
                cmd.arg("-noaccurate_seek");
            } else if input.duration_us > 0 && !self.copied_video.is_some_and(|(i, _)| i == index) {
                cmd.args(["-t", &format!("{}us", input.duration_us)]);
            }
            cmd.arg("-i").arg(&input.path);
        }
        let file = temp.join("graph.txt");
        fs::write(&file, self.chains.join(";\n"))?;
        let map = self
            .copied_video
            .map_or_else(|| "[vout]".into(), |(i, _)| format!("{i}:V:0"));
        cmd.arg("-/filter_complex").arg(file).args(["-map", &map]);
        if !self.video_only {
            cmd.args(["-map", "[aout]"]);
        }
        Ok(())
    }
}

fn canvas_layer(plan: &Plan, filters: &str) -> visual::Layer {
    visual::Layer {
        x: 0,
        y: 0,
        width: plan.width,
        height: plan.height,
        filters: filters.into(),
    }
}

fn cadence(plan: &Plan, slice: &Slice, source_fps: f64, first: u64, last: u64) -> String {
    let delta = (plan.time(first) - slice.start).max(0.);
    let source_frame = (slice.offset + delta) * source_fps;
    // Preserve coarse-timestamp CFR streams (e.g. 30 fps in millisecond ticks).
    // Between frames, keep the frame already visible at each sampling instant.
    let round = if source_fps == plan.fps && (source_frame - source_frame.round()).abs() < 1e-6 {
        "near"
    } else {
        "up"
    };
    format!(
        "fps={:.8}:start_time={delta:.9}:round={round}:eof_action=pass,trim=end_frame={},setpts=PTS-STARTPTS+{first}",
        plan.fps, last - first
    )
}

fn write_title(data: &str, width: u32, height: u32, temp: &Path, index: usize) -> Result<PathBuf> {
    let png = STANDARD
        .decode(data)
        .context("Título con codificación inválida")?;
    ensure!(
        png.starts_with(b"\x89PNG\r\n\x1a\n")
            && png.len() > 24
            && &png[12..16] == b"IHDR"
            && png[16..20] == width.to_be_bytes()
            && png[20..24] == height.to_be_bytes(),
        "El tamaño del título no coincide con el de la exportación"
    );
    let path = temp.join(format!("title{index}.png"));
    fs::write(&path, png)?;
    Ok(path)
}

#[derive(Clone, Copy)]
pub(super) enum VideoPath<'a> {
    VideoOnly,
    Copy,
    Direct(Driver, &'a str),
    Compose(Option<Driver>),
}

pub(super) fn compose(
    cmd: &mut Command,
    req: &Export,
    plan: &Plan,
    range: Range<u64>,
    temp: &Path,
    video: VideoPath<'_>,
) -> Result<()> {
    let p = &req.project;
    let (decoder, direct) = match video {
        VideoPath::Copy | VideoPath::VideoOnly => (None, None),
        VideoPath::Direct(driver, filters) => (Some(driver), Some(filters)),
        VideoPath::Compose(driver) => (driver, None),
    };
    let mut graph = Graph {
        direct,
        video_only: matches!(video, VideoPath::VideoOnly),
        ..Graph::default()
    };
    for track in p.tracks.iter().rev().filter(|t| !t.muted) {
        if graph.video_only && track.kind == "audio" {
            continue;
        }
        for clip in p.clips.iter().filter(|c| c.track == track.id) {
            let Some(slice) = Slice::new(plan, clip, &range) else {
                continue;
            };
            if track.kind == "text" {
                let input = graph.title_input(req, plan, clip, &slice, temp)?;
                graph.add_visual(plan, range.end - range.start, &slice, input, None, clip)?;
                continue;
            }
            let asset = p
                .assets
                .iter()
                .find(|a| a.id == clip.asset)
                .context("Falta un archivo en la biblioteca")?;
            let input = graph.media_input(asset, &slice)?;
            if track.kind == "audio" {
                graph.add_audio(&slice, input, clip, track, asset)?;
            } else if matches!(video, VideoPath::Copy) {
                graph.copied_video = Some((input, asset.duration));
            } else {
                ensure!(
                    track.kind == "video" && matches!(asset.kind.as_str(), "video" | "image"),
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
    graph.apply(cmd, temp, decoder)
}
