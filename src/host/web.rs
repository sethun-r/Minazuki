//! One WebView2 controller per surface, owned exclusively by the STA thread.
use super::{lyrics::Gate, platform::wide, stream};
use anyhow::{Context, Result};
use minazuki::{
    audio::Track,
    catalog::{byte_range, local_url, mime, Store},
    mouse::Route,
};
use serde::Deserialize;
use std::{
    cell::{Cell, RefCell},
    fs::File,
    path::Path,
    rc::Rc,
    sync::mpsc::{self, Receiver},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, BOOL, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HWND, RECT},
        System::Com::IStream,
        UI::WindowsAndMessaging::GetClientRect,
    },
};
use windows_sys::Win32::Foundation::HWND as RawWindow;
pub type Environment = ICoreWebView2Environment;
type Args = ICoreWebView2WebResourceRequestedEventArgs;
type WinResult<T> = windows::core::Result<T>;
const PANEL: &str = "https://minazuki.example/ui/index.html";
const WALL: &str = "https://minazuki.example/wallpaper/index.html";
const CSP:&str="Content-Security-Policy: default-src 'self' data: blob:; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self' blob: data:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'; frame-ancestors https://minazuki.example\r\n";

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Command {
    #[serde(rename = "type")]
    pub kind: String,
    pub key: String,
    pub value: String,
    pub message: String,
}
impl Command {
    fn failure(message: &str) -> Self {
        Self {
            kind: "hostError".into(),
            message: message.into(),
            ..Self::default()
        }
    }
}

pub fn environment(profile: &Path) -> Result<Environment> {
    let options: ICoreWebView2EnvironmentOptions = CoreWebView2EnvironmentOptions::default().into();
    unsafe {
        options
            .SetAdditionalBrowserArguments(w!("--disable-features=CalculateNativeWinOcclusion"))?
    }
    let folder = wide(&profile.to_string_lossy());
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(folder.as_ptr()),
                &options,
                &handler,
            )
            .map_err(Into::into)
        }),
        Box::new(move |hr, env| {
            hr?;
            let _ = tx.send(env);
            Ok(())
        }),
    )?;
    rx.recv()?.context("No WebView2 environment")
}
fn controller(env: &Environment, hwnd: RawWindow) -> Result<ICoreWebView2Controller> {
    let (tx, rx) = mpsc::channel();
    let env = env.clone();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            env.CreateCoreWebView2Controller(HWND(hwnd), &handler)
                .map_err(Into::into)
        }),
        Box::new(move |hr, value| {
            hr?;
            let _ = tx.send(value);
            Ok(())
        }),
    )?;
    rx.recv()?.context("No WebView2 controller")
}
fn string(get: impl FnOnce(*mut PWSTR) -> WinResult<()>) -> WinResult<String> {
    let mut s = PWSTR::null();
    get(&mut s)?;
    Ok(take_pwstr(s))
}
unsafe fn reply(
    env: &Environment,
    args: &Args,
    status: i32,
    reason: &str,
    headers: &str,
    stream: Option<&IStream>,
) -> WinResult<()> {
    let response = env.CreateWebResourceResponse(
        stream,
        status,
        PCWSTR(wide(reason).as_ptr()),
        PCWSTR(wide(headers).as_ptr()),
    )?;
    args.SetResponse(&response)
}
unsafe fn serve(
    env: &Environment,
    args: &Args,
    store: &Store,
    gate: &RefCell<Gate>,
) -> WinResult<()> {
    let req = args.Request()?;
    let uri = string(|p| req.Uri(p))?;
    if ["https://minazuki.example/", "about:", "blob:", "data:"]
        .iter()
        .any(|s| uri.starts_with(s))
    {
        return Ok(());
    }
    let method = string(|p| req.Method(p))?;
    let deny = || reply(env, args, 403, "Forbidden", "Content-Length: 0\r\n", None);
    let Some((id, path)) = local_url(&uri) else {
        return deny();
    };
    if !matches!(method.as_str(), "GET" | "HEAD") {
        return deny();
    }
    if path == "__minazuki/lyrics" && method == "GET" {
        return gate
            .borrow_mut()
            .request(env, args, id, uri.ends_with("?simple"));
    }
    let Some(file) = store.resolve(id, &path).and_then(|f| File::open(f).ok()) else {
        return reply(env, args, 404, "Not Found", "Content-Length: 0\r\n", None);
    };
    let length = file.metadata()?.len();
    let headers = req.Headers()?;
    let range = string(|value| headers.GetHeader(w!("Range"), value)).unwrap_or_default();
    let Some((start, end)) = byte_range(&range, length) else {
        return reply(
            env,
            args,
            416,
            "Range Not Satisfiable",
            &format!("Content-Range: bytes */{length}\r\nContent-Length: 0\r\n"),
            None,
        );
    };
    let Some(mime) = mime(&path) else {
        return deny();
    };
    let mut out=format!("Content-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nAccept-Ranges: bytes\r\nX-Content-Type-Options: nosniff\r\n",end-start);
    if matches!(mime, "text/html" | "image/svg+xml") {
        out.push_str(CSP)
    }
    let (code, reason) = if range.is_empty() {
        (200, "OK")
    } else {
        out.push_str(&format!(
            "Content-Range: bytes {start}-{}/{length}\r\n",
            end - 1
        ));
        (206, "Partial Content")
    };
    let body = (method == "GET").then(|| stream::range(file, start, end));
    reply(env, args, code, reason, &out, body.as_ref())
}

