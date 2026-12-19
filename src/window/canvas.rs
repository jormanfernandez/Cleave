//! A private, never-shown WebView2 surface shares the editor's Canvas and timeline.
use super::browser;
use anyhow::{anyhow, ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use std::{path::Path, sync::mpsc, thread, time::Duration};
use webview2_com::{take_pwstr, wait_with_pump, WebMessageReceivedEventHandler};
use windows::{
    core::{w, HSTRING, PWSTR},
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
            WinRT::EventRegistrationToken,
        },
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP},
    },
};

#[derive(Deserialize)]
#[serde(untagged)]
enum Response<T> {
    Success { result: T },
    Failure { error: String },
}

pub fn request<T: DeserializeOwned>(home: &Path, bin: &Path, input: Value) -> Result<T> {
    let profile = home.join("Ventana/Agente");
    let loader = bin.join("WebView2Loader.dll");
    let data = serde_json::to_string(&input)?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(render(&profile, &loader, data));
    });
    let result = rx
        .recv_timeout(Duration::from_secs(60))
        .context("El lienzo de Cleave no respondió")??;
    match serde_json::from_str(&result)? {
        Response::Success { result } => Ok(result),
        Response::Failure { error } => Err(anyhow!(error)),
    }
}

fn render(profile: &Path, loader: &Path, data: String) -> Result<String> {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let result = hidden_window(|hwnd| {
        let controller = browser::controller(hwnd, profile, loader)?;
        let result = send(&controller, data);
        unsafe { controller.Close()? };
        result
    });
    unsafe { CoUninitialize() };
    result
}

fn hidden_window(task: impl FnOnce(HWND) -> Result<String>) -> Result<String> {
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!(""),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            None,
            None,
        )?
    };
    let result = task(hwnd);
    unsafe { DestroyWindow(hwnd)? };
    result
}

fn send(
    controller: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    data: String,
) -> Result<String> {
    let (tx, rx) = mpsc::channel();
    let mut token = EventRegistrationToken::default();
    let html = concat!(
        r#"<meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'"><script>"#,
        include_str!("../../dist/agent.js"),
        "</script>"
    );
    // Project text stays data, even when it contains HTML or script delimiters.
    unsafe {
        controller.SetIsVisible(false)?;
        let web = controller.CoreWebView2()?;
        web.Settings()?.SetAreDefaultScriptDialogsEnabled(false)?;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |sender, args| {
                if let (Some(sender), Some(args)) = (sender, args) {
                    let mut msg = PWSTR::null();
                    args.TryGetWebMessageAsString(&mut msg)?;
                    let msg = take_pwstr(msg);
                    if msg == "ready" {
                        sender.PostWebMessageAsJson(&HSTRING::from(&data))?;
                    } else {
                        let _ = tx.send(msg);
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.NavigateToString(&HSTRING::from(html))?;
    }
    let response = wait_with_pump(rx).map_err(|e| anyhow!("{e}"))?;
    ensure!(
        response.len() <= 64 * 1024 * 1024,
        "Respuesta demasiado grande"
    );
    Ok(response)
}
