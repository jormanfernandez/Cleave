mod amd;
mod intel;
mod nvidia;
mod probe;
#[cfg(test)]
mod tests;

use anyhow::{bail, ensure, Result};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Driver {
    Amd,
    Nvidia,
    Intel,
    Cpu,
}

const HARDWARE: [Driver; 3] = [Driver::Amd, Driver::Nvidia, Driver::Intel];
const CODECS: [&str; 3] = ["av1", "hevc", "h264"];

impl Driver {
    pub fn selection(value: &str) -> Result<Option<Self>> {
        Ok(Some(match value {
            "auto" => return Ok(None),
            "amd" => Self::Amd,
            "nvidia" => Self::Nvidia,
            "intel" => Self::Intel,
            "cpu" => Self::Cpu,
            _ => bail!("Motor de exportación inválido"),
        }))
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Amd => "AMD AMF",
            Self::Nvidia => "NVIDIA NVENC",
            Self::Intel => "Intel Quick Sync",
            Self::Cpu => "CPU",
        }
    }

    pub fn direct_label(self) -> &'static str {
        match self {
            Self::Amd => "AMD AMF · D3D11 directo",
            Self::Nvidia => "NVIDIA NVENC · CUDA directo",
            Self::Intel => "Intel Quick Sync · QSV directo",
            Self::Cpu => self.label(),
        }
    }

    pub fn scale(self, w: u32, h: u32) -> Option<String> {
        Some(match self {
            Self::Amd => amd::scale(w, h),
            Self::Nvidia => nvidia::scale(w, h),
            Self::Intel => intel::scale(w, h),
            Self::Cpu => return None,
        })
    }

    pub fn decode(self, cmd: &mut Command, direct: bool) {
        match self {
            Self::Amd => amd::decode(cmd, direct),
            Self::Nvidia => nvidia::decode(cmd, direct),
            Self::Intel => intel::decode(cmd, direct),
            Self::Cpu => {}
        }
    }

    pub fn optimize(self, cmd: &mut Command, codec: &str, size: (u32, u32)) {
        match self {
            Self::Amd => amd::optimize(cmd, size),
            Self::Nvidia => nvidia::optimize(cmd),
            Self::Intel => intel::optimize(cmd, codec),
            Self::Cpu => {}
        }
    }

    pub fn encode(self, cmd: &mut Command, codec: &str, quality: bool, direct: bool) {
        match self {
            Self::Amd => amd::encode(cmd, codec, quality),
            Self::Nvidia => nvidia::encode(cmd, codec, quality),
            Self::Intel => intel::encode(cmd, codec, quality),
            Self::Cpu => software(cmd, codec, quality),
        }
        if !direct {
            cmd.args([
                "-pix_fmt",
                if self == Self::Intel {
                    "nv12"
                } else {
                    "yuv420p"
                },
            ]);
        }
    }
}

fn software(cmd: &mut Command, codec: &str, quality: bool) {
    if codec == "av1" {
        cmd.args([
            "-c:v",
            "libaom-av1",
            "-cpu-used",
            if quality { "5" } else { "7" },
            "-row-mt",
            "1",
            "-threads",
            "8",
        ]);
    } else {
        cmd.args([
            "-c:v",
            if codec == "hevc" {
                "libx265"
            } else {
                "libx264"
            },
            "-preset",
            if quality { "medium" } else { "fast" },
        ]);
        if codec == "hevc" {
            cmd.args(["-x265-params", "log-level=error"]);
        }
    }
}

// The FFmpeg build may expose an encoder even on machines without that GPU.
// Probe on demand, once per codec and profile per Studio, including concurrent requests.
pub struct Encoders {
    pub(super) ffmpeg: PathBuf,
    detected: OnceLock<Vec<Driver>>,
    codecs: [OnceLock<Vec<Driver>>; CODECS.len()],
    optimizer: [OnceLock<Vec<Driver>>; CODECS.len()],
}

impl Encoders {
    pub fn new(ffmpeg: &Path) -> Self {
        Self {
            ffmpeg: ffmpeg.to_owned(),
            detected: OnceLock::new(),
            codecs: Default::default(),
            optimizer: Default::default(),
        }
    }

    fn available(&self, codec: &str, target: bool) -> &[Driver] {
        self.available_with(codec, target, |driver| {
            probe::encode(&self.ffmpeg, driver, codec, target)
        })
    }

    fn available_with(
        &self,
        codec: &str,
        target: bool,
        mut supported: impl FnMut(Driver) -> bool,
    ) -> &[Driver] {
        let Some(index) = CODECS.iter().position(|c| *c == codec) else {
            return &[];
        };
        let cache = if target {
            &self.optimizer
        } else {
            &self.codecs
        };
        cache[index].get_or_init(|| {
            self.detected
                .get_or_init(probe::detect)
                .iter()
                .copied()
                .filter(|&driver| supported(driver))
                .collect()
        })
    }

    pub(super) fn options(&self, codec: &str, target: bool) -> serde_json::Value {
        let available = self.available(codec, target);
        let preferred = available.first().copied().unwrap_or(Driver::Cpu);
        serde_json::json!({
            "preferred": preferred,
            "hardware": HARDWARE.map(|driver| serde_json::json!({
                "id": driver,
                "label": driver.label(),
                "experimental": driver != Driver::Amd,
                "available": available.contains(&driver)
            }))
        })
    }

    pub(super) fn candidates(
        &self,
        codec: &str,
        selected: Option<Driver>,
        target: bool,
    ) -> Result<Vec<Driver>> {
        if let Some(driver) = selected {
            ensure!(
                driver == Driver::Cpu || self.available(codec, target).contains(&driver),
                "{} no está disponible para {}. Elegí Automática o CPU.",
                driver.label(),
                codec.to_uppercase()
            );
            return Ok(vec![driver]);
        }
        let mut drivers = self.available(codec, target).to_vec();
        drivers.push(Driver::Cpu);
        Ok(drivers)
    }
}