pub struct Page {
    hwnd: HWND,
    controller: ICoreWebView2Controller,
    core: ICoreWebView2,
    env: Environment,
    gate: Rc<RefCell<Gate>>,
    busy: Rc<Cell<bool>>,
    pub rx: Receiver<Command>,
    pub ready: bool,
    last: String,
}
impl Page {
    pub fn open(env: &Environment, hwnd: RawWindow, panel: bool, store: &Store) -> Result<Self> {
        unsafe {
            let url = if panel { PANEL } else { WALL };
            let ctrl = controller(env, hwnd)?;
            let core = ctrl.CoreWebView2()?;
            let (tx, rx) = mpsc::channel();
            let page = Self {
                hwnd: HWND(hwnd),
                controller: ctrl,
                core,
                env: env.clone(),
                gate: Default::default(),
                busy: Default::default(),
                rx,
                ready: false,
                last: String::new(),
            };
            let core = &page.core;
            #[cfg(test)]
            let web = Path::new(env!("CARGO_MANIFEST_DIR"));
            #[cfg(not(test))]
            let web = std::env::current_exe()?
                .parent()
                .context("Missing program directory")?
                .join("web");
            anyhow::ensure!(
                web.join(if panel {
                    "ui/index.html"
                } else {
                    "wallpaper/index.html"
                })
                .is_file(),
                "Reinstall Minazuki to restore the web files."
            );
            core.cast::<ICoreWebView2_3>()?
                .SetVirtualHostNameToFolderMapping(
                    w!("minazuki.example"),
                    PCWSTR(wide(&web.to_string_lossy()).as_ptr()),
                    COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
                )?;
            page.controller
                .cast::<ICoreWebView2Controller4>()?
                .SetAllowExternalDrop(false)?;
            core.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
            let settings = core.Settings()?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetAreDefaultContextMenusEnabled(false)?;
            settings.SetAreDefaultScriptDialogsEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            settings.SetIsStatusBarEnabled(false)?;
            settings.SetIsZoomControlEnabled(false)?;
            settings
                .cast::<ICoreWebView2Settings3>()?
                .SetAreBrowserAcceleratorKeysEnabled(false)?;
            settings.SetIsWebMessageEnabled(true)?;
            let mut token = 0;
            core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, a| {
                    if let Some(a) = a {
                        a.SetHandled(true)?
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(|_, a| {
                    if let Some(a) = a {
                        a.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)?
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            // Do not hand off a wallpaper link to a registered external app.
            core.cast::<ICoreWebView2_18>()?
                .add_LaunchingExternalUriScheme(
                    &LaunchingExternalUriSchemeEventHandler::create(Box::new(|_, a| {
                        if let Some(a) = a {
                            a.SetCancel(true)?
                        }
                        Ok(())
                    })),
                    &mut token,
                )?;
            core.cast::<ICoreWebView2_4>()?.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(|_, a| {
                    if let Some(a) = a {
                        a.SetCancel(true)?
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        if string(|p| a.Uri(p)).as_deref() != Ok(url) {
                            a.SetCancel(true)?
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_FrameNavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let uri = string(|p| a.Uri(p)).unwrap_or_default();
                        if uri != "about:blank" && local_url(&uri).is_none() {
                            a.SetCancel(true)?
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let failed = tx.clone();
            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let mut ok = BOOL(0);
                        a.IsSuccess(&mut ok)?;
                        if !ok.as_bool() {
                            let _ = failed.send(Command::failure(
                                "Could not load the local page. Try reinstalling Minazuki.",
                            ));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let failed = tx.clone();
            core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED;
                        a.ProcessFailedKind(&mut kind)?;
                        if matches!(
                            kind,
                            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                                | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                        ) {
                            let _ = failed.send(Command::failure(
                                "WebView2 stopped. Reopen settings or restart the wallpaper.",
                            ));
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        if string(|p| a.Source(p))? != url {
                            return Ok(());
                        }
                        let data = string(|p| a.WebMessageAsJson(p))?;
                        if data.len() <= 4096 {
                            if let Ok(cmd) = serde_json::from_str(&data) {
                                let _ = tx.send(cmd);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            core.cast::<ICoreWebView2_22>()?
                .AddWebResourceRequestedFilterWithRequestSourceKinds(
                    w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )?;
            let (env, store, gate) = (env.clone(), store.clone(), page.gate.clone());
            core.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
                    if let Some(a) = a {
                        if serve(&env, &a, &store, &gate).is_err() {
                            reply(&env, &a, 403, "Forbidden", "Content-Length: 0\r\n", None)?
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let script = wide(include_str!("../../wallpaper/js/web-pause.js"));
            let target = core.clone();
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
                Box::new(move |h| {
                    target
                        .AddScriptToExecuteOnDocumentCreated(PCWSTR(script.as_ptr()), &h)
                        .map_err(Into::into)
                }),
                Box::new(|hr, _| hr),
            )?;
            page.resize(true);
            core.Navigate(PCWSTR(wide(url).as_ptr()))?;
            Ok(page)
        }
    }
    pub fn resize(&self, visible: bool) {
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(self.hwnd, &mut r);
            if visible {
                let _ = self.controller.SetBounds(r);
                let _ = self.controller.NotifyParentWindowPositionChanged();
            }
            let _ = self.controller.SetIsVisible(visible);
            if let Ok(control) = self.core.cast::<ICoreWebView2_19>() {
                let _ = control.SetMemoryUsageTargetLevel(if visible {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                });
            }
        }
    }
    pub fn lyrics(&self, id: &str, track: Option<&Track>) {
        self.gate.borrow_mut().sync(&self.env, id, track)
    }
    pub fn send(&self, msg: &str) -> bool {
        self.ready
            && unsafe {
                self.core
                    .PostWebMessageAsJson(PCWSTR(wide(msg).as_ptr()))
                    .is_ok()
            }
    }
    pub fn update(&mut self, msg: String) {
        if self.last != msg && self.send(&msg) {
            self.last = msg
        }
    }
    pub fn loaded(&mut self) {
        self.ready = true;
        self.last.clear()
    }
    pub fn dispatch(&self, route: &mut Route) {
        if self.busy.get() || !self.ready {
            return;
        }
        let Some(event) = route.take() else { return };
        let busy = self.busy.clone();
        busy.set(true);
        #[cfg(test)]
        println!(
            "WEBVIEW dispatch {} at {}, {}",
            event.kind, event.x, event.y
        );
        let done =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, _response| {
                busy.set(false);
                #[cfg(test)]
                println!("WEBVIEW dispatch result {hr:?} {_response}");
                hr
            }));
        if let Ok(json) = serde_json::to_string(&event) {
            unsafe {
                if self
                    .core
                    .CallDevToolsProtocolMethod(
                        w!("Input.dispatchMouseEvent"),
                        PCWSTR(wide(&json).as_ptr()),
                        &done,
                    )
                    .is_err()
                {
                    self.busy.set(false)
                }
            }
        }
    }
}
impl Drop for Page {
    fn drop(&mut self) {
        self.lyrics("", None);
        unsafe {
            let _ = self.controller.Close();
        }
    }
}

#[cfg(test)]
mod tests;
