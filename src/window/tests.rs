use super::*;
use crate::studio::Studio;
use std::{
    fs,
    time::{Duration, Instant},
};
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, ExecuteScriptCompletedHandler};
use windows::core::HSTRING;

fn script(view: &ICoreWebView2, code: &str) -> Result<String> {
    let view = view.clone();
    let code = HSTRING::from(code);
    let (tx, rx) = mpsc::channel();
    ExecuteScriptCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            view.ExecuteScript(&code, &handler)?;
            Ok(())
        }),
        Box::new(move |ok, result| {
            ok?;
            let _ = tx.send(result);
            Ok(())
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(rx.recv()?)
}

fn wait_for(view: &ICoreWebView2, condition: &str) -> Result<()> {
    let start = Instant::now();
    while script(view, condition)? != "true" {
        ensure!(start.elapsed().as_secs() < 10, "No se cumplió {condition}");
        thread::sleep(Duration::from_millis(25));
    }
    Ok(())
}

// Send input only to the disposable WebView2 instance under test.
fn input(view: &ICoreWebView2, method: &'static str, params: serde_json::Value) -> Result<()> {
    let web = view.clone();
    CallDevToolsProtocolMethodCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            web.CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params.to_string()),
                &handler,
            )?;
            Ok(())
        }),
        Box::new(|ok, _| ok),
    )
    .map_err(|err| anyhow::anyhow!("{err}"))
}

fn dispatch_drop(view: &ICoreWebView2, files: &[&Path]) -> Result<()> {
    for kind in ["dragEnter", "dragOver", "drop"] {
        input(
            view,
            "Input.dispatchDragEvent",
            serde_json::json!({
                "type":kind, "x":80, "y":125,
                "data":{"items":[], "files":files, "dragOperationsMask":1}
            }),
        )?;
    }
    Ok(())
}

fn drag_to_track(web: &ICoreWebView2) -> Result<()> {
    let positions = script(web, "['.asset .thumb','.tr-video .tr-lane'].map(selector=>{const r=document.querySelector(selector).getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})")?;
    let [start, end]: [[f64; 2]; 2] = serde_json::from_str(&positions)?;
    for (kind, point, buttons) in [
        ("mouseMoved", start, 0),
        ("mousePressed", start, 1),
        ("mouseMoved", end, 1),
        ("mouseReleased", end, 0),
    ] {
        input(
            web,
            "Input.dispatchMouseEvent",
            serde_json::json!({
                "type":kind, "x":point[0], "y":point[1],
                "button":"left", "buttons":buttons, "clickCount":1
            }),
        )?;
    }
    wait_for(web, "!!document.querySelector('.tr-video .tr-clip')")?;
    let at = script(web, "document.querySelector('#at').value")?;
    ensure!(
        at.contains("00:00:15."),
        "Tiempo de inserción inesperado: {at}"
    );
    Ok(())
}

fn test_explorer_drop(web: &ICoreWebView2, dir: &Path, bin: &Path) -> Result<()> {
    let image = dir.join("Luz de día.PNG");
    let invalid = dir.join("texto.txt");
    fs::write(&invalid, b"not media")?;
    let status = crate::media::command(&bin.join("ffmpeg.exe"))
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=s=80x60",
            "-frames:v",
            "1",
        ])
        .arg(&image)
        .status()?;
    assert!(status.success());
    dispatch_drop(web, &[&image, &invalid])?;
    wait_for(web, "document.querySelectorAll('.asset').length === 1 && !document.querySelector('#import').disabled")?;
    assert_eq!(
        script(web, "document.querySelectorAll('.tr-clip').length")?,
        "0"
    );
    assert_eq!(
        script(
            web,
            "document.querySelector('.asset').title.split('\\n')[0]"
        )?,
        serde_json::to_string(&image)?
    );
    assert!(script(web, "document.querySelector('#toast').textContent")?.contains("texto.txt"));
    assert!(!dir.join("Medios").exists());
    assert!(image.is_file());
    drag_to_track(web)?;
    script(web, "document.querySelector('#closeProject').click()")?;
    wait_for(
        web,
        "!!document.querySelector('dialog[open] #confirmAction')",
    )?;
    script(web, "document.querySelector('#confirmAction').click()")?;
    wait_for(
        web,
        "!document.querySelector('dialog[open]') && !document.querySelector('.asset')",
    )?;
    assert!(image.is_file());
    Ok(())
}

