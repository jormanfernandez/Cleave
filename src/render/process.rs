use super::plan::{Plan, AUDIO_RATE};
use anyhow::{bail, ensure, Context, Result};
use std::{
    io::{BufRead, BufReader, Read},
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
    let mut cmd = analysis_command(ffmpeg);
    cmd.args(["-abort_on", "empty_output_stream"]);
    cmd
}

// libaom writes statistics but emits no video packets during analysis.
pub(super) fn analysis_command(ffmpeg: &Path) -> Command {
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
        "-xerror",
        "-nostats",
        "-stats_period",
        "0.25",
        "-progress",
        "pipe:1",
        "-y",
    ]);
    cmd
}

pub(super) fn encode(
    cmd: &mut Command,
    plan: &Plan,
    driver: super::adapters::Driver,
    mode: &str,
    direct: bool,
) {
    let quality = matches!(mode, "quality" | "target" | "lossless");
    driver.encode(cmd, &plan.codec, quality, direct);
    if mode == "target" {
        driver.optimize(cmd, &plan.codec, (plan.width, plan.height));
    }
    // A second CFR pass can duplicate trailing frames after overlays.
    cmd.args(["-fps_mode:v", "passthrough"]);
    if driver == super::adapters::Driver::Cpu
        && plan.codec == "av1"
        && plan.width >= 1280
        && plan.height >= 720
    {
        cmd.args(["-tiles", "2x2"]);
    }
    if plan.codec == "hevc" {
        cmd.args(["-tag:v", "hvc1"]);
    }
    if mode == "lossless" {
        cmd.args(["-qp", "0"]);
    } else {
        cmd.args(["-b:v", &plan.bitrate.to_string()]);
        if mode != "target" || driver != super::adapters::Driver::Cpu {
            cmd.args([
                "-maxrate",
                &(plan.bitrate * 3 / 2).to_string(),
                "-bufsize",
                &(plan.bitrate * 2).to_string(),
            ]);
        }
    }
    cmd.args([
        "-g",
        &(plan.fps * 2.).round().to_string(),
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
    let child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .context("No se pudo iniciar FFmpeg")?;
    let mut process = crate::worker::Process::new(child);
    let child = &mut process.child;
    let mut errors = child.stderr.take().context("Falta stderr de FFmpeg")?;
    let diagnostics = thread::spawn(move || error_tail(&mut errors));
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
            let _ = diagnostics.join();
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
    let bytes = diagnostics.join().unwrap_or_default();
    if !status.success() {
        bail!(
            "FFmpeg ({status}) {}",
            String::from_utf8_lossy(&bytes).trim()
        );
    }
    Ok(())
}

fn error_tail(input: &mut impl Read) -> Vec<u8> {
    const MAX: usize = 4096;
    let mut buf = [0u8; MAX];
    let mut tail = Vec::with_capacity(MAX);
    while let Ok(n) = input.read(&mut buf) {
        if n == 0 {
            break;
        }
        let old = (tail.len() + n).saturating_sub(MAX);
        tail.drain(..old);
        tail.extend_from_slice(&buf[..n]);
    }
    tail
}

#[test]
fn only_keeps_last_error_page() {
    let mut data = vec![b'x'; 100_000];
    data.extend_from_slice(b"last error");
    let result = error_tail(&mut data.as_slice());
    assert_eq!(result.len(), 4096);
    assert!(result.ends_with(b"last error"));
}
