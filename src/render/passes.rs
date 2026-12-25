use super::{
    adapters::Driver,
    graph::{self, VideoPath},
    process, Render,
};
use anyhow::{ensure, Result};
use std::{ops::Range, path::Path, process::Command};

impl Render<'_> {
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
