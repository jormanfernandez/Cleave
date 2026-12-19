#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod clipboard;
#[cfg(windows)]
mod dialogs;
mod ingest;
mod locale;
mod media;
mod model;
mod render;
mod storage;
mod studio;
#[cfg(windows)]
mod taskbar;
#[cfg(windows)]
mod window;
mod worker;

use anyhow::{anyhow, ensure, Context, Result};
use std::{
    env,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};
use studio::Studio;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

fn header(k: &str, v: &str) -> Header {
    Header::from_bytes(k, v).unwrap()
}
fn field<'a>(req: &'a Request, key: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(key))
        .map(|h| h.value.as_str())
}
fn bytes(status: u16, mime: &str, data: Vec<u8>) -> Response<Box<dyn Read + Send>> {
    Response::from_data(data).with_status_code(status)
        .with_header(header("Content-Type",mime))
        .with_header(header("Content-Security-Policy","default-src 'self'; script-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; object-src 'none'; base-uri 'none'"))
        .with_header(header("X-Content-Type-Options","nosniff"))
        .with_header(header("Referrer-Policy","no-referrer"))
        .with_header(header("Cache-Control","no-store")).boxed()
}
type Reply = Response<Box<dyn Read + Send>>;
fn stream(req: &Request, path: &Path) -> Result<Reply> {
    let mut file = File::open(path).context("No se pudo abrir el original")?;
    let len = file.metadata()?.len();
    let range = field(req, "Range");
    let Some((start, end)) = media::byte_range(range, len) else {
        return Ok(Response::empty(416)
            .with_header(header("Content-Range", &format!("bytes */{len}")))
            .boxed());
    };
    let count = end - start + 1;
    file.seek(SeekFrom::Start(start))?;
    let mut headers = vec![
        header("Content-Type", media::mime(path)),
        header("Accept-Ranges", "bytes"),
        header(
            "Cache-Control",
            if media::mime(path).starts_with("image/") {
                "private, max-age=600"
            } else {
                "no-store"
            },
        ),
        header("X-Content-Type-Options", "nosniff"),
        header("Cross-Origin-Resource-Policy", "same-origin"),
    ];
    let code = if range.is_some() {
        headers.push(header(
            "Content-Range",
            &format!("bytes {start}-{end}/{len}"),
        ));
        206
    } else {
        200
    };
    Ok(Response::new(
        StatusCode(code),
        headers,
        file.take(count),
        Some(count as usize),
        None,
    )
    .boxed())
}
fn upload(req: &mut Request, studio: &Studio) -> Result<Reply> {
    ensure!(
        field(req, "Content-Type") == Some("application/octet-stream"),
        "Formato inválido"
    );
    let name = field(req, "X-Cleave-Name")
        .context("Falta el nombre")?
        .to_owned();
    let len = req.body_length().context("Falta el tamaño")?;
    let asset = studio.upload(&name, len, req.as_reader())?;
    Ok(bytes(200, "application/json", serde_json::to_vec(&asset)?))
}
fn route(req: &mut Request, path: &str, studio: &Arc<Studio>) -> Result<Reply> {
    if req.method() == &Method::Post {
        let op = path.strip_prefix("api/").context("Operación inválida")?;
        if op == "upload" {
            return upload(req, studio);
        }
        ensure!(
            field(req, "Content-Type") == Some("application/json"),
            "Formato inválido"
        );
        let limit = if op == "export" {
            64 * 1024 * 1024
        } else {
            16 * 1024 * 1024
        };
        ensure!(
            req.body_length().is_some_and(|n| n <= limit),
            "Solicitud demasiado grande"
        );
        let mut body = Vec::new();
        req.as_reader().take(limit as u64).read_to_end(&mut body)?;
        let val = studio.api(op, &body)?;
        return Ok(bytes(200, "application/json", serde_json::to_vec(&val)?));
    }
    ensure!(
        matches!(req.method(), Method::Get | Method::Head),
        "Método inválido"
    );
    let (mime, data): (&str, &[u8]) = match path {
        "" => {
            let page = include_str!("../web/index.html");
            let lang = studio.language().pick("es-VE", "en-US");
            return Ok(bytes(
                200,
                "text/html; charset=utf-8",
                page.replacen("es-VE", lang, 1).into_bytes(),
            ));
        }
        "app.js" => ("application/javascript", include_bytes!("../dist/app.js")),
        "style.css" => ("text/css", include_bytes!("../web/style.css")),
        "cleave.ico" => ("image/x-icon", include_bytes!("../web/cleave.ico")),
        "tracks.css" => ("text/css", include_bytes!("../web/tracks.css")),
        "quick.css" => ("text/css", include_bytes!("../web/quick.css")),
        "handles.css" => ("text/css", include_bytes!("../web/handles.css")),
        _ => {
            let (kind, id) = path.split_once('/').context("Recurso inválido")?;
            let a = studio.asset(id)?;
            let file = studio.cache.get(&studio.bin, &a, kind)?;
            return stream(req, &file);
        }
    };
    Ok(bytes(200, mime, data.to_vec()))
}
struct Permit(Arc<AtomicUsize>);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}
fn serve(
    server: Server,
    studio: Arc<Studio>,
    prefix: String,
    host: String,
    native: Option<thread::JoinHandle<()>>,
) -> Result<()> {
    let active = Arc::new(AtomicUsize::new(0));
    let mut last = Instant::now();
    let origin = format!("http://{host}");
    thread::scope(|scope| -> Result<()> {
        loop {
            if native.as_ref().is_some_and(|window| window.is_finished()) && !studio.busy() {
                break;
            }
            let Some(req) = server.recv_timeout(Duration::from_millis(500))? else {
                if native.is_none() && last.elapsed() > Duration::from_secs(110) && !studio.busy() {
                    break;
                }
                continue;
            };
            let Some(route) = req
                .url()
                .strip_prefix(&prefix)
                .filter(|_| field(&req, "Host") == Some(host.as_str()))
                .filter(|_| field(&req, "Origin").is_none_or(|s| s == origin))
            else {
                let _ = req.respond(Response::empty(404));
                continue;
            };
            last = Instant::now();
            let control = matches!(
                route,
                "api/job" | "api/ping" | "api/cancel" | "api/save" | "api/activate"
            );
            if active.load(Ordering::Acquire) >= if control { 24 } else { 16 } {
                let _ = req.respond(bytes(
                    503,
                    "application/json",
                    serde_json::json!({"error":studio.language().message("Cleave ocupado. Reintenta en un momento.")}).to_string().into_bytes(),
                ));
                continue;
            }
            active.fetch_add(1, Ordering::Relaxed);
            let permit = Permit(active.clone());
            let path = route.to_string();
            let studio = studio.clone();
            scope.spawn(move || {
                let _permit = permit;
                let mut req = req;
                let reply = route_request(&mut req, &path, &studio);
                let _ = req.respond(reply);
            });
        }
        worker::stop();
        Ok(())
    })
}
fn route_request(req: &mut Request, path: &str, studio: &Arc<Studio>) -> Reply {
    route(req, path, studio).unwrap_or_else(|e| {
        let data = serde_json::json!({"error":studio.language().error(&e)});
        bytes(400, "application/json", data.to_string().into_bytes())
    })
}

