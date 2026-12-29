use super::{Graph, Plan, Slice, SAMPLE_RATE};
use crate::model::{Clip, Effect, Transition};

// Keep the original clip clock even when rendering one frame or a later segment.
fn edges(clip: &Clip) -> impl Iterator<Item = (&'static str, f64, Transition)> {
    let entry = clip.transition_in.map(|v| ("in", 0., v));
    let exit = clip
        .transition_out
        .map(|v| ("out", (clip.duration - v.seconds).max(0.), v));
    entry.into_iter().chain(exit)
}

pub(super) fn audio(clip: &Clip, slice: &Slice) -> String {
    if !clip.has_transitions() {
        return String::new();
    }
    let samples = |seconds: f64| (seconds * SAMPLE_RATE).round() as u64;
    let mut filters = format!(",asetpts=PTS+{}", samples(slice.offset - clip.offset));
    for (edge, start, effect) in edges(clip) {
        filters.push_str(&format!(
            ",afade=t={edge}:ss={}:ns={}",
            samples(start),
            samples(effect.seconds).max(1)
        ));
    }
    filters + ",asetpts=N/SR/TB"
}

impl Graph<'_> {
    pub(super) fn transitions(
        &mut self,
        filters: &mut String,
        left: i64,
        clip: &Clip,
        slice: &Slice,
        plan: &Plan,
        first: u64,
    ) -> Option<String> {
        let mut motion = String::new();
        let origin = slice.offset - clip.offset - slice.start;
        let elapsed = (origin + plan.time(first)).max(0.);
        let fps = plan.fps;
        filters.push_str(&format!(
            ",settb=AVTB,setpts=round((N/{fps:.8}+{elapsed:.9})/TB),format=yuva420p"
        ));
        let mut masks = String::new();
        for (edge, start, effect) in edges(clip) {
            let d = effect.seconds.max(0.000001);
            match effect.kind {
                Effect::Fade | Effect::White => {
                    let mode = if effect.kind == Effect::Fade {
                        "alpha=1"
                    } else {
                        "c=white"
                    };
                    filters.push_str(&format!(
                        ",fade=t={edge}:st={start:.9}:d={d:.9}:{mode},format=yuva420p"
                    ));
                }
                Effect::Slide => {
                    // Overlay expressions use segment time, not the local input timestamps.
                    let progress = format!("clip((t+({origin:.9})-{start:.9})/{d:.9},0,1)");
                    if edge == "in" {
                        motion.push_str(&format!("+main_w*(1-{progress})"));
                    } else {
                        motion.push_str(&format!("-main_w*{progress}"));
                    }
                }
                Effect::Wipe => {
                    let compare = if edge == "in" { "lt" } else { "gte" };
                    let width = plan.width;
                    let end = start + d;
                    masks.push_str(&format!(
                        ",geq=lum='lum(X,Y)*{compare}(X+({left}),{width}*(T-{start:.9})/{d:.9})':i=nearest:enable='between(t,{start:.9},{end:.9})'"
                    ));
                }
            }
        }
        if !masks.is_empty() {
            // Work on alpha alone and only evaluate the mask during the wipe.
            let label = self.chains.len();
            filters.push_str(&format!(
                ",split[p{label}][a{label}];[a{label}]alphaextract{masks}[m{label}];[p{label}][m{label}]alphamerge"
            ));
        }
        filters.push_str(&format!(",settb=1/{fps:.8},setpts=N+{first}"));
        (!motion.is_empty()).then(|| format!("{left}{motion}"))
    }
}
