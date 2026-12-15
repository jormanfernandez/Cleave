use super::plan::{Plan, AUDIO_RATE};
use anyhow::{bail, ensure, Context, Result};
use std::{
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

pub(super) fn command(ffmpeg: &Path) -> Command {
    let mut cmd = Command::new(ffmpeg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-abort_on",
        "empty_output_stream",
        "-nostats",
        "-stats_period",
        "0.25",
        "-progress",
        "pipe:1",
        "-y",
    ]);
    cmd
}

pub(super) fn encode(cmd: &mut Command, plan: &Plan, hardware: bool, quality: bool) {
    let encoder = match (hardware, plan.codec.as_str()) {
        (true, "av1") => "av1_amf",
        (true, "hevc") => "hevc_amf",
        (true, _) => "h264_amf",
        (false, "av1") => "libaom-av1",
        (false, "hevc") => "libx265",
        (false, _) => "libx264",
    };
    // The filter graph already emits the project cadence. A second CFR pass
    // can duplicate trailing frames after overlays on variable-rate footage.
    cmd.args(["-c:v", encoder, "-fps_mode:v", "passthrough"]);
    if hardware {
        cmd.args([
            "-quality",
            if quality { "quality" } else { "balanced" },
            "-rc",
            "vbr_peak",
        ]);
    } else if plan.codec == "av1" {
        cmd.args([
            "-cpu-used",
            if quality { "5" } else { "7" },
            "-row-mt",
            "1",
            "-threads",
            "8",
        ]);
        if plan.width >= 1280 && plan.height >= 720 {
            cmd.args(["-tiles", "2x2"]);
        }
    } else {
        cmd.args(["-preset", if quality { "medium" } else { "fast" }]);
        if plan.codec == "hevc" {
            cmd.args(["-x265-params", "log-level=error"]);
        }
    }
    if plan.codec == "hevc" {
        cmd.args(["-tag:v", "hvc1"]);
    }
    cmd.args([
        "-b:v",
        &plan.bitrate.to_string(),
        "-maxrate",
        &(plan.bitrate * 3 / 2).to_string(),
        "-bufsize",
        &(plan.bitrate * 2).to_string(),
        "-g",
        &(plan.fps * 2.).round().to_string(),
        "-pix_fmt",
        "yuv420p",
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-color_range",
        "tv",
    ]);
}

pub(super) fn output(cmd: &mut Command, path: &Path, intermediate: bool) {
    if intermediate {
        // Keep segment boundaries sample-accurate. Encode AAC just once at final mux.
        cmd.args(["-c:a", "alac"]);
    } else {
        cmd.args([
            "-c:a",
            "aac",
            "-b:a",
            &AUDIO_RATE.to_string(),
            "-movflags",
            "+faststart",
        ]);
    }
    cmd.args([
        "-ar",
        "48000",
        "-ac",
        "2",
        "-map_metadata",
        "-1",
        "-map_chapters",
        "-1",
        "-f",
        "mp4",
    ])
    .arg(path);
}

pub(super) fn run(mut cmd: Command, cancelled: &AtomicBool, progress: impl Fn(f64)) -> Result<()> {
    ensure!(!cancelled.load(Ordering::Relaxed), "Exportación cancelada");
    let mut log = tempfile::tempfile()?;
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(log.try_clone()?)
        .stdin(Stdio::null())
        .spawn()
        .context("No se pudo iniciar FFmpeg")?;
    let stdout = child.stdout.take().context("No hay salida de progreso")?;
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(us) = line
                .strip_prefix("out_time_us=")
                .and_then(|v| v.parse::<u64>().ok())
            {
                if tx.send(us).is_err() {
                    break;
                }
            }
        }
    });
    let status = loop {
        if cancelled.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            bail!("Exportación cancelada");
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(us) => progress(us as f64 / 1e6),
            Err(mpsc::RecvTimeoutError::Disconnected) => thread::sleep(Duration::from_millis(20)),
            Err(_) => (),
        }
    };
    let _ = reader.join();
    if !status.success() {
        let offset = log.metadata()?.len().saturating_sub(2400);
        log.seek(SeekFrom::Start(offset))?;
        let mut bytes = Vec::new();
        log.read_to_end(&mut bytes)?;
        bail!(
            "FFmpeg ({status}) {}",
            String::from_utf8_lossy(&bytes).trim()
        );
    }
    Ok(())
}
