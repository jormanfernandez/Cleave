use super::*;
use crate::render::{estimate, graph::VideoPath, retry, tests::sample};
use std::sync::atomic::{AtomicBool, Ordering};
use Driver::*;

#[test]
#[ignore = "Runs a short hardware export for every detected GPU encoder"]
fn smoke_detected_encoders() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let bin = Path::new("bin");
    let ffmpeg = bin.join("ffmpeg.exe");
    let input = dir.path().join("input.mp4");
    let status = Command::new(&ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=1920x1080:d=1:r=30,setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
        ])
        .arg(&input)
        .status()?;
    assert!(status.success());
    let mut req = sample();
    let asset = crate::media::probe(bin, &input)?;
    assert!(asset.direct_compatible);
    req.project.clips[0].asset = asset.id.clone();
    req.project.clips[0].duration = 1.;
    req.project.assets[0] = asset;
    req.preset.resolution = 720;
    let encoders = Encoders::new(&ffmpeg);
    let expected = std::env::var("CLEAVE_TEST_GPU").ok();
    let mut tested = Vec::new();
    for codec in CODECS {
        req.preset.codec = codec.into();
        if let Some(&driver) = encoders.available(codec, true).first() {
            let mut target = req.clone();
            target.preset.encoder = "auto".into();
            target.preset.mode = "target".into();
            target.preset.target_mb = Some(0.35);
            let estimate = estimate(&encoders, &target.project, &target.preset)?;
            assert_eq!(
                estimate["encoders"]["preferred"],
                serde_json::to_value(driver)?
            );
            let out = dir.path().join(format!("auto-{codec}.mp4"));
            let info =
                crate::render::render(&encoders, &target, &out, &AtomicBool::new(false), |_| {})?;
            assert!(info.contains(driver.label()), "{info}");
        }
        for &driver in encoders.available(codec, false) {
            req.preset.encoder = serde_json::to_value(driver)?.as_str().unwrap().to_owned();
            let out = dir
                .path()
                .join(format!("{}-{codec}.mp4", req.preset.encoder));
            let info =
                crate::render::render(&encoders, &req, &out, &AtomicBool::new(false), |_| {})?;
            println!("{info}");
            assert!(info.contains(driver.label()));
            let result = crate::media::probe(bin, &out)?;
            assert_eq!((result.width, result.height), (1280, 720));
            assert_eq!(result.codec, codec);
            assert!((result.duration - 1.).abs() < 0.04);
            tested.push(req.preset.encoder.clone());
            if encoders.available(codec, true).contains(&driver) {
                for resolution in [0, 720] {
                    let mut target = req.clone();
                    target.preset.mode = "target".into();
                    target.preset.target_mb = Some(0.35);
                    target.preset.resolution = resolution;
                    let out = dir.path().join(format!(
                        "target-{}-{codec}-{resolution}.mp4",
                        req.preset.encoder
                    ));
                    let info = crate::render::render(
                        &encoders,
                        &target,
                        &out,
                        &AtomicBool::new(false),
                        |_| {},
                    )?;
                    assert!(info.contains(driver.label()));
                    let exported = crate::media::probe(bin, &out)?;
                    assert_eq!(exported.codec, codec);
                    assert_eq!(exported.height, if resolution == 0 { 1080 } else { 720 });
                    assert!((exported.duration - 1.).abs() < 0.04);
                }
            } else if expected.as_deref() == Some(req.preset.encoder.as_str()) {
                bail!("El perfil de optimización falló para {driver:?} y {codec}");
            }
        }
    }
    if let Some(expected) = expected {
        ensure!(
            tested.contains(&expected),
            "No se pudo usar el motor solicitado ({expected})"
        );
    } else if tested.is_empty() {
        println!("Sin GPU disponible. No se validó ninguna exportación acelerada.");
    }
    Ok(())
}

fn mock(order: &[Driver]) -> Encoders {
    let catalog = Encoders::new(Path::new("unused"));
    catalog.detected.set(order.to_vec()).unwrap();
    catalog
}

#[test]
fn windows_preference_wins_over_vendor_order_and_duplicates() {
    assert_eq!(
        probe::vendors([0x1414, 0x10de, 0x8086, 0x10de, 0x1002]),
        [Nvidia, Intel, Amd]
    );
    assert!(probe::vendors([0, 0xffff]).is_empty());
}

