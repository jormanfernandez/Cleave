use super::*;
use crate::model::{Effect, Transition};
use crate::render::{render, tests::sample, Encoders};
use std::sync::atomic::AtomicBool;

const FFMPEG: &str = "bin/ffmpeg.exe";

fn composed(req: &Export, temp: &Path, direct: Option<&str>) -> Result<Command> {
    let plan = Plan::new(&req.project, &req.preset)?;
    let mut cmd = Command::new(FFMPEG);
    cmd.args(["-nostdin", "-v", "error", "-xerror"]);
    compose(
        &mut cmd,
        req,
        &plan,
        0..plan.frames,
        temp,
        direct.map_or(VideoPath::Compose(None), |s| {
            VideoPath::Direct(Driver::Amd, s)
        }),
    )?;
    Ok(cmd)
}

#[test]
fn experimental_paths_use_their_own_device_and_scaler() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("sample.mp4");
    fs::write(&path, b"data")?;
    let mut req = sample();
    req.project.assets[0].path = path.to_string_lossy().into_owned();
    req.preset.resolution = 1080;
    let plan = Plan::new(&req.project, &req.preset)?;
    for (driver, device, scale) in [
        (Driver::Nvidia, "cuda", "scale_cuda"),
        (Driver::Intel, "qsv", "scale_qsv"),
    ] {
        let filter = driver.scale(plan.width, plan.height).unwrap();
        let mut cmd = Command::new(FFMPEG);
        compose(
            &mut cmd,
            &req,
            &plan,
            0..plan.frames,
            dir.path(),
            VideoPath::Direct(driver, &filter),
        )?;
        let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
        assert!(args
            .windows(4)
            .any(|a| a == ["-hwaccel", device, "-hwaccel_output_format", device]));
        let graph = fs::read_to_string(dir.path().join("graph.txt"))?;
        assert!(graph.contains(&format!("{scale}=w=1920:h=1080")));
        assert!(!graph.contains("_amf") && !graph.contains("format=yuv420p"));
    }
    Ok(())
}

#[test]
fn changed_source_stops_before_encoding_or_copying() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("source.mp4");
    fs::write(&path, b"short")?;
    let mut req = sample();
    let asset = &mut req.project.assets[0];
    asset.bytes = 100;
    asset.path = path.to_string_lossy().into_owned();
    req.project.clips[0].duration = asset.duration;
    let output = dir.path().join("out.mp4");
    for encoder in ["auto", "cpu"] {
        req.preset.encoder = encoder.into();
        let error = render(
            &Encoders::new(Path::new("unused")),
            &req,
            &output,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap_err();
        assert!(error.to_string().contains("Cambió el tamaño"));
        assert!(!output.exists());
    }
    Ok(())
}

#[test]
fn texture_path_keeps_hardware_frames_through_the_video_output() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("source.mp4");
    fs::write(&path, b"sample")?;
    let mut req = sample();
    req.project.assets[0].path = path.to_string_lossy().into_owned();
    req.project.clips[0].offset = 0.125;
    let filter = "scale_d3d11=1920:1080";
    let cmd = composed(&req, dir.path(), Some(filter))?;
    let args = cmd
        .get_args()
        .map(|a| a.to_str().unwrap())
        .collect::<Vec<_>>();
    assert!(args.windows(8).any(|a| a
        == [
            "-hwaccel",
            "d3d11va",
            "-hwaccel_device",
            "cleave",
            "-hwaccel_output_format",
            "d3d11",
            "-extra_hw_frames",
            "34"
        ]));
    assert!(args.contains(&"-noaccurate_seek") && !args.contains(&"-t"));
    let graph = fs::read_to_string(dir.path().join("graph.txt"))?;
    assert!(graph.contains(filter));
    assert!(graph.contains("trim=end_frame=480"));
    assert!(!graph.contains("yuv420p") && !graph.contains("overlay"));
    Ok(())
}

