use super::*;
use serde_json::json;
use std::process::Command;

pub(super) fn sample() -> Export {
    serde_json::from_value(json!({
        "project": {
            "id":"p", "name":"Test", "notes":"", "ratio":0, "master":1, "markers":[],
            "assets":[{"id":"a","name":"Sample","path":"","kind":"video","width":3840,
                "height":2160,"fps":60,"duration":15,"codec":"av1","bitrate":30_000_000,
                "bytes":0,"hdr":false,"audio":[{"codec":"aac","label":"Game","bitrate":192000}]}],
            "tracks":[{"id":"v","kind":"video","name":"V","gain":1,"muted":false,"locked":false}],
            "clips":[{"id":"x","track":"v","asset":"a","group":"","stream":0,
                "start":0,"offset":0,"duration":8,"x":0.5,"y":0.5,"zoom":1,"fit":"contain",
                "crop":[0,0,0,0],"filter":"none","blur":0,"gain":1,
                "text":"","color":"#ffffff","size":6,"box":false}],
        },
        "titles":{},
        "preset":{"resolution":0,"codec":"auto","encoder":"auto","mode":"balanced"}
    }))
    .unwrap()
}

#[test]
fn balanced_uses_source_bitrate_and_mixed_audio() {
    let mut req = sample();
    let plan = Plan::new(&req.project, &req.preset).unwrap();
    assert_eq!(plan.bytes, 30_192_000);
    assert_eq!(plan.codec, "av1");
    assert_eq!(plan.fps, 60.);
    req.preset.mode = "small".into();
    assert_eq!(
        Plan::new(&req.project, &req.preset).unwrap().bitrate,
        18_000_000
    );
}

#[test]
fn only_intact_balanced_video_bypasses_encoding() {
    let mut req = sample();
    req.project.assets[0].path = "source.mp4".into();
    req.project.clips[0].duration = 15.;
    let plan = Plan::new(&req.project, &req.preset).unwrap();
    assert!(plan.can_copy(&req));
    req.project.clips[0].duration = 14.99;
    assert!(!plan.can_copy(&req));
    req.project.clips[0].duration = 15.;
    req.project.clips[0].blur = 1.;
    assert!(!plan.can_copy(&req));
    req.project.clips[0].blur = 0.;
    req.project.clips[0].transition_in = Some(crate::model::Transition {
        kind: crate::model::Effect::Fade,
        seconds: 1.,
    });
    assert!(!plan.can_copy(&req));
    req.project.clips[0].transition_in = None;
    req.preset.mode = "small".into();
    assert!(!plan.can_copy(&req));
}

#[test]
fn direct_rendering_requires_compatible_source_and_preserves_quality_mode() {
    let mut req = sample();
    let direct = |r: &Export| {
        let worker = Render {
            request: r,
            plan: Plan::new(&r.project, &r.preset).unwrap(),
            temp: Path::new("."),
            output: Path::new("out.mp4"),
            ffmpeg: Path::new("ffmpeg.exe"),
            cancelled: &AtomicBool::new(false),
        };
        worker.direct_filters(Driver::Amd)
    };
    assert!(direct(&req).is_none());
    req.project.assets[0].direct_compatible = true;
    assert_eq!(direct(&req).unwrap(), "setsar=1");
    req.project.clips[0].transition_out = Some(crate::model::Transition {
        kind: crate::model::Effect::Slide,
        seconds: 1.,
    });
    assert!(direct(&req).is_none());
    req.project.clips[0].transition_out = None;
    req.preset.resolution = 1080;
    assert!(direct(&req).unwrap().contains("vpp_amf"));
    req.preset.mode = "quality".into();
    assert!(direct(&req).is_none());
    req.preset.mode = "balanced".into();
    req.project.clips[0].filter = "warm".into();
    assert!(direct(&req).is_none());
    req.project.clips[0].filter = "none".into();
    req.project.clips[0].crop[0] = 0.2;
    assert!(direct(&req).is_none());
}