fn close_test(url: &str, dir: &Path, bin: &Path, drops: DropInbox) -> Result<()> {
    let hwnd = frame()?;
    let controller = browser::create(
        hwnd,
        url,
        &dir.join("Ventana"),
        &bin.join("WebView2Loader.dll"),
        drops,
    )?;
    let web = unsafe { controller.CoreWebView2()? };
    unsafe { controller.SetIsVisible(true)? };
    resize(hwnd, &controller)?;
    VIEW.with(|slot| slot.replace(Some(controller)));
    wait_for(
        &web,
        "document.querySelector('#saved')?.textContent === 'Edición rápida'",
    )?;
    assert!(READY.get());
    test_explorer_drop(&web, dir, bin)?;
    if cfg!(debug_assertions) && std::env::var_os("CLEAVE_FIXTURES").is_some() {
        let sample = std::env::split_paths(&std::env::var_os("CLEAVE_FIXTURES").unwrap())
            .next()
            .unwrap();
        dispatch_drop(&web, &[&sample, &sample])?;
        wait_for(&web, "document.querySelectorAll('.asset').length === 1 && !document.querySelector('#import').disabled")?;
        assert_eq!(
            script(&web, "document.querySelectorAll('.tr-clip').length")?,
            "0"
        );
        assert_eq!(
            script(
                &web,
                "document.querySelector('.asset').title.split('\\n')[0]"
            )?,
            serde_json::to_string(&sample)?
        );
        assert!(!dir.join("Medios").exists());
        script(&web, "document.querySelector('.asset .here').click()")?;
        wait_for(&web, "!!document.querySelector('.tr-video .tr-clip')")?;
        script(&web, "window.testVideo=document.createElement('video');testVideo.muted=true;testVideo.preload='auto'; testVideo.src='media/'+document.querySelector('.asset').dataset.asset; testVideo.currentTime=1; testVideo.play();")?;
        if let Err(e) = wait_for(
            &web,
            "testVideo.videoWidth > 0 && testVideo.readyState >= 2",
        ) {
            eprintln!("{}", script(&web, "[testVideo.readyState,testVideo.error?.message,testVideo.networkState,testVideo.videoWidth,document.visibilityState,testVideo.canPlayType('video/mp4; codecs=av01.0.13M.08')]")?);
            return Err(e);
        }
        println!("WebView2 · {} px", script(&web, "testVideo.videoWidth")?);
        script(&web, "testVideo.removeAttribute('src');testVideo.load();document.querySelector('#closeProject').click()")?;
        wait_for(
            &web,
            "!!document.querySelector('dialog[open] #confirmAction')",
        )?;
        script(&web, "document.querySelector('#confirmAction').click()")?;
        wait_for(
            &web,
            "!document.querySelector('dialog[open]') && !document.querySelector('.asset')",
        )?;
    }
    script(&web, "document.querySelector('[data-tool=text]').click()")?;
    wait_for(
        &web,
        "document.querySelector('#saved').textContent === 'Sin guardar'",
    )?;
    let request = || -> Result<()> {
        unsafe { PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0))? };
        wait_for(&web, "!!document.querySelector('dialog[open] #saveFirst')")
    };
    let switch_language = |code: &str, expected: &str| -> Result<()> {
        script(&web, &format!(
            "(() => {{const el = document.querySelector('#language'); el.value = '{code}'; el.dispatchEvent(new Event('change'))}})()"
        ))?;
        wait_for(&web, &format!("document.title === '{expected} — Cleave'"))
    };
    switch_language("en", "Untitled")?;
    request()?;
    wait_for(
        &web,
        "document.querySelector('#saveFirst').textContent === 'Save and continue'",
    )?;
    script(&web, "document.querySelector('#cancelAction').click()")?;
    switch_language("es", "Sin título")?;
    assert_eq!(
        script(&web, "document.querySelectorAll('.tr-clip').length")?,
        "1"
    );
    let projects = dir.join("Proyectos");
    assert_eq!(fs::read_dir(&projects)?.count(), 0);
    request()?;
    let submit = "document.querySelector('#saveFirst').click();document.querySelector('#saveName').value='Prueba';document.querySelector('#saveAs').requestSubmit()";
    // An unavailable project directory must leave both the window and the draft intact.
    fs::remove_dir(&projects)?;
    script(&web, submit)?;
    wait_for(
        &web,
        "document.querySelector('dialog h2').textContent.includes('No se pudo')",
    )?;
    assert_eq!(
        script(&web, "document.querySelectorAll('.tr-clip').length")?,
        "1"
    );
    fs::create_dir(&projects)?;
    script(&web, "document.querySelector('#close').click()")?;
    request()?;
    script(&web, submit)?;
    let start = Instant::now();
    let mut msg = MSG::default();
    while unsafe { IsWindow(hwnd) }.as_bool() {
        ensure!(start.elapsed().as_secs() < 10, "No se cerró la ventana");
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    VIEW.with(|slot| unsafe { slot.take().unwrap().Close() })?;
    let files = fs::read_dir(projects)?.collect::<std::io::Result<Vec<_>>>()?;
    assert_eq!(files.len(), 1);
    let p: serde_json::Value = serde_json::from_slice(&fs::read(files[0].path())?)?;
    assert_eq!(p["name"], "Prueba");
    assert_eq!(p["clips"].as_array().unwrap().len(), 1);
    Ok(())
}

#[test]
#[ignore = "Requires the WebView2 runtime and the local media tools"]
fn native_close_prompts_before_saving_and_respects_cancellation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let bin = std::env::current_dir()?.join("bin");
    let studio = std::sync::Arc::new(Studio::new(bin.clone(), dir.path().join("Proyectos"))?);
    let drops = studio.drops.clone();
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| anyhow::anyhow!("{e}"))?;
    let prefix = format!("/{}/", uuid::Uuid::new_v4().simple());
    let url = format!("http://{}{prefix}", server.server_addr());
    let (stop, done) = mpsc::channel();
    let handle = thread::spawn(move || -> Result<()> {
        while matches!(done.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            if let Some(mut req) = server.recv_timeout(Duration::from_millis(100))? {
                let Some(path) = req.url().strip_prefix(&prefix).map(str::to_owned) else {
                    let _ = req.respond(tiny_http::Response::empty(404));
                    continue;
                };
                let studio = studio.clone();
                thread::spawn(move || {
                    let reply = crate::route_request(&mut req, &path, &studio);
                    let _ = req.respond(reply);
                });
            }
        }
        Ok(())
    });
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = close_test(&url, dir.path(), &bin, drops);
    VIEW.with(|slot| {
        if let Some(view) = slot.take() {
            let _ = unsafe { view.Close() };
        }
    });
    unsafe { CoUninitialize() };
    stop.send(())?;
    handle.join().unwrap()?;
    result
}