fn variable_rate_input(temp: &Path) -> Result<Export> {
    let source = temp.join("vfr.mp4");
    let status = Command::new(FFMPEG)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x90:r=30:d=3",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=1003:duration=3:sample_rate=48000",
        ])
        .args(["-vf", "select='not(between(n,9,19))'", "-fps_mode", "vfr"])
        .args([
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-c:a",
            "alac",
            "-movflags",
            "+faststart",
        ])
        .arg(&source)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    let p = &mut req.project;
    let mut asset = crate::media::probe(Path::new("bin"), &source)?;
    asset.id = p.clips[0].asset.clone();
    p.assets[0] = asset;
    let mut audio = p.tracks[0].clone();
    audio.id = "audio".into();
    audio.kind = "audio".into();
    let mut sound = p.clips[0].clone();
    sound.id = "sound".into();
    sound.track = audio.id.clone();
    p.tracks.push(audio);
    p.clips.push(sound);
    req.preset.encoder = "cpu".into();
    Ok(req)
}

fn stream_hashes(mut cmd: Command) -> Result<String> {
    let result = cmd
        .args([
            "-fps_mode",
            "passthrough",
            "-c:v",
            "rawvideo",
            "-c:a",
            "pcm_s16le",
        ])
        .args(["-f", "streamhash", "-hash", "sha256", "-"])
        .output()?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(String::from_utf8(result.stdout)?)
}

