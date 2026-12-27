//! macOS keeps a single wallpaper. It deliberately has no power provider.
//! Cocoa supplies pointer coordinates in points and validates the window under
//! the pointer. The Rust controller owns click recognition and saved settings.
use anyhow::{bail, ensure, Context, Result};
use minazuki::{
    catalog::{byte_range, local_url, mime, safe, Paper, Review, Store},
    model::Options,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::HashSet,
    ffi::{c_char, CStr, CString},
    fs,
    path::{Path, PathBuf},
};

#[derive(Default)]
struct Click(Option<(f64, f64, f64)>);

impl Click {
    fn event(&mut self, phase: &str, x: f64, y: f64, t: f64, desktop: bool) -> bool {
        let last = self.0.take();
        if !desktop {
            return false;
        }
        if phase == "down" {
            self.0 = Some((x, y, t));
        } else if let Some((px, py, start)) = last {
            if !(0.0..=0.65).contains(&(t - start)) || (px - x).hypot(py - y) > 5.0 {
                return false;
            }
            if phase == "drag" {
                self.0 = last
            }
            return phase == "up";
        }
        false
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Preferences {
    active: String,
    papers: Vec<Paper>,
    sliders: std::collections::BTreeMap<String, i32>,
    neutral: bool,
    red: bool,
    clicks: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            active: String::new(),
            papers: Vec::new(),
            sliders: Options::default().sliders,
            neutral: true,
            red: false,
            clicks: true,
        }
    }
}
fn on_mac(p: &mut Paper) {
    p.url = p.url.replacen("https://", "minazuki://", 1);
    // Never enable the Windows playback bridge on a Mac.
    p.cosmo = false;
    p.music = false;
    p.online_lyrics = false;
}
struct Controller {
    prefs: Preferences,
    store: Store,
    path: PathBuf,
    web: PathBuf,
    paused: bool,
    gesture: Click,
}
impl Controller {
    fn open(root: &Path, web: PathBuf) -> Result<Self> {
        let store = Store::new(root.join("Wallpapers"))?;
        let path = root.join("settings.json");
        let mut prefs = Preferences::default();
        if path.exists() {
            ensure!(
                fs::metadata(&path)?.len() < 4 * 1024 * 1024,
                "Settings are too large"
            );
            prefs = serde_json::from_slice(&fs::read(&path)?)?;
            let mut normalized = Options::default();
            for (key, n) in prefs.sliders {
                normalized.slider(&key, n);
            }
            prefs.sliders = normalized.sliders;
            let mut seen = HashSet::new();
            prefs.papers.retain_mut(|p| {
                if !p.normalize() || !seen.insert(p.id.clone()) || seen.len() > 500 {
                    return false;
                }
                store.register(p);
                on_mac(p);
                true
            });
            if !prefs.papers.iter().any(|p| {
                p.id == prefs.active && !p.locked && store.resolve(&p.id, &p.entry).is_some()
            }) {
                prefs.active.clear();
            }
        }
        Ok(Self {
            prefs,
            store,
            path,
            web,
            paused: false,
            gesture: Click::default(),
        })
    }
    fn status(&self) -> Value {
        let active = self.prefs.papers.iter().find(|p| p.id == self.prefs.active);
        json!({"type":"status","prefs":self.prefs,"paused":self.paused,
             "liveControls":active.map(|p|&p.controls)})
    }
    fn save(&self) -> Result<()> {
        let tmp = self.path.with_extension("json.tmp");
        let bytes = serde_json::to_vec(&self.prefs)?;
        ensure!(bytes.len() < 4 * 1024 * 1024, "Settings are too large");
        fs::write(&tmp, bytes)?;
        fs::rename(tmp, &self.path)?;
        Ok(())
    }
    fn resource(&self, url: &str, range: &str) -> Result<Value> {
        let uri = url.strip_prefix("minazuki://").context("Invalid scheme")?;
        let (file, kind, imported) = if let Some(name) = uri.strip_prefix("app/") {
            let name = name.split(['?', '#']).next().unwrap_or("");
            ensure!(
                safe(name) && matches!(name.split('/').next(), Some("macos" | "wallpaper" | "ui")),
                "Invalid asset"
            );
            (
                self.web.join(name),
                mime(name).context("Unknown resource")?,
                false,
            )
        } else {
            let local = format!("https://{uri}");
            let (id, name) = local_url(&local).context("Invalid wallpaper resource")?;
            ensure!(
                self.prefs.papers.iter().any(|p| p.id == id && !p.locked),
                "Unregistered wallpaper"
            );
            let file = self.store.resolve(id, &name).context("Missing resource")?;
            (file, mime(&name).context("Unknown resource")?, true)
        };
        let meta = fs::metadata(&file)?;
        ensure!(meta.is_file(), "Unavailable resource");
        let length = meta.len();
        let Some((start, end)) = byte_range(range, length) else {
            return Ok(json!({"status":416,"length":length}));
        };
        Ok(
            json!({"status":if range.is_empty(){200}else{206},"path":file,"mime":kind,
                 "imported":imported,"start":start,"end":end,"length":length}),
        )
    }
    fn command(&mut self, msg: &Value) -> Result<Value> {
        let op = msg["op"].as_str().unwrap_or("");
        let s = |k: &str| msg[k].as_str().unwrap_or("");
        if op == "resource" {
            return self.resource(s("url"), s("range"));
        }
        if op == "status" {
            return Ok(self.status());
        }
        if op == "pause" {
            self.paused = !self.paused;
            self.gesture = Click::default();
            return Ok(self.status());
        }
        if op == "pointer" {
            let eligible = msg["eligible"] == true
                && self.prefs.clicks
                && !self.paused
                && self.prefs.active.is_empty();
            let number = |k: &str| msg[k].as_f64().unwrap_or(f64::NAN);
            if !self.gesture.event(
                s("phase"),
                number("x"),
                number("y"),
                number("time"),
                eligible,
            ) {
                return Ok(Value::Null);
            }
        } else {
            self.gesture = Click::default()
        }
        let previous = self.prefs.clone();
        let p = &mut self.prefs;
        let id = s("id");
        let key = s("key");
        match op {
            "pointer" | "switch" => {
                ensure!(
                    p.active.is_empty() && !self.paused,
                    "Apply Minazuki and resume it first."
                );
                p.red = !p.red;
            }
            "toggle" => {
                let flag = msg["value"].as_bool().context("Expected a switch value")?;
                match key {
                    "clicks" => p.clicks = flag,
                    "neutral" => p.neutral = flag,
                    _ => bail!("Unknown setting"),
                }
            }
            "slider" => {
                let n = msg["value"]
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .context("Invalid number")?;
                let mut art = Options::default();
                ensure!(art.slider(key, n), "Unknown slider");
                p.sliders.insert(key.into(), art.sliders[key]);
            }
            "reset" => {
                p.sliders = Options::default().sliders;
                p.neutral = true
            }
            "add" => {
                ensure!(p.papers.len() < 500, "The wallpaper library is full.");
                let mut paper: Paper = serde_json::from_value(msg["paper"].clone())?;
                ensure!(
                    paper.normalize() && !p.papers.iter().any(|v| v.id == paper.id),
                    "Invalid import"
                );
                self.store.register(&mut paper);
                ensure!(
                    !paper.locked && self.store.resolve(&paper.id, &paper.entry).is_some(),
                    "Wallpaper verification failed"
                );
                on_mac(&mut paper);
                p.active = paper.id.clone();
                p.papers.push(paper)
            }
            "apply" => {
                ensure!(
                    id.is_empty()
                        || p.papers.iter().any(|v| v.id == id
                            && !v.locked
                            && self.store.resolve(id, &v.entry).is_some()),
                    "Wallpaper is missing. Import it again."
                );
                p.active = id.into()
            }
            "paper" => {
                let paper = p
                    .papers
                    .iter_mut()
                    .find(|x| x.id == id)
                    .context("Unknown wallpaper")?;
                ensure!(
                    !matches!(key, "colors" | "music" | "onlineLyrics"),
                    "Unknown setting"
                );
                let value = msg["value"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| msg["value"].to_string());
                ensure!(paper.set(key, &value), "Invalid setting");
                on_mac(paper);
            }
            "remove" => {
                ensure!(p.papers.iter().any(|v| v.id == id), "Unknown wallpaper");
                if p.active == id {
                    p.active.clear()
                }
                p.papers.retain(|v| v.id != id);
            }
            _ => bail!("Unknown action"),
        }
        if let Err(e) = self.save() {
            self.prefs = previous;
            return Err(e);
        }
        if op == "remove" {
            if let Err(e) = self.store.remove(id) {
                self.prefs = previous;
                self.save()?;
                return Err(e);
            }
        }
        Ok(self.status())
    }
}

