use super::{EXIT, READY};
use anyhow::{anyhow, Context, Result};
use std::{ffi::c_void, path::Path, sync::mpsc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{s, w, Interface, HRESULT, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::{
            LibraryLoader::{
                GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            },
            WinRT::EventRegistrationToken,
        },
        UI::WindowsAndMessaging::{PostMessageW, SetWindowTextW},
    },
};

// Resolve the SDK loader only from our bin directory. Missing runtimes can
// still launch in Edge without requiring a global install or editing PATH.
type CreateEnvironment =
    unsafe extern "system" fn(PCWSTR, PCWSTR, *mut c_void, *mut c_void) -> HRESULT;
fn environment(profile: &Path, loader: &Path) -> Result<ICoreWebView2Environment> {
    let create: CreateEnvironment = unsafe {
        let library = LoadLibraryExW(
            &HSTRING::from(loader.as_os_str()),
            None,
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )?;
        std::mem::transmute(
            GetProcAddress(library, s!("CreateCoreWebView2EnvironmentWithOptions"))
                .context("Falta el cargador de WebView2")?,
        )
    };
    let profile = HSTRING::from(profile.as_os_str());
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            let options: ICoreWebView2EnvironmentOptions =
                CoreWebView2EnvironmentOptions::default().into();
            options.SetAdditionalBrowserArguments(w!(
                "--disk-cache-size=67108864 --media-cache-size=33554432"
            ))?;
            create(
                PCWSTR::null(),
                PCWSTR(profile.as_ptr()),
                options.as_raw(),
                handler.as_raw(),
            )
            .ok()?;
            Ok(())
        }),
        Box::new(move |result, env| {
            result?;
            let _ = tx.send(env);
            Ok(())
        }),
    )
    .map_err(|e| anyhow!("{e}"))?;
    rx.recv()?.context("No se pudo iniciar WebView2")
}

pub(super) fn create(
    hwnd: HWND,
    url: &str,
    profile: &Path,
    loader: &Path,
) -> Result<ICoreWebView2Controller> {
    let env = environment(profile, loader)?;
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            env.CreateCoreWebView2Controller(hwnd, &handler)?;
            Ok(())
        }),
        Box::new(move |result, view| {
            result?;
            let _ = tx.send(view);
            Ok(())
        }),
    )
    .map_err(|e| anyhow!("{e}"))?;
    let view = rx.recv()?.context("No se pudo crear el editor")?;
    unsafe {
        let web = view.CoreWebView2()?;
        let settings = web.Settings()?;
        settings.SetAreDevToolsEnabled(cfg!(debug_assertions))?;
        settings.SetIsStatusBarEnabled(false)?;
        settings
            .cast::<ICoreWebView2Settings3>()?
            .SetAreBrowserAcceleratorKeysEnabled(false)?;
        view.cast::<ICoreWebView2Controller4>()?
            .SetAllowExternalDrop(false)?;
        bind(&web, hwnd, url)?;
        web.Navigate(&HSTRING::from(url))?;
    }
    Ok(view)
}

fn bind(web: &ICoreWebView2, hwnd: HWND, url: &str) -> Result<()> {
    let allowed = url.to_owned();
    let source = url.to_owned();
    let mut token = EventRegistrationToken::default();
    unsafe {
        web.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    if take_pwstr(uri) != allowed {
                        args.SetCancel(true)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |web, _| {
                if let Some(web) = web {
                    let mut title = PWSTR::null();
                    web.DocumentTitle(&mut title)?;
                    SetWindowTextW(hwnd, &HSTRING::from(take_pwstr(title)))?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        web.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    args.Source(&mut uri)?;
                    if take_pwstr(uri) != source {
                        return Ok(());
                    }
                    let mut message = PWSTR::null();
                    args.TryGetWebMessageAsString(&mut message)?;
                    match take_pwstr(message).as_str() {
                        "ready" => READY.set(true),
                        "exit" => PostMessageW(hwnd, EXIT, WPARAM(0), LPARAM(0))?,
                        _ => {}
                    }
                }
                Ok(())
            })),
            &mut token,
        )?;
    }
    Ok(())
}
