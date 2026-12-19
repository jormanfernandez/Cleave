use super::{samples, Session};
use crate::{
    model::{Preset, Project},
    render::{self, Plan},
};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preview {
    project: Option<Project>,
    preset: Option<Preset>,
    width: Option<u32>,
    sheet: Option<bool>,
    times: Option<Vec<f64>>,
    titles: Option<Vec<String>>,
    samples: Option<Vec<String>>,
    from: Option<f64>,
    to: Option<f64>,
}

fn frames(plan: &Plan, p: &Project, options: &Preview) -> Result<Vec<u64>> {
    let mut indices = BTreeSet::new();
    if let Some(times) = &options.times {
        ensure!(
            times.len() <= samples::MAX_FRAMES
                && options.titles.is_none()
                && options.samples.is_none(),
            "Use times o titles"
        );
        for t in times {
            ensure!(
                *t >= 0. && *t < plan.time(plan.frames),
                "Tiempo fuera del montaje"
            );
            indices.insert((t * plan.fps + 1e-7).floor() as u64);
        }
    } else {
        let names = options
            .titles
            .as_ref()
            .context("Use titles, times o from y to")?;
        ensure!(names.len() <= samples::MAX_FRAMES, "Demasiados títulos");
        let default = vec!["first".into(), "middle".into(), "last".into()];
        let points = options.samples.as_ref().unwrap_or(&default);
        ensure!(
            (1..=3).contains(&points.len()),
            "Indique entre 1 y 3 puntos"
        );
        for name in names {
            let c = p
                .clips
                .iter()
                .find(|c| {
                    c.asset.is_empty()
                        && (c.id == *name || (!name.is_empty() && c.agent_key == *name))
                })
                .with_context(|| format!("Título desconocido: {name}"))?;
            let first = (c.start * plan.fps - 1e-6).ceil() as u64;
            let after = ((c.start + c.duration) * plan.fps - 1e-6).ceil() as u64;
            ensure!(first < after, "Título sin fotogramas");
            for sample in points {
                indices.insert(match sample.as_str() {
                    "first" => first,
                    "middle" => (first + after) / 2,
                    "last" => after - 1,
                    _ => anyhow::bail!("Use first, middle o last"),
                });
            }
        }
    }
    ensure!(
        (1..=samples::MAX_FRAMES).contains(&indices.len()),
        "Solicite de 1 a 48 fotogramas"
    );
    Ok(indices.into_iter().collect())
}

impl Session {
    pub(super) fn preview(&mut self, mut opts: Preview) -> Result<Value> {
        let width = opts.width.unwrap_or(960);
        ensure!((64..=1920).contains(&width), "Ancho inválido");
        let batch = self.start_batch()?;
        let dir = batch.path();
        let mut req = self.prepare(opts.project.take(), opts.preset.take())?;
        let plan = Plan::new(&req.project, &req.preset)?;
        let mut response =
            json!({"width":plan.width,"height":plan.height,"fps":plan.fps,"directory":dir});
        if opts.from.is_some() || opts.to.is_some() {
            ensure!(
                opts.times.is_none() && opts.titles.is_none() && opts.samples.is_none(),
                "Elija un intervalo o fotogramas"
            );
            let start = opts.from.context("Falta from")?;
            let end = opts.to.context("Falta to")?;
            ensure!(
                start >= 0.
                    && end > start
                    && end - start <= 30.
                    && end <= plan.time(plan.frames) + 1e-6,
                "Intervalo inválido o superior a 30 s"
            );
            let first = (start * plan.fps + 1e-7).floor() as u64;
            let after = ((end * plan.fps - 1e-6).ceil() as u64).min(plan.frames);
            ensure!(first < after, "Intervalo vacío");
            let path = dir.join("preview.mp4");
            self.images(&mut req, false)?;
            render::preview(
                &self.studio.bin,
                &req,
                &plan,
                first..after,
                width,
                &path,
                false,
            )?;
            response["video"] = json!({"from":plan.time(first),"to":plan.time(after),"path":path});
        } else {
            let indices = frames(&plan, &req.project, &opts)?;
            let layout = self.images(&mut req, true)?;
            let mut items = Vec::new();
            let mut times = Vec::new();
            for index in indices {
                let path = samples::frame_file(dir, items.len());
                render::preview(
                    &self.studio.bin,
                    &req,
                    &plan,
                    index..index + 1,
                    width,
                    &path,
                    true,
                )?;
                let time = plan.time(index);
                times.push(time);
                let visible: Vec<_> = layout
                    .iter()
                    .filter(|item| {
                        item["start"].as_f64().is_some_and(|v| v <= time + 1e-8)
                            && item["end"].as_f64().is_some_and(|v| v > time + 1e-8)
                            && req
                                .titles
                                .contains_key(item["id"].as_str().unwrap_or_default())
                    })
                    .collect();
                items.push(json!({"frame":index,"time":time,"path":path,"titles":visible}));
            }
            response["frames"] = json!(items);
            response["sheet"] = json!(samples::sheet(
                &self.studio.bin.join("ffmpeg.exe"),
                dir,
                &times,
                width,
                opts.sheet
            )?);
        }
        self.keep_batch(batch)?;
        Ok(response)
    }
}