// Only the AppKit main thread calls the controller. Archive extraction runs
// separately using its own store handle and returns a validated paper.
thread_local! { static APP: RefCell<Option<Controller>> = const { RefCell::new(None) }; }

fn execute(input: &str) -> Result<Value> {
    let msg: Value = serde_json::from_str(input)?;
    if msg["op"] == "importFile" {
        let root = Path::new(msg["root"].as_str().context("Missing root")?);
        let store = Store::new(root.join("Wallpapers"))?;
        let source = Path::new(msg["source"].as_str().context("Missing file")?);
        let approval = msg["approval"].as_str().unwrap_or_default();
        return match store.import_approved(source, approval) {
            Ok(paper) => Ok(json!({"paper":paper})),
            Err(err) => match err.downcast::<Review>() {
                Ok(review) => Ok(json!({"review":review.0})),
                Err(err) => Err(err),
            },
        };
    }
    APP.with(|cell| {
        let mut current = cell.borrow_mut();
        if msg["op"] == "init" {
            let root = Path::new(msg["root"].as_str().context("Missing root")?);
            let web = PathBuf::from(msg["web"].as_str().context("Missing bundle")?);
            *current = Some(Controller::open(root, web)?);
            return Ok(current.as_ref().unwrap().status());
        }
        current.as_mut().context("App is starting")?.command(&msg)
    })
}