fn video_frames(req: &Export, temp: &Path, frames: Range<u64>) -> Result<Vec<u8>> {
    let plan = Plan::new(&req.project, &req.preset)?;
    let mut cmd = Command::new(FFMPEG);
    cmd.args(["-v", "error", "-xerror"]);
    compose(&mut cmd, req, &plan, frames, temp, VideoPath::VideoOnly)?;
    let output = cmd
        .args(["-pix_fmt", "gray", "-f", "rawvideo", "-"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn transitions_use_clip_time_for_stills_video_and_partial_renders() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut req = variable_rate_input(dir.path())?;
    for clip in &mut req.project.clips {
        clip.start = 0.5;
        clip.duration = 2.;
    }
    let plan = Plan::new(&req.project, &req.preset)?;
    let fps = plan.fps;
    let at = |t: f64| ((t + 0.5) * fps - 1e-6).ceil() as u64;
    let pixels = (plan.width * plan.height) as usize;
    for kind in [Effect::Fade, Effect::White, Effect::Wipe, Effect::Slide] {
        let clip = &mut req.project.clips[0];
        let effect = Some(Transition { kind, seconds: 0.6 });
        clip.transition_in = effect;
        clip.transition_out = effect;
        let frames = video_frames(&req, dir.path(), 0..plan.frames)?;
        assert_eq!(frames.len(), pixels * plan.frames as usize);
        let frame = |n: u64| &frames[n as usize * pixels..(n as usize + 1) * pixels];
        let mean = |n: u64| frame(n).iter().map(|&v| u64::from(v)).sum::<u64>() / pixels as u64;
        assert!(mean(at(1.)) > 70);
        if kind == Effect::White {
            assert!(mean(at(0.)) > 220 && mean(plan.frames - 1) > 220);
        } else {
            assert!(mean(at(0.)) < 18 && mean(plan.frames - 1) < 20, "{kind:?}");
        }
        for n in [at(0.25), at(1.75)] {
            let single = video_frames(&req, dir.path(), n..n + 1)?;
            assert_eq!(single.len(), pixels);
            let diff: usize = frame(n)
                .iter()
                .zip(single)
                .map(|(&a, b)| a.abs_diff(b) as usize)
                .sum();
            assert!(
                diff < 3 * pixels,
                "slice of {kind:?} at {n} differs by {}",
                diff / pixels
            );
        }
    }
    let still = dir.path().join("still.png");
    assert!(Command::new(FFMPEG)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=white:s=160x90",
            "-frames:v",
            "1"
        ])
        .arg(&still)
        .status()?
        .success());
    let asset = &mut req.project.assets[0];
    asset.path = still.to_string_lossy().into_owned();
    asset.kind = "image".into();
    asset.bytes = 0;
    req.project.clips[0].transition_in = Some(Transition {
        kind: Effect::Fade,
        seconds: 1.,
    });
    let frames = video_frames(&req, dir.path(), 0..75)?;
    assert_eq!(frames.len(), pixels * 75);
    assert!(frames[pixels * 15] < 5);
    assert!((120..135).contains(&frames[pixels * 30]));
    assert!(frames[pixels * 45] > 245);
    Ok(())
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn audio_envelope_survives_slice_boundaries() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut req = variable_rate_input(dir.path())?;
    for clip in &mut req.project.clips {
        clip.duration = 2.;
    }
    let sound = &mut req.project.clips[1];
    sound.transition_in = Some(Transition {
        kind: Effect::Fade,
        seconds: 0.6,
    });
    sound.transition_out = sound.transition_in;
    let plan = Plan::new(&req.project, &req.preset)?;
    let render = |range| -> Result<Vec<i16>> {
        let mut cmd = Command::new(FFMPEG);
        cmd.args(["-v", "error", "-xerror"]);
        compose(
            &mut cmd,
            &req,
            &plan,
            range,
            dir.path(),
            VideoPath::Compose(None),
        )?;
        let mut audio = Command::new(FFMPEG);
        for arg in cmd.get_args() {
            audio.arg(arg);
            if arg == "[vout]" {
                audio.args(["-f", "null", "NUL"]);
            }
        }
        let pcm = audio.args(["-f", "s16le", "-"]).output()?;
        assert!(
            pcm.status.success(),
            "{}",
            String::from_utf8_lossy(&pcm.stderr)
        );
        Ok(pcm
            .stdout
            .chunks_exact(2)
            .map(|v| i16::from_le_bytes([v[0], v[1]]))
            .collect())
    };
    let full = render(0..plan.frames)?;
    let peak = |s: &[i16]| s.iter().map(|x| x.unsigned_abs()).max().unwrap();
    let level = peak(&full);
    assert!(
        level > 1000
            && peak(&full[..960]) < level / 30
            && peak(&full[full.len() - 960..]) < level / 30
    );
    let first = (0.3 * plan.fps).round() as u64;
    let segment = render(first..first + 1)?;
    let ratio = f64::from(peak(&segment)) / f64::from(level);
    assert!((0.45..0.65).contains(&ratio), "{ratio}");
    Ok(())
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn cuts_match_visible_frames_and_exact_pcm_samples_on_a_shared_input() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut req = variable_rate_input(dir.path())?;
    // Original frame 8 remains visible until frame 20 at 0.6667 s.
    for (offset, sample, frames) in [
        (0.125, 6000, "trim=start_frame=3:end_frame=6"),
        (
            0.400,
            19200,
            "trim=start_frame=8:end_frame=9,tpad=stop_mode=clone:stop=2",
        ),
        (1.125, 54000, "trim=start_frame=22:end_frame=25"),
    ] {
        for clip in &mut req.project.clips {
            clip.offset = offset;
            clip.duration = 0.1;
        }
        let actual = composed(&req, dir.path(), None)?;
        assert_eq!(actual.get_args().filter(|arg| *arg == "-i").count(), 1);
        let mut reference = Command::new(FFMPEG);
        reference.args(["-v", "error", "-i"]).arg(&req.project.assets[0].path)
            .args(["-map", "0:v:0", "-map", "0:a:0"])
            .args(["-vf", &format!("{frames},setpts=PTS-STARTPTS")])
            .args(["-af", &format!(
                "aformat=sample_fmts=fltp:channel_layouts=stereo,atrim=start_sample={sample}:end_sample={},asetpts=N/SR/TB",
                sample + 4800
            )]);
        assert_eq!(
            stream_hashes(actual)?,
            stream_hashes(reference)?,
            "offset {offset}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn truncated_packet_does_not_publish_a_frozen_video() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut req = variable_rate_input(dir.path())?;
    let asset = &mut req.project.assets[0];
    let cut = asset.bytes / 2;
    fs::OpenOptions::new()
        .write(true)
        .open(&asset.path)?
        .set_len(cut)?;
    // Simulate an already-truncated file imported with intact faststart metadata.
    asset.bytes = cut;
    for clip in &mut req.project.clips {
        clip.duration = asset.duration;
    }
    let output = dir.path().join("out.mp4");
    let error = render(
        &Encoders::new(Path::new(FFMPEG)),
        &req,
        &output,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap_err();
    assert!(error.to_string().contains("FFmpeg"));
    assert!(!output.exists());
    Ok(())
}
