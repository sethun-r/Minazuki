//! Hosted Windows integration check. Exercise a real WebView2 with isolated
//! data and a normal window in place of Explorer, without changing the desktop.
use super::*;
use crate::host::platform::{Tray, Window};
use std::{
    fs,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, TranslateMessage, MSG,
};

#[test]
#[ignore = "Requires an interactive Windows runner and the WebView2 Runtime"]
fn webview_import_and_input() -> Result<()> {
    let root = std::env::temp_dir().join(format!("minazuki-web-{}", uuid::Uuid::new_v4()));
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let result = exercise(&root);
    unsafe { CoUninitialize() };
    let _ = fs::remove_dir_all(&root);
    result
}
fn exercise(root: &Path) -> Result<()> {
    let store = Store::new(root.join("papers"))?;
    use std::io::Write;
    let file = root.join("Check.web");
    let mut zip = zip::ZipWriter::new(fs::File::create(&file)?);
    zip.start_file("index.html", zip::write::SimpleFileOptions::default())?;
    zip.write_all(
        r#"<!doctype html><html><body style="margin:0">
 <main style="position:fixed;inset:0;user-select:none;background:#235">Drag and click</main>
 <script>
 const send = value => parent.postMessage(value, 'https://minazuki.example');
 window.wallpaperPropertyListener={applyUserProperties:p=>send(p.stars?.value===8?'stars':'bad setting')};
 const target=document.querySelector('main');
 target.onpointerdown=e=>{target.setPointerCapture(e.pointerId);send('down')};
 target.onpointermove=e=>{if(e.isTrusted&&e.buttons===1)send('drag')};
 target.onpointerup=()=>send('up');
 target.onclick=e=>send(e.isTrusted ? (e.clientX===90?'click':'drag-end') : 'synthetic');
 fetch(location.href,{headers:{Range:'bytes=2-8'}}).then(async response=>{
   send(response.status===206 && (await response.text())==='doctype' ? 'range' : 'bad range');
 }).catch(()=>send('fetch failed'));
 </script></body></html>"#.as_bytes())?;
    zip.start_file("project.json", zip::write::SimpleFileOptions::default())?;
    zip.write_all(
        br#"{"general":{"properties":{"stars":{"type":"slider","value":2,"min":0,"max":10}}}}"#,
    )?;
    zip.finish()?;
    let review = store
        .import(&file)
        .unwrap_err()
        .downcast::<minazuki::catalog::Review>()?;
    assert_eq!(store.0.read_dir()?.count(), 0);
    let mut paper = store.import_approved(&file, &review.0)?;
    assert!(paper.set("property:stars", "8"));
    let mut styled = false;
    let _tray = Tray::new()?;
    let window = Window::settings()?;
    let env = environment(&root.join("profile"))?;
    let mut page = Page::open(&env, window.0, false, &store)?;
    let mut input = Route::default();
    let mut clicked = false;
    let mut dragged = false;
    let mut ranged = false;
    let mut sent = false;
    let started = Instant::now();
    let mut msg = MSG::default();
    while started.elapsed() < Duration::from_secs(30) {
        // The hidden tray window posts a regular timer even when the page is idle.
        unsafe {
            if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        while let Ok(c) = page.rx.try_recv() {
            println!("WEBVIEW {} {} {}", c.kind, c.key, c.message);
            match c.kind.as_str() {
                "ready" => {
                    page.loaded();
                    // Only this test page relays a fixture result to the native test.
                    let listen = wide(&format!(
                        r#"addEventListener('message',e=>{{
       if(e.origin==='https://{}.paper.example') chrome.webview.postMessage({{type:'check',key:e.data}});
     }});
     document.addEventListener('pointerdown',e=>chrome.webview.postMessage({{type:'outside',key:e.target.tagName}}));
     "#,
                        paper.id
                    ));
                    let core = page.core.clone();
                    ExecuteScriptCompletedHandler::wait_for_async_operation(
                        Box::new(move |h| unsafe {
                            core.ExecuteScript(PCWSTR(listen.as_ptr()), &h)
                                .map_err(Into::into)
                        }),
                        Box::new(|hr, _| hr),
                    )?;
                    page.update(serde_json::json!({"type":"scene","paper":paper,"settings":{},"neutral":true,"red":false,"paused":false}).to_string());
                }
                "mediaReady" if c.key == paper.id && !sent => {
                    input.sample(true, false, 90, 90, 1., 0);
                    input.sample(true, true, 90, 90, 1., 0);
                    input.sample(true, true, 110, 120, 1., 0);
                    input.sample(true, false, 110, 120, 1., 0);
                    // A drag and a separate stationary click must both land in the import.
                    input.sample(true, true, 90, 90, 1., 0);
                    input.sample(true, false, 90, 90, 1., 0);
                    sent = true;
                }
                "check" if matches!(c.key.as_str(), "down" | "up" | "drag-end") => (),
                "check" if c.key == "stars" => styled = true,
                "check" if c.key == "drag" => dragged = true,
                "check" if c.key == "range" => ranged = true,
                "check" if c.key == "click" => clicked = true,
                "check" | "mediaError" | "hostError" => {
                    anyhow::bail!("WebView2 fixture failed. {} {}", c.key, c.message)
                }
                _ => (),
            }
        }
        if clicked && ranged && dragged && styled {
            return Ok(());
        }
        page.dispatch(&mut input);
    }
    anyhow::bail!(
        "Timed out waiting for WebView2. Sent = {sent}, range = {ranged}, click = {clicked}, drag = {dragged}, appearance = {styled}"
    )
}