#[test]
fn independent_axes_change_render_size_and_disable_passthrough() {
    let mut req = sample();
    req.project.assets[0].path = "source.mp4".into();
    req.project.clips[0].duration = 15.;
    let plan = Plan::new(&req.project, &req.preset).unwrap();
    assert!(plan.can_copy(&req));
    req.project.clips[0].stretch_x = 0.5;
    assert!(!plan.can_copy(&req));
    let asset = &req.project.assets[0];
    let c = &mut req.project.clips[0];
    let layer = visual::layer(&plan, c, asset).unwrap();
    assert_eq!(
        (layer.x, layer.y, layer.width, layer.height),
        (960, 0, 1920, 2160)
    );
    c.stretch_y = 0.25;
    let layer = visual::layer(&plan, c, asset).unwrap();
    assert_eq!(
        (layer.x, layer.y, layer.width, layer.height),
        (960, 810, 1920, 540)
    );
    c.stretch_y = 0.;
    assert!(visual::layer(&plan, c, asset).is_err());
}

#[test]
fn crop_uses_native_pixels_until_an_export_resolution_is_chosen() {
    let mut req = sample();
    let project = &mut req.project;
    (project.assets[0].width, project.assets[0].height) = (1408, 1190);
    project.ratio = 982. / 808.;
    project.canvas_short_side = Some(808.);
    project.clips[0].fit = "cover".into();
    for (left, top) in [(0, 0), (426, 382), (212, 190)] {
        project.clips[0].crop = vec![
            left as f64 / 1408.,
            top as f64 / 1190.,
            (426 - left) as f64 / 1408.,
            (382 - top) as f64 / 1190.,
        ];
        for (resolution, w, h) in [(0, 982, 808), (1080, 1312, 1080)] {
            req.preset.resolution = resolution;
            let plan = Plan::new(project, &req.preset).unwrap();
            assert_eq!((plan.width, plan.height), (w, h));
            let layer = visual::layer(&plan, &project.clips[0], &project.assets[0]).unwrap();
            assert_eq!((layer.x, layer.y, layer.width, layer.height), (0, 0, w, h));
            assert!(layer
                .filters
                .starts_with(&format!("crop=982:808:{left}:{top}:exact=1")));
            assert_eq!(layer.filters.contains("scale="), resolution != 0);
        }
    }
}

#[test]
fn custom_export_keeps_either_requested_side_and_validates_scalers() {
    let mut req = sample();
    req.project.ratio = 982. / 808.;
    req.project.canvas_short_side = Some(808.);
    let check = |r: &Export| Plan::new(&r.project, &r.preset).map(|p| (p.width, p.height));
    req.preset.width = Some(1964);
    assert_eq!(check(&req).unwrap(), (1964, 1616));
    req.preset.width = None;
    req.preset.height = Some(1080);
    assert_eq!(check(&req).unwrap(), (1312, 1080));
    for w in [0, 1311, 1920, 9999] {
        req.preset.width = Some(w);
        assert!(check(&req).is_err());
    }
    req.preset.width = Some(1312);
    assert_eq!(check(&req).unwrap(), (1312, 1080));
    req.preset.resolution = 1080;
    assert!(check(&req).is_err());
    req.preset.resolution = 0;
    req.preset.scaler = Some("lanczos,extra".into());
    assert!(check(&req).is_err());
}

#[test]
fn target_size_budgets_audio_and_muxing_and_disallows_video_copy() {
    let mut req = sample();
    req.project.assets[0].path = "input.mp4".into();
    req.project.clips[0].duration = 15.;
    let plan = |r: &Export| Plan::new(&r.project, &r.preset);
    assert!(plan(&req).unwrap().can_copy(&req));
    req.preset.target_mb = Some(25.);
    assert!(plan(&req).is_err());
    req.preset.mode = "target".into();
    let p = plan(&req).unwrap();
    assert_eq!(p.bytes, 25_000_000);
    assert_eq!(p.driver, None);
    assert!(!p.can_copy(&req));
    let budget = (p.bitrate + plan::AUDIO_RATE) * 15 / 8;
    assert!((24_600_000..24_625_000).contains(&budget));
    for (encoder, driver) in [
        ("cpu", Driver::Cpu),
        ("amd", Driver::Amd),
        ("nvidia", Driver::Nvidia),
        ("intel", Driver::Intel),
    ] {
        req.preset.encoder = encoder.into();
        let manual = plan(&req).unwrap();
        assert_eq!(manual.driver, Some(driver));
        assert_eq!(manual.bitrate, p.bitrate);
        assert!(!manual.can_copy(&req));
    }
    req.preset.encoder = "auto".into();
    for size in [
        None,
        Some(0.),
        Some(-5.),
        Some(0.1),
        Some(9999.),
        Some(f64::NAN),
    ] {
        req.preset.target_mb = size;
        assert!(plan(&req).is_err());
    }
    req.preset.target_mb = None;
    req.preset.mode = "lossless".into();
    let p = plan(&req).unwrap();
    assert_eq!(p.codec, "h264");
    assert_eq!(p.driver, Some(Driver::Cpu));
    assert!(!p.can_copy(&req));
    req.preset.encoder = "amd".into();
    assert!(plan(&req).is_err());
}

