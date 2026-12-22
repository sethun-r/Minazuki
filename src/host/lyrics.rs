//! Opt-in LRCLIB access. A frame can ask for the current track or the
//! simplified title. Neither the URL nor the search terms come from the frame.
use super::platform::wide;
use minazuki::{audio::Track, catalog::encode};
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Instant,
};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use windows_sys::{core::w, Win32::Networking::WinHttp::*};
type Args = ICoreWebView2WebResourceRequestedEventArgs;
type Waiter = (Args, ICoreWebView2Deferral);
struct Query {
    requests: Vec<Waiter>,
    rx: Receiver<Vec<u8>>,
    result: Option<Vec<u8>>,
    started: Instant,
}
impl Query {
    fn complete(&mut self, env: &ICoreWebView2Environment, cancel: bool) {
        if self.result.is_none() {
            match self.rx.try_recv() {
                Err(TryRecvError::Empty) if !cancel && self.started.elapsed().as_secs() < 8 => {
                    return
                }
                Ok(bytes) => self.result = Some(bytes),
                _ => self.result = Some(b"[]".to_vec()),
            }
        }
        let data = if cancel {
            b"[]".as_slice()
        } else {
            self.result.as_deref().unwrap_or(b"[]")
        };
        for (args, deferral) in self.requests.drain(..) {
            unsafe {
                let _ = respond(env, &args, data);
                let _ = deferral.Complete();
            }
        }
    }
}
#[derive(Default)]
pub struct Gate {
    id: String,
    song: (String, String, String),
    queries: [Option<Query>; 2],
}
impl Gate {
    pub fn sync(&mut self, env: &ICoreWebView2Environment, id: &str, track: Option<&Track>) {
        let song = track
            .map(|t| (t.title.clone(), t.artist.clone(), t.album_title.clone()))
            .unwrap_or_default();
        let cancel = id != self.id || song != self.song;
        for query in self.queries.iter_mut().flatten() {
            query.complete(env, cancel)
        }
        if cancel {
            self.queries = [None, None];
            self.song = song;
            self.id = id.into()
        }
    }
    pub unsafe fn request(
        &mut self,
        env: &ICoreWebView2Environment,
        args: &Args,
        id: &str,
        simple: bool,
    ) -> windows::core::Result<()> {
        if self.id != id || self.song.0.is_empty() {
            return respond(env, args, b"[]");
        }
        let q = self.queries[simple as usize].get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let song = self.song.clone();
            std::thread::spawn(move || {
                let _ = tx.send(lookup(song, simple).unwrap_or_else(|| b"[]".to_vec()));
            });
            Query {
                requests: vec![],
                rx,
                result: None,
                started: Instant::now(),
            }
        });
        if let Some(bytes) = q.result.as_ref() {
            return respond(env, args, bytes);
        }
        if q.requests.len() >= 4 {
            return respond(env, args, b"[]");
        }
        q.requests.push((args.clone(), args.GetDeferral()?));
        Ok(())
    }
}
unsafe fn respond(
    env: &ICoreWebView2Environment,
    args: &Args,
    data: &[u8],
) -> windows::core::Result<()> {
    let body = windows::Win32::UI::Shell::SHCreateMemStream(Some(data));
    let response = env.CreateWebResourceResponse(
        body.as_ref(),
        200,
        windows::core::w!("OK"),
        windows::core::w!("Content-Type: application/json\r\nCache-Control: no-store\r\n"),
    )?;
    args.SetResponse(&response)
}
struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Option<Self> {
        (!p.is_null()).then(|| Self(p))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn lookup(
    (mut title, mut artist, album): (String, String, String),
    simple: bool,
) -> Option<Vec<u8>> {
    if title.is_empty() || title.len() > 512 || artist.len() > 512 {
        return None;
    }
    if album.is_empty() {
        if let Some((name, _)) = artist.split_once(" — ") {
            artist = name.trim().into()
        }
    } else if artist.len() > album.len() && artist.ends_with(&album) {
        artist = artist[..artist.len() - album.len()]
            .trim_end_matches([' ', '-', '—'])
            .into()
    }
    if simple {
        let pattern=regex::Regex::new(r"(?i)\s*[\(\[][^\)\]]*(feat|ft\.|with |remaster|version|edit|live|bonus|deluxe|mix|from )[^\)\]]*[\)\]]|\s+-\s+[^-]*(remaster|version|edit|single|live|mix)[^-]*$").ok()?;
        let short = pattern.replace_all(&title, "").trim().to_owned();
        if title == short || short.is_empty() {
            return None;
        }
        title = short;
    }
    let path = wide(&format!(
        "/api/search?track_name={}&artist_name={}",
        encode(&title),
        encode(&artist)
    ));
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("Minazuki/2.0 (+https://github.com/sethun-r/Minazuki)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 3000, 4000, 4000, 7000) == 0 {
            return None;
        }
        let conn = Handle::new(WinHttpConnect(session.0, w!("lrclib.net"), 443, 0))?;
        let req = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let flags = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        if WinHttpSetOption(
            req.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&flags as *const u32).cast(),
            4,
        ) == 0
            || WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut code = 0u32;
        let mut len = 4;
        if WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut code as *mut u32).cast(),
            &mut len,
            null_mut(),
        ) == 0
            || code != 200
        {
            return None;
        }
        let mut bytes = vec![];
        let mut buf = [0u8; 8192];
        let start = Instant::now();
        loop {
            let mut n = 0;
            if start.elapsed().as_secs() > 7
                || WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0
            {
                return None;
            }
            if n == 0 {
                break;
            }
            if bytes.len() + n as usize > 1024 * 1024 {
                return None;
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
        serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()?
            .is_array()
            .then_some(bytes)
    }
}
