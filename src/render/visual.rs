use super::plan::Plan;
use crate::model::{Asset, Clip};
use anyhow::{bail, ensure, Result};

pub(super) struct Layer {
    pub filters: String,
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

struct Axis {
    start: u32,
    size: u32,
    position: i64,
    scaled: u32,
}

// Intersect the source with the canvas before upscaling. A 10x zoom should
// not allocate a 38,400 x 21,600 intermediate frame.
fn axis(length: u32, canvas: u32, before: f64, after: f64, center: f64, scale: f64) -> Axis {
    let center = center * canvas as f64;
    let length = length as f64;
    let mid = length * (1. + before - after) / 2.;
    let from = (length * before).max(mid - center / scale);
    let to = (length * (1. - after)).min(mid + (canvas as f64 - center) / scale);
    // A normalized margin can land a fraction of an ulp past an even pixel.
    let start = (from / 2. + 1e-8).floor().max(0.) * 2.;
    let end = ((to / 2. - 1e-8).ceil() * 2.).min(length);
    let size = (end - start).max(1.);
    let position = ((center + (start - mid) * scale) / 2.).round() * 2.;
    let scaled = (size * scale / 2.).round().max(1.) * 2.;
    Axis {
        start: start as u32,
        size: size as u32,
        position: position as i64,
        scaled: scaled as u32,
    }
}

pub(super) fn layer(plan: &Plan, clip: &Clip, asset: &Asset) -> Result<Layer> {
    let [left, top, right, bottom] = clip.crop.as_slice() else {
        bail!("Se requieren cuatro márgenes de recorte")
    };
    ensure!(
        clip.crop.iter().all(|x| (0.0..1.0).contains(x))
            && left + right <= 0.980000001
            && top + bottom <= 0.980000001,
        "Márgenes de recorte inválidos"
    );
    ensure!(
        (0.05..=10.).contains(&clip.zoom)
            && (0.001..=100.).contains(&clip.stretch_x)
            && (0.001..=100.).contains(&clip.stretch_y)
            && (0.0..=1.).contains(&clip.x)
            && (0.0..=1.).contains(&clip.y),
        "Posición o zoom fuera de rango"
    );
    ensure!(
        (0.0..=20.).contains(&clip.blur),
        "Desenfoque fuera de rango"
    );
    ensure!(
        asset.width > 0 && asset.height > 0,
        "No se conoce el tamaño de la imagen"
    );
    let scale_x = plan.width as f64 / (asset.width as f64 * (1. - left - right));
    let scale_y = plan.height as f64 / (asset.height as f64 * (1. - top - bottom));
    let scale = clip.zoom
        * match clip.fit.as_str() {
            "contain" => scale_x.min(scale_y),
            "cover" => scale_x.max(scale_y),
            _ => bail!("Ajuste de encuadre inválido"),
        };
    let x = axis(
        asset.width,
        plan.width,
        *left,
        *right,
        clip.x,
        scale * clip.stretch_x,
    );
    let y = axis(
        asset.height,
        plan.height,
        *top,
        *bottom,
        clip.y,
        scale * clip.stretch_y,
    );
    ensure!(
        x.scaled <= 16384 && y.scaled <= 16384 && x.scaled * y.scaled <= 64_000_000,
        "Zoom excesivo para este recorte"
    );
    let mut filters = Vec::new();
    if x.size != asset.width || y.size != asset.height {
        filters.push(format!(
            "crop={}:{}:{}:{}:exact=1",
            x.size, y.size, x.start, y.start
        ));
    }
    if asset.hdr {
        filters.push("zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=mobius:desat=2,zscale=t=bt709:m=bt709:r=tv,format=yuv420p".to_string());
    }
    if asset.kind == "image" || x.size != x.scaled || y.size != y.scaled {
        filters.push(format!(
            "scale={}:{}:flags={}:out_color_matrix=bt709:out_range=tv",
            x.scaled, y.scaled, plan.scaler
        ));
    }
    filters.push(
        if asset.kind == "image" {
            "format=yuva420p"
        } else {
            "format=yuv420p"
        }
        .to_string(),
    );
    filters.push("setsar=1".to_string());
    match clip.filter.as_str() {
        "none" => (),
        "mono" => filters.push("hue=s=0".to_string()),
        "warm" => filters.push("colorchannelmixer=0.86646:0.16918:0.04158:0:0.07678:0.93192:0.03696:0:0.05984:0.11748:0.80882,hue=s=1.2".to_string()),
        "cool" => filters.push("hue=h=10:s=1.1".to_string()),
        "vivid" => filters.push("eq=contrast=1.08:saturation=1.35".to_string()),
        _ => bail!("Filtro de color inválido"),
    }
    if clip.blur > 0. {
        let sigma = clip.blur * plan.width.min(plan.height) as f64 / 1080.;
        filters.push(format!("gblur=sigma={sigma:.4}:steps=2"));
    }
    Ok(Layer {
        filters: filters.join(","),
        x: x.position,
        y: y.position,
        width: x.scaled,
        height: y.scaled,
    })
}