#[test]
fn portrait_zoom_crops_before_scaling() {
    let mut req = sample();
    req.project.ratio = 9. / 16.;
    req.preset.resolution = 1080;
    let plan = Plan::new(&req.project, &req.preset).unwrap();
    assert_eq!((plan.width, plan.height), (1080, 1920));
    let clip = &mut req.project.clips[0];
    clip.fit = "cover".into();
    clip.zoom = 10.;
    let layer = visual::layer(&plan, clip, &req.project.assets[0]).unwrap();
    assert!(layer.width <= 1120 && layer.height <= 1960);
    assert!(layer.filters.starts_with("crop="));
    clip.filter = "none;unexpected".into();
    assert!(visual::layer(&plan, clip, &req.project.assets[0]).is_err());
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn portrait_with_overlays_ends_on_the_same_frame_as_audio() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("source.mp4");
    let output = dir.path().join("portrait.mp4");
    let bin = Path::new("bin/ffmpeg.exe");
    let status = Command::new(bin)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=160x90:r=60:d=21",
            "-c:v",
            "libx264",
        ])
        .arg(&original)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    req.preset.codec = "h264".into();
    req.preset.encoder = "cpu".into();
    req.project.ratio = 9. / 16.;
    let asset = &mut req.project.assets[0];
    asset.path = original.to_string_lossy().into_owned();
    asset.width = 160;
    asset.height = 90;
    asset.duration = 21.;
    asset.codec = "h264".into();
    asset.audio.clear();
    let clip = &mut req.project.clips[0];
    clip.duration = 20.3;
    clip.offset = 0.5;
    clip.stretch_x = 0.65;
    let mut title = clip.clone();
    title.asset.clear();
    title.id = "title".into();
    title.track = "t".into();
    title.start = 0.3;
    title.duration = 2.25;
    let mut track = req.project.tracks[0].clone();
    track.id = "t".into();
    track.kind = "text".into();
    req.project.tracks.insert(0, track);
    req.project.clips.push(title);
    let png = Command::new(bin)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=90x160",
            "-frames:v",
            "1",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .output()?;
    assert!(png.status.success());
    use base64::{engine::general_purpose::STANDARD, Engine};
    req.titles
        .insert("title".into(), STANDARD.encode(png.stdout));
    render(
        &Encoders::new(bin),
        &req,
        &output,
        &AtomicBool::new(false),
        |_| {},
    )?;
    let probe = Command::new("bin/ffprobe.exe")
        .args(["-v", "error", "-show_streams", "-of", "json"])
        .arg(output)
        .output()?;
    let result: serde_json::Value = serde_json::from_slice(&probe.stdout)?;
    let streams = &result["streams"];
    assert_eq!(streams[0]["nb_frames"], "1218");
    assert_eq!(streams[0]["duration"], "20.300000");
    assert_eq!(streams[1]["duration"], streams[0]["duration"]);
    Ok(())
}