fn launch(url: &str, home: &Path) -> Result<()> {
    let edge = ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"]
        .iter()
        .filter_map(env::var_os)
        .map(|s| PathBuf::from(s).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|p| p.is_file())
        .context("Cleave necesita Microsoft Edge para la ventana de edición.")?;
    let _window = std::process::Command::new(edge)
        .arg(format!("--app={url}"))
        .arg(format!(
            "--user-data-dir={}",
            home.join("Ventana").display()
        ))
        .args([
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-mode",
            "--disable-sync",
            "--disk-cache-size=67108864",
            "--media-cache-size=33554432",
            "--window-size=1500,940",
        ])
        .spawn()?;
    #[cfg(windows)]
    taskbar::attach(_window.id(), url);
    Ok(())
}
fn home() -> Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = env::var_os("CLEAVE_TEST_HOME") {
        return Ok(dir.into());
    }
    Ok(PathBuf::from(env::var_os("LOCALAPPDATA").context("Falta LOCALAPPDATA")?).join("Cleave"))
}

fn studio() -> Result<(Arc<Studio>, PathBuf)> {
    let dir = env::current_exe()?.parent().unwrap().to_path_buf();
    let bin = [
        dir.join("bin"),
        #[cfg(debug_assertions)]
        dir.join("../../bin"),
    ]
    .into_iter()
    .find(|d| d.join("ffmpeg.exe").is_file() && d.join("ffprobe.exe").is_file())
    .context("Faltan bin/ffmpeg.exe y bin/ffprobe.exe")?;
    let home = home()?;
    fs::create_dir_all(&home)?;
    storage::panic_hook(home.clone());
    Ok((Arc::new(Studio::new(bin, home.join("Proyectos"))?), home))
}

fn run() -> Result<()> {
    let (studio, home) = studio()?;
    let server = Server::http("127.0.0.1:0").map_err(|e| anyhow!(e))?;
    let host = server.server_addr().to_string();
    let prefix = format!("/{}/", uuid::Uuid::new_v4().simple());
    let url = format!("http://{host}{prefix}");
    let server_only = env::args().any(|a| a == "--server");
    #[cfg(windows)]
    let native = if server_only {
        None
    } else {
        window::launch(&url, &home, &studio.bin, studio.drops.clone())
    };
    #[cfg(not(windows))]
    let native = None;
    if server_only {
        println!("{url}")
    } else if native.is_none() {
        launch(&url, &home)?
    }
    serve(server, studio, prefix, host, native)
}
fn main() {
    if env::args_os().skip(1).any(|arg| arg == "--agent") {
        if let Err(e) = studio::agent::run(env::args_os().skip(1)) {
            eprintln!("{}", serde_json::json!({"error":format!("{e:#}")}));
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run() {
        eprintln!("{e:#}");
        #[cfg(windows)]
        rfd::MessageDialog::new()
            .set_title("Cleave")
            .set_description(
                home()
                    .map(|dir| locale::Language::load(&dir))
                    .unwrap_or_else(|_| locale::Language::initial())
                    .error(&e),
            )
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