#[test]
fn capability_is_cached_per_codec_and_never_guessed_from_gpu_name() {
    let catalog = mock(&[Nvidia, Intel]);
    let mut calls = 0;
    assert_eq!(
        catalog.available_with("av1", false, |d| {
            calls += 1;
            d == Intel
        }),
        [Intel]
    );
    assert_eq!(
        catalog.available_with("av1", false, |_| panic!("reprobed")),
        [Intel]
    );
    assert_eq!(calls, 2);
    assert_eq!(
        catalog.available_with("h264", false, |_| true),
        [Nvidia, Intel]
    );
    assert_eq!(
        catalog.candidates("av1", None, false).unwrap(),
        [Intel, Cpu]
    );
    assert!(catalog.candidates("av1", Some(Nvidia), false).is_err());
    assert_eq!(
        catalog.candidates("h264", None, false).unwrap(),
        [Nvidia, Intel, Cpu]
    );
    assert_eq!(
        catalog.candidates("h264", Some(Intel), false).unwrap(),
        [Intel]
    );
    let req = sample();
    let result = estimate(&catalog, &req.project, &req.preset).unwrap();
    assert_eq!(result["encoders"]["preferred"], "intel");
    assert_eq!(result["encoders"]["hardware"][1]["available"], false);
    assert_eq!(result["encoders"]["hardware"][2]["experimental"], true);
}

#[test]
fn cpu_is_always_available_and_needs_no_probe() {
    let encoders = Encoders::new(Path::new("unused"));
    assert_eq!(encoders.candidates("av1", Some(Cpu), false).unwrap(), [Cpu]);
    assert!(encoders.detected.get().is_none());
    let no_gpu = mock(&[]);
    assert_eq!(no_gpu.candidates("hevc", None, false).unwrap(), [Cpu]);
    assert_eq!(no_gpu.options("hevc", false)["preferred"], "cpu");
    assert!(no_gpu.candidates("hevc", Some(Amd), false).is_err());
    assert!(no_gpu.candidates("hevc", Some(Amd), true).is_err());
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe"]
fn optimizer_auto_with_no_gpu_renders_two_pass_cpu_video() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let bin = Path::new("bin");
    let encoders = Encoders::new(&bin.join("ffmpeg.exe"));
    encoders.detected.set(vec![]).unwrap();
    let mut req = sample();
    req.preset.mode = "target".into();
    req.preset.codec = "h264".into();
    req.preset.target_mb = Some(0.12);
    req.project.tracks[0].muted = true;
    req.project.clips[0].duration = 1.;
    req.project.assets[0].width = 320;
    req.project.assets[0].height = 180;
    let phases = std::cell::RefCell::new(Vec::new());
    let out = dir.path().join("cpu.mp4");
    let result = crate::render::render(&encoders, &req, &out, &AtomicBool::new(false), |p| {
        phases.borrow_mut().push(p.phase);
    })?;
    let mut phases = phases.into_inner();
    phases.dedup();
    assert_eq!(phases, ["analysis", "secondPass", "publishing"]);
    assert!(result.contains("CPU"));
    assert_eq!(crate::media::probe(bin, &out)?.codec, "h264");
    Ok(())
}

#[test]
fn optimizer_requires_its_own_probe_and_labels_experimental_devices() {
    let catalog = mock(&[Amd, Nvidia, Intel]);
    assert_eq!(catalog.available_with("av1", false, |_| true), HARDWARE);
    assert_eq!(
        catalog.available_with("av1", true, |d| d != Intel),
        [Amd, Nvidia]
    );
    assert!(catalog.candidates("av1", Some(Intel), true).is_err());
    assert_eq!(catalog.candidates("av1", Some(Amd), true).unwrap(), [Amd]);
    let mut req = sample();
    req.preset.mode = "target".into();
    req.preset.target_mb = Some(12.);
    let result = estimate(&catalog, &req.project, &req.preset).unwrap();
    let options = &result["encoders"];
    assert_eq!(options["preferred"], "amd");
    assert_eq!(options["hardware"][0]["experimental"], false);
    assert_eq!(options["hardware"][1]["experimental"], true);
    assert_eq!(options["hardware"][2]["available"], false);
}

#[test]
fn optimizer_auto_follows_windows_order_per_codec_with_cpu_last() {
    let catalog = mock(&[Intel, Nvidia, Amd]);
    for (codec, usable, preferred, candidates) in [
        (
            "h264",
            vec![Intel, Nvidia, Amd],
            "intel",
            vec![Intel, Nvidia, Amd, Cpu],
        ),
        ("hevc", vec![Nvidia, Amd], "nvidia", vec![Nvidia, Amd, Cpu]),
        ("av1", vec![], "cpu", vec![Cpu]),
    ] {
        catalog.available_with(codec, true, |d| usable.contains(&d));
        let mut req = sample();
        req.preset.mode = "target".into();
        req.preset.target_mb = Some(4.);
        req.preset.codec = codec.into();
        let est = estimate(&catalog, &req.project, &req.preset).unwrap();
        assert_eq!(est["encoders"]["preferred"], preferred);
        let plan = crate::render::Plan::new(&req.project, &req.preset).unwrap();
        assert_eq!(
            catalog.candidates(codec, plan.driver, true).unwrap(),
            candidates
        );
    }
    assert_eq!(catalog.candidates("h264", Some(Cpu), true).unwrap(), [Cpu]);
}