#[test]
fn rejects_invalid_sizes_gains_and_encoder_arguments() {
    let mut req = sample();
    req.preset.encoder = "other".into();
    assert!(Plan::new(&req.project, &req.preset).is_err());
    req.preset.encoder = "auto".into();
    req.project.ratio = 1e10;
    assert!(Plan::new(&req.project, &req.preset).is_err());
    req.project.ratio = 1.;
    for side in [0., -1., f64::NAN, 65536.] {
        req.project.canvas_short_side = Some(side);
        assert!(Plan::new(&req.project, &req.preset).is_err());
    }
    req.project.canvas_short_side = None;
    req.project.ratio = 0.;
    req.project.clips[0].gain = -1.;
    assert!(Plan::new(&req.project, &req.preset).is_err());
}

#[test]
fn cancellation_and_existing_destinations_do_not_write_anything() {
    let req = sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.mp4");
    let stop = AtomicBool::new(true);
    let export = || {
        render(
            &Encoders::new(Path::new("unused")),
            &req,
            &path,
            &stop,
            |_| {},
        )
    };
    assert!(export().unwrap_err().to_string().contains("cancelada"));
    assert!(!path.exists());
    fs::write(&path, b"original").unwrap();
    stop.store(false, Ordering::Relaxed);
    assert!(export().unwrap_err().to_string().contains("existe"));
    assert_eq!(fs::read(path).unwrap(), b"original");
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe"]
fn cancelling_during_encoding_removes_partial_output() -> Result<()> {
    let mut req = sample();
    req.project.tracks[0].muted = true;
    req.project.clips[0].duration = 180.;
    req.preset.codec = "h264".into();
    req.preset.encoder = "cpu".into();
    req.preset.resolution = 720;
    let dir = tempfile::tempdir()?;
    let out = dir.path().join("cancel.mp4");
    let stop = AtomicBool::new(false);
    let result = render(
        &Encoders::new(Path::new("bin/ffmpeg.exe")),
        &req,
        &out,
        &stop,
        |_| stop.store(true, Ordering::Relaxed),
    );
    assert!(result.unwrap_err().to_string().contains("cancelada"));
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

fn video_digest(media: &Path) -> Result<Vec<u8>> {
    let digest = Command::new("bin/ffmpeg.exe")
        .args(["-v", "error", "-i"])
        .arg(media)
        .args([
            "-map", "0:v:0", "-c:v", "copy", "-f", "hash", "-hash", "sha256", "-",
        ])
        .output()?;
    assert!(digest.status.success() && digest.stdout.starts_with(b"SHA256="));
    Ok(digest.stdout)
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe"]
fn lossless_preserves_scaled_frames_and_two_pass_uses_the_original() -> Result<()> {
    use std::cell::RefCell;
    let ffmpeg = Path::new("bin/ffmpeg.exe");
    let dir = tempfile::tempdir()?;
    let input = dir.path().join("prueba con acento á.mp4");
    let status = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:r=24:d=1",
            "-c:v",
            "libx264",
        ])
        .arg(&input)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    let asset = &mut req.project.assets[0];
    asset.path = input.to_string_lossy().into_owned();
    asset.codec = "h264".into();
    (asset.width, asset.height, asset.fps, asset.duration) = (320, 180, 24., 1.);
    req.project.clips[0].duration = 1.;
    let encoders = Encoders::new(ffmpeg);
    let stop = AtomicBool::new(false);
    let pixels = |file: &Path, filter: &str| -> Result<Vec<u8>> {
        let result = Command::new(ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(file)
            .args([
                "-vf", filter, "-an", "-pix_fmt", "yuv420p", "-f", "hash", "-",
            ])
            .output()?;
        assert!(result.status.success() && !result.stdout.is_empty());
        Ok(result.stdout)
    };
    let original = pixels(&input, "null")?;
    req.preset.mode = "lossless".into();
    req.preset.width = Some(640);
    for scaler in ["lanczos", "spline", "neighbor"] {
        req.preset.scaler = Some(scaler.into());
        let out = dir.path().join(format!("{scaler}.mp4"));
        render(&encoders, &req, &out, &stop, |_| {})?;
        let flags = if scaler == "neighbor" {
            scaler.into()
        } else {
            format!("{scaler}+accurate_rnd")
        };
        let scale = format!("scale=640:360:flags={flags}:out_color_matrix=bt709:out_range=tv");
        assert_eq!(pixels(&out, "null")?, pixels(&input, &scale)?, "{scaler}");
    }
    req.preset.width = None;
    req.preset.scaler = None;
    req.preset.mode = "target".into();
    req.preset.encoder = "cpu".into();
    req.preset.target_mb = Some(0.08);
    for codec in ["h264", "hevc", "av1"] {
        req.preset.codec = codec.into();
        let out = dir.path().join(format!("{codec}.mp4"));
        let phases = RefCell::new(Vec::new());
        render(&encoders, &req, &out, &stop, |p| {
            phases.borrow_mut().push(p.phase)
        })?;
        let mut phases = phases.into_inner();
        phases.dedup();
        assert_eq!(phases, ["analysis", "secondPass", "publishing"]);
        assert!(out.metadata()?.len() > 0);
    }
    assert_eq!(pixels(&input, "null")?, original);
    let cancelled = dir.path().join("cancelled.mp4");
    req.preset.codec = "h264".into();
    let err = render(&encoders, &req, &cancelled, &stop, |p| {
        if p.phase == "secondPass" {
            stop.store(true, Ordering::Relaxed);
        }
    })
    .unwrap_err();
    assert!(err.to_string().contains("cancelada"));
    assert!(!cancelled.exists());
    assert_eq!(fs::read_dir(dir.path())?.count(), 7);
    Ok(())
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe"]
fn intact_video_packets_are_preserved_when_audio_is_muted() -> Result<()> {
    let ffmpeg = Path::new("bin/ffmpeg.exe");
    let dir = tempfile::tempdir()?;
    let media = dir.path().join("source.mp4");
    let output = dir.path().join("out.mp4");
    let status = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x180:d=1:r=30",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
        ])
        .arg(&media)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    let asset = &mut req.project.assets[0];
    asset.path = media.to_string_lossy().into_owned();
    asset.codec = "h264".into();
    asset.width = 320;
    asset.height = 180;
    asset.fps = 30.;
    asset.duration = 1.;
    req.project.clips[0].duration = 1.;
    render(
        &Encoders::new(ffmpeg),
        &req,
        &output,
        &AtomicBool::new(false),
        |_| {},
    )?;
    assert_eq!(video_digest(&media)?, video_digest(&output)?);
    Ok(())
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe and bin/ffprobe.exe"]
fn multisegment_mp4_keeps_exact_frames_and_one_stereo_mix() -> Result<()> {
    let ffmpeg = Path::new("bin/ffmpeg.exe");
    let dir = tempfile::tempdir()?;
    let media = dir.path().join("prueba á.mp4");
    let output = dir.path().join("out.mp4");
    let status = Command::new(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=320x180:d=2:r=30",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=2",
            "-c:v",
            "libx264",
            "-c:a",
            "aac",
        ])
        .arg(&media)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    req.preset.codec = "h264".into();
    req.preset.encoder = "cpu".into();
    let p = &mut req.project;
    let asset = &mut p.assets[0];
    asset.width = 320;
    asset.height = 180;
    asset.path = media.to_string_lossy().into_owned();
    asset.fps = 30.;
    let mut audio = p.tracks[0].clone();
    audio.id = "a".into();
    audio.kind = "audio".into();
    p.tracks.push(audio);
    let mut clip = p.clips.pop().unwrap();
    clip.duration = 0.2;
    for i in 0..10 {
        clip.start = i as f64 * 0.2;
        for track in ["v", "a"] {
            clip.id = format!("{track}{i}");
            clip.track = track.into();
            p.clips.push(clip.clone());
        }
    }
    render(
        &Encoders::new(ffmpeg),
        &req,
        &output,
        &AtomicBool::new(false),
        |_| {},
    )?;
    let probe = Command::new("bin/ffprobe.exe")
        .args(["-v", "error", "-show_streams", "-of", "json"])
        .arg(output)
        .output()?;
    let result: serde_json::Value = serde_json::from_slice(&probe.stdout)?;
    let streams = result["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 2);
    assert_eq!(streams[0]["nb_frames"], "60");
    assert_eq!(streams[1]["codec_name"], "aac");
    assert_eq!(streams[1]["channels"], 2);
    assert_eq!(streams[1]["sample_rate"], "48000");
    Ok(())
}
