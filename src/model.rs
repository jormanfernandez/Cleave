use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Audio {
    pub codec: String,
    pub label: String,
    pub bitrate: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub width: u32,
    pub height: u32,
    pub codec: String,
    pub bitrate: u64,
    pub fps: f64,
    pub duration: f64,
    pub audio: Vec<Audio>,
    pub bytes: u64,
    pub hdr: bool,
    #[serde(default)]
    pub display_checked: bool,
    #[serde(default)]
    pub direct_compatible: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(
        default,
        rename = "autoName",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub auto_name: bool,
    pub gain: f64,
    pub muted: bool,
    pub locked: bool,
}

fn unit_scale() -> f64 {
    1.0
}
fn is_unit(value: &f64) -> bool {
    *value == 1.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Fade,
    White,
    Slide,
    Wipe,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Transition {
    pub kind: Effect,
    pub seconds: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    #[serde(default, rename = "agentKey", skip_serializing_if = "String::is_empty")]
    pub agent_key: String,
    pub group: String,
    pub track: String,
    pub asset: String,
    pub stream: usize,
    pub start: f64,
    pub offset: f64,
    pub duration: f64,
    #[serde(
        default,
        rename = "transitionIn",
        skip_serializing_if = "Option::is_none"
    )]
    pub transition_in: Option<Transition>,
    #[serde(
        default,
        rename = "transitionOut",
        skip_serializing_if = "Option::is_none"
    )]
    pub transition_out: Option<Transition>,
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    #[serde(
        default = "unit_scale",
        rename = "stretchX",
        skip_serializing_if = "is_unit"
    )]
    pub stretch_x: f64,
    #[serde(
        default = "unit_scale",
        rename = "stretchY",
        skip_serializing_if = "is_unit"
    )]
    pub stretch_y: f64,
    pub fit: String,
    pub crop: Vec<f64>,
    pub filter: String,
    pub blur: f64,
    pub gain: f64,
    pub text: String,
    pub size: f64,
    pub color: String,
    #[serde(rename = "box")]
    pub box_bg: bool,
}

impl Clip {
    pub fn has_transitions(&self) -> bool {
        self.transition_in.is_some() || self.transition_out.is_some()
    }

    pub fn valid_transitions(&self, track: &str) -> bool {
        let mut total = 0.;
        for effect in [self.transition_in, self.transition_out]
            .into_iter()
            .flatten()
        {
            if effect.seconds <= 0.
                || !(track == "video" || track == "audio" && effect.kind == Effect::Fade)
            {
                return false;
            }
            total += effect.seconds;
        }
        total <= self.duration + 1e-7
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub notes: String,
    pub ratio: f64,
    #[serde(
        default,
        rename = "canvasShortSide",
        skip_serializing_if = "Option::is_none"
    )]
    pub canvas_short_side: Option<f64>,
    pub master: f64,
    pub assets: Vec<Asset>,
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    pub markers: Vec<f64>,
}

impl Project {
    pub fn valid_canvas(&self) -> bool {
        (self.ratio == 0. || (0.125..=8.).contains(&self.ratio))
            && self
                .canvas_short_side
                .is_none_or(|side| self.ratio > 0. && side > 0. && side <= 65_535.)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub resolution: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaler: Option<String>,
    #[serde(default, rename = "targetMB", skip_serializing_if = "Option::is_none")]
    pub target_mb: Option<f64>,
    pub encoder: String,
    pub codec: String,
    pub mode: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Job {
    #[serde(rename = "jobId")]
    pub job_id: String,
    pub phase: String,
    pub engine: String,
    pub state: String,
    pub progress: f64,
    pub message: String,
    pub output: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Export {
    pub project: Project,
    pub preset: Preset,
    pub titles: HashMap<String, String>,
    #[serde(default)]
    pub regions: HashMap<String, [u32; 4]>,
}
