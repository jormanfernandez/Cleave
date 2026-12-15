use super::{adapters::Driver, graph::VideoPath};
use anyhow::{ensure, Result};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Failure {
    Decode,
    Encode,
    Other,
}

fn failure(err: &anyhow::Error) -> Failure {
    let msg = err.to_string().to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| msg.contains(word));
    // Only retry errors from the multimedia process. Paths and project validation
    // errors can also contain a driver name.
    if !msg.starts_with("ffmpeg (")
        || has(&[
            "no space left",
            "permission denied",
            "error opening input file",
            "invalid data found when processing input",
            "error writing trailer",
            "error writing header",
            "error muxing a packet",
            "input/output error",
        ])
    {
        return Failure::Other;
    }
    if has(&[
        "d3d11",
        "hwaccel",
        "device setup",
        "hardware device",
        "hwframe",
        "surface pool",
        "cuda",
        "nvdec",
        "cuvid",
        "libmfx",
        "mfxvideo",
        "mfx session",
        "scale_qsv",
        "scale_cuda",
        "vpp_amf",
        "formats supported",
        "hardware frames",
        "no device available for decoder",
        "failed to initialise vaapi",
    ]) {
        return Failure::Decode;
    }
    if has(&[
        "_amf",
        "_nvenc",
        "_qsv",
        "nvenc",
        "amfrt",
        "qsv encoder",
        "error while opening encoder",
        "error initializing output stream 0:0",
    ]) {
        return Failure::Encode;
    }
    Failure::Other
}

fn cancelled(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Relaxed)
}

// A forced GPU may fall back to software decoding, but must keep its encoder.
// Restart all parts together on an encoder change to preserve concatenation.
pub(super) fn drivers(
    candidates: &[Driver],
    stop: &AtomicBool,
    mut run: impl FnMut(Driver) -> Result<&'static str>,
) -> Result<&'static str> {
    let mut choices = candidates.iter().copied().peekable();
    while let Some(driver) = choices.next() {
        ensure!(!cancelled(stop), "Exportación cancelada");
        match run(driver) {
            Err(e)
                if !cancelled(stop)
                    && choices.peek().is_some()
                    && failure(&e) != Failure::Other =>
            {
                continue
            }
            result => return result,
        }
    }
    anyhow::bail!("No hay un codificador disponible")
}

pub(super) fn paths<'a>(
    driver: Driver,
    direct: Option<&'a str>,
    stop: &AtomicBool,
    mut run: impl FnMut(VideoPath<'a>) -> Result<()>,
) -> Result<bool> {
    if let Some(filters) = direct {
        match run(VideoPath::Direct(driver, filters)) {
            Ok(()) => return Ok(true),
            Err(e) if !cancelled(stop) && failure(&e) != Failure::Other => {}
            Err(e) => return Err(e),
        }
    }
    let decode = (driver != Driver::Cpu && cfg!(windows)).then_some(driver);
    match run(VideoPath::Compose(decode)) {
        Err(e) if decode.is_some() && !cancelled(stop) && failure(&e) == Failure::Decode => {
            run(VideoPath::Compose(None))?;
        }
        result => result?,
    }
    Ok(false)
}