#[test]
fn amf_preencode_is_limited_to_full_hd_in_both_orientations() {
    for (size, expected) in [
        ((1280, 720), "true"),
        ((1080, 1920), "true"),
        ((3840, 2160), "false"),
        ((2160, 3840), "false"),
    ] {
        let mut cmd = Command::new("ffmpeg");
        Amd.optimize(&mut cmd, "hevc", size);
        assert!(cmd.get_args().eq(["-preencode", expected]));
    }
}

#[test]
fn profiles_use_separate_apis_and_accepted_pixel_formats() {
    for codec in CODECS {
        for (driver, suffix, pix, profile) in [
            (Amd, "amf", "yuv420p", "vbr_peak"),
            (Nvidia, "nvenc", "yuv420p", "p6"),
            (Intel, "qsv", "nv12", "slow"),
        ] {
            let mut cmd = Command::new("ffmpeg");
            driver.encode(&mut cmd, codec, true, false);
            let args: Vec<_> = cmd.get_args().map(|s| s.to_str().unwrap()).collect();
            assert!(args
                .windows(2)
                .any(|a| a == ["-c:v", &format!("{codec}_{suffix}")]));
            assert!(args.windows(2).any(|a| a == ["-pix_fmt", pix]));
            assert!(args.contains(&profile));
            assert_eq!(args.contains(&"-quality"), driver == Amd);
            let mut gpu = Command::new("ffmpeg");
            driver.encode(&mut gpu, codec, false, true);
            assert!(!gpu.get_args().any(|s| s == "-pix_fmt"));
        }
    }
}

#[test]
fn automatic_switches_only_for_driver_failures_and_preserves_cancellation() {
    let stop = AtomicBool::new(false);
    let mut tried = Vec::new();
    let candidates = [Nvidia, Intel, Cpu];
    let result = retry::drivers(&candidates, &stop, |d| {
        tried.push(d);
        match d {
            Nvidia => bail!("FFmpeg (1) [av1_nvenc @ ...] No capable devices found"),
            Intel => bail!("FFmpeg (1) [av1_qsv @ ...] unsupported"),
            Amd => panic!("AMD is not in this simulated machine"),
            Cpu => Ok(d.label()),
        }
    });
    assert_eq!(result.unwrap(), "CPU");
    assert_eq!(tried, candidates);
    for error in [
        "Falta archivo cuda.mp4",
        "FFmpeg (1) No space left on device [av1_nvenc @ ...]",
        "FFmpeg (1) Invalid data found when processing input",
    ] {
        tried.clear();
        assert!(retry::drivers(&candidates, &stop, |d| {
            tried.push(d);
            bail!("{error}")
        })
        .is_err());
        assert_eq!(tried, [Nvidia]);
    }
    tried.clear();
    assert!(retry::drivers(&candidates, &stop, |d| {
        tried.push(d);
        stop.store(true, Ordering::Relaxed);
        bail!("FFmpeg (1) [av1_nvenc @ ...]")
    })
    .is_err());
    assert_eq!(tried, [Nvidia]);
}

#[cfg(windows)]
#[test]
fn failed_direct_and_decode_keep_the_selected_encoder() {
    let mut count = 0;
    let result = retry::paths(Nvidia, Some("setsar=1"), &AtomicBool::new(false), |path| {
        count += 1;
        match path {
            VideoPath::Direct(Nvidia, _) => bail!("FFmpeg (1) scale_cuda failed"),
            VideoPath::Compose(Some(Nvidia)) => bail!("FFmpeg (1) CUDA device setup failed"),
            VideoPath::Compose(None) => Ok(()),
            _ => panic!("wrong path"),
        }
    });
    assert!(!result.unwrap());
    assert_eq!(count, 3);
}

#[test]
#[ignore = "Requires bin/ffmpeg.exe"]
fn installed_ffmpeg_recognizes_all_encoder_and_scaler_names() {
    let bin = Path::new("bin/ffmpeg.exe");
    for driver in HARDWARE {
        for codec in CODECS {
            let mut cmd = Command::new(bin);
            driver.encode(&mut cmd, codec, false, false);
            let name = cmd.get_args().nth(1).unwrap().to_str().unwrap();
            let help = Command::new(bin)
                .args(["-hide_banner", "-h", &format!("encoder={name}")])
                .output()
                .unwrap();
            assert!(String::from_utf8_lossy(&help.stdout).contains(&format!("Encoder {name} ")));
            let mut optimized = Command::new(bin);
            driver.optimize(&mut optimized, codec, (1280, 720));
            for option in optimized.get_args().step_by(2) {
                assert!(String::from_utf8_lossy(&help.stdout).contains(option.to_str().unwrap()));
            }
        }
        let filter = driver.scale(1280, 720).unwrap();
        let name = filter.split_once('=').unwrap().0;
        let help = Command::new(bin)
            .args(["-hide_banner", "-h", &format!("filter={name}")])
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&help.stdout).contains(&format!("Filter {name}")));
    }
}
