use super::{
    adapters::Driver,
    graph::{self, VideoPath},
    plan::AUDIO_RATE,
    process, Plan, Progress, Render,
};
use anyhow::{ensure, Result};
use std::{fs, ops::Range, path::Path, process::Command, sync::atomic::Ordering};

// Only the video rate is adjustable. AAC and the container share the final budget.
fn corrected_rate(rate: u64, actual: u64, target: u64, seconds: f64) -> Option<u64> {
    if actual <= target {
        return None;
    }
    let audio = seconds * AUDIO_RATE as f64 / 8.;
    let factor = (target as f64 - audio) / (actual as f64 - audio);
    let adjusted = (rate as f64 * factor * 0.985 / 1000.).floor() as u64 * 1000;
    let adjusted = adjusted.max(64_000);
    (adjusted < rate).then_some(adjusted)
}

impl Render<'_> {
    pub(super) fn gpu_target(
        &self,
        ranges: &[Range<u64>],
        driver: Driver,
        progress: &impl Fn(Progress),
    ) -> Result<&'static str> {
        // Hardware pre-encoding is internal to each encoder. Check the whole
        // muxed file once and only repeat from the sources for an overshoot.
        let engine = self.run(ranges, driver, false, &|mut p| {
            p.fraction *= 0.8;
            if p.phase == "encoding" {
                p.phase = "optimizing";
            }
            progress(p);
        })?;
        let actual = fs::metadata(self.output)?.len();
        let Some(bitrate) = corrected_rate(
            self.plan.bitrate,
            actual,
            self.plan.bytes,
            self.plan.time(self.plan.frames),
        ) else {
            return Ok(engine);
        };
        ensure!(
            !self.cancelled.load(Ordering::Relaxed),
            "Exportación cancelada"
        );
        let adjusted = Self {
            plan: Plan {
                bitrate,
                ..self.plan.clone()
            },
            ..*self
        };
        progress(Progress {
            fraction: 0.8,
            phase: "adjusting",
            engine,
        });
        adjusted.run(ranges, driver, false, &|mut p| {
            p.fraction = 0.8 + 0.195 * p.fraction;
            p.phase = "adjusting";
            progress(p);
        })
    }

    pub(super) fn two_pass(
        &self,
        range: Range<u64>,
        part: Option<&Path>,
        report: impl Fn(f64, &'static str),
    ) -> Result<()> {
        let seconds = self.plan.time(range.end - range.start);
        let stats = format!("pass-{}", range.start);
        let ffmpeg = std::path::absolute(self.ffmpeg)?;
        let mut first = process::analysis_command(&ffmpeg);
        graph::compose(
            &mut first,
            self.request,
            &self.plan,
            range.clone(),
            self.temp,
            VideoPath::VideoOnly,
        )?;
        self.pass_settings(&mut first, &stats, 1);
        first.args(["-an", "-f", "null", "-"]);
        report(0., "analysis");
        process::run(first, self.cancelled, |t| {
            report(t.min(seconds) * 0.5, "analysis")
        })?;

        let suffix = if self.plan.codec == "hevc" {
            ".log"
        } else {
            "-0.log"
        };
        let file = self.temp.join(format!("{stats}{suffix}"));
        ensure!(
            file.metadata().is_ok_and(|m| m.len() > 0),
            "Faltan los datos de la primera pasada"
        );

        let mut second = process::command(&ffmpeg);
        graph::compose(
            &mut second,
            self.request,
            &self.plan,
            range,
            self.temp,
            VideoPath::Compose(None),
        )?;
        self.pass_settings(&mut second, &stats, 2);
        process::output(&mut second, part.unwrap_or(self.output), part.is_some());
        report(seconds * 0.5, "secondPass");
        process::run(second, self.cancelled, |t| {
            report((seconds + t) * 0.5, "secondPass")
        })
    }

    fn pass_settings(&self, cmd: &mut Command, stats: &str, pass: u8) {
        // Keep codec sidecars local to this job. Relative names avoid drive letters
        // and spaces inside the colon-delimited x265 options.
        cmd.current_dir(self.temp);
        process::encode(cmd, &self.plan, Driver::Cpu, "target", false);
        if self.plan.codec == "hevc" {
            cmd.args([
                "-x265-params",
                &format!("log-level=error:pass={pass}:stats={stats}.log"),
            ]);
        } else {
            cmd.args(["-pass:v", &pass.to_string(), "-passlogfile:v", stats]);
        }
    }
}

#[test]
fn gpu_correction_reserves_audio_and_only_retries_an_overshoot() {
    assert_eq!(corrected_rate(2_000_000, 999_999, 1_000_000, 3.), None);
    assert_eq!(corrected_rate(2_000_000, 1_000_000, 1_000_000, 3.), None);
    assert_eq!(
        corrected_rate(2_000_000, 1_240_000, 740_000, 10.),
        Some(985_000)
    );
    assert_eq!(corrected_rate(64_000, 1_240_000, 740_000, 10.), None);
}