// The Cocoa shim always passes a live, NUL-terminated UTF-8 JSON string,
// then releases the result exactly once with mz_free.
#[no_mangle]
unsafe extern "C" fn mz_execute(input: *const c_char) -> *mut c_char {
    let response = std::panic::catch_unwind(|| {
        let req = unsafe { CStr::from_ptr(input) }.to_str()?;
        execute(req)
    })
    .unwrap_or_else(|_| Err(anyhow::anyhow!("Unexpected app error")))
    .unwrap_or_else(|e| json!({"error":e.to_string()}));
    if response.is_null() {
        return std::ptr::null_mut();
    }
    CString::new(response.to_string()).unwrap().into_raw()
}
#[no_mangle]
unsafe extern "C" fn mz_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(unsafe { CString::from_raw(ptr) })
    }
}
#[cfg(target_os = "macos")]
pub fn run() {
    unsafe extern "C" {
        fn mz_run() -> i32;
    }
    std::process::exit(unsafe { mz_run() });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_completed_desktop_clicks_switch() {
        let mut c = Click::default();
        assert!(!c.event("up", 0., 0., 0., true));
        assert!(!c.event("down", 0., 0., 0., true));
        assert!(c.event("up", 2., 1., 0.15, true));
        for (phase, x, t, allowed) in [
            ("drag", 10., 0.1, true),
            ("up", 0., 1., true),
            ("up", 0., 0.1, false),
        ] {
            assert!(!c.event("down", 0., 0., 0., true));
            assert!(!c.event(phase, x, 0., t, allowed));
            assert!(!c.event("up", 0., 0., 0.2, true));
        }
    }
    #[test]
    fn mac_state_and_imports_are_isolated() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let mut app = Controller::open(&root, root.join("web")).unwrap();
        let pointer = |phase: &str| json!({"op":"pointer","phase":phase,"x":14,"y":23,"time":1.2,"eligible":true});
        let click = |app: &mut Controller| {
            app.command(&pointer("down")).unwrap();
            app.command(&pointer("up")).unwrap();
        };
        click(&mut app);
        assert!(app.prefs.red);
        for op in [
            json!({"op":"pause"}),
            json!({"op":"pause"}),
            json!({"op":"toggle","key":"clicks","value":false}),
        ] {
            app.command(&op).unwrap();
            if app.paused || !app.prefs.clicks {
                click(&mut app);
                assert!(app.prefs.red)
            }
        }
        app.command(&json!({"op":"toggle","key":"clicks","value":true}))
            .unwrap();
        let file = root.join("Example.web");
        fs::write(&file, "<!doctype html><p>Test</p>").unwrap();
        let request = json!({"op":"importFile","root":root,"source":file});
        let review = execute(&request.to_string()).unwrap();
        assert!(review["review"].is_string() && review["paper"].is_null());
        let paper = app
            .store
            .import_approved(&file, review["review"].as_str().unwrap())
            .unwrap();
        let id = paper.id.clone();
        app.command(&json!({"op":"add","paper":paper})).unwrap();
        click(&mut app);
        assert!(app.prefs.red);
        let url = &app.prefs.papers[0].url;
        assert!(url.starts_with("minazuki://"));
        assert_eq!(app.resource(url, "bytes=0-4").unwrap()["end"], 5);
        assert!(app
            .resource(
                &format!("minazuki://{id}.paper.example/%2e%2e/other.html"),
                ""
            )
            .is_err());
        assert!(app.resource("minazuki://app/../settings.json", "").is_err());
        app.command(&json!({"op":"paper","id":id,"key":"mouseInteraction","value":false}))
            .unwrap();
        app.command(&json!({"op":"paper","id":id,"key":"contrast","value":146}))
            .unwrap();
        app.command(&json!({"op":"paper","id":id,"key":"brightness","value":84}))
            .unwrap();
        app.command(&json!({"op":"apply","id":""})).unwrap();
        app.command(&json!({"op":"slider","key":"speed","value":138}))
            .unwrap();
        app.command(&json!({"op":"apply","id":id})).unwrap();
        let mut loaded = Controller::open(&root, root.join("web")).unwrap();
        assert_eq!(loaded.prefs.papers[0].contrast, 146);
        assert_eq!(loaded.prefs.papers[0].brightness, 84);
        loaded
            .command(&json!({"op":"paper","id":id,"key":"resetAppearance","value":""}))
            .unwrap();
        assert_eq!(loaded.prefs.papers[0].contrast, 100);
        assert_eq!(loaded.prefs.papers[0].brightness, 100);
        assert_eq!(loaded.prefs.sliders["speed"], 138);
        assert!(!loaded.prefs.papers[0].mouse_interaction);
        assert_eq!(loaded.prefs.active, id);
        assert!(loaded.prefs.red);
        loaded.command(&json!({"op":"remove","id":id})).unwrap();
        assert!(loaded.prefs.active.is_empty());
        click(&mut loaded);
        assert!(!loaded.prefs.red);
        assert!(loaded
            .command(&json!({"op":"select","key":"brand"}))
            .is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
