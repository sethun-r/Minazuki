mod desktop;
mod lyrics;
mod media;
mod native;
mod platform;
mod power;
mod stream;
mod web;
use anyhow::{Context, Result};
use desktop::Desktop;
use minazuki::{
    brand::{Brand, PROFILES},
    catalog::{Paper, Review, Store},
    model::{Mode, Options, Reading},
};
pub use platform::alert;
use platform::{Event, Instance, Tray, Window};
use serde_json::json;
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    ptr::null_mut,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use web::{Command, Environment, Page};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn home() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local app data folder")?)
            .join("Minazuki"),
    )
}
pub fn log(s: &str) {
    let Ok(dir) = home() else { return };
    let path = dir.join("app.log");
    if path.metadata().is_ok_and(|m| m.len() > 100000) {
        let _ = fs::rename(&path, dir.join("app.old.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let _ = writeln!(f, "{now}  {s}");
    }
}
pub fn run(quiet: bool) -> Result<()> {
    let Some(instance) = Instance::claim(quiet)? else {
        return Ok(());
    };
    let root = home()?;
    fs::create_dir_all(&root)?;
    std::panic::set_hook(Box::new(|e| log(&format!("Minazuki stopped. {e}"))));
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let outcome = App::new(root).and_then(|mut app| app.pump(&instance, quiet));
    unsafe { CoUninitialize() }
    outcome
}

enum ImportEvent {
    Review(String, mpsc::SyncSender<bool>),
    Done(Result<Box<Paper>, String>),
}
struct Imports {
    rx: Receiver<ImportEvent>,
    added: usize,
    errors: Vec<String>,
}
enum Surface {
    Native(Box<native::Native>),
    Web(Page),
}
impl Surface {
    fn page(&self) -> Option<&Page> {
        match self {
            Self::Web(p) => Some(p),
            _ => None,
        }
    }
}
struct App {
    // Controllers close before their parent windows and the browser environment.
    ui: Option<(Page, Window)>,
    wall: Option<(Surface, Desktop)>,
    native_failed: bool,
    env: Option<Environment>,
    tray: Tray,
    store: Store,
    path: PathBuf,
    options: Options,
    notice: String,
    save_state: &'static str,
    save_at: Option<Instant>,
    imports: Option<Imports>,
    import_number: usize,
    recent: String,
    power: power::Provider,
    reading: Reading,
    last_mode: Mode,
    red: bool,
    paused: bool,
    full: bool,
    startup: bool,
    poll_at: Instant,
    retry: Instant,
    attached: Instant,
    state: &'static str,
    summary: String,
    active_id: String,
    missing: bool,
    broken: bool,
    ready_id: String,
    preview: String,
    feed: Option<media::Feed>,
    targets: [String; 2],
}
impl App {
    fn new(root: PathBuf) -> Result<Self> {
        let path = root.join("settings.json");
        let store = Store::new(root.join("Wallpapers"))?;
        let mut notice = String::new();
        let maker = power::manufacturer();
        let options = Options::load_for(&path, &store, maker).unwrap_or_else(|e| {
            log(&format!("Could not read settings. {e}"));
            let _ = fs::copy(&path, root.join("settings.unreadable.json"));
            notice = "Could not read your settings. Using defaults.".into();
            Options {
                brand: maker,
                ..Options::default()
            }
        });
        if notice.is_empty() && options.papers.iter().any(|p| p.locked) {
            notice="Web wallpapers from older versions or changed files are blocked. Add a trusted original again to enable it.".into();
        }
        let power = power::Provider::start(options.brand);
        let now = Instant::now();
        Ok(Self {
            ui: None,
            wall: None,
            native_failed: false,
            env: None,
            tray: Tray::new()?,
            store,
            path,
            options,
            notice,
            save_state: "Saved",
            save_at: None,
            imports: None,
            import_number: 0,
            recent: String::new(),
            power,
            reading: Reading {
                firmware: "Checking".into(),
                ..Default::default()
            },
            last_mode: Mode::Silent,
            red: false,
            paused: false,
            full: false,
            startup: platform::startup(),
            poll_at: now,
            retry: now,
            attached: now,
            state: "Connecting",
            summary: "Checking power mode".into(),
            active_id: String::new(),
            missing: false,
            broken: false,
            ready_id: String::new(),
            preview: String::new(),
            feed: None,
            targets: Default::default(),
        })
    }
    fn connect(&mut self) -> Result<()> {
        if self.env.is_none() {
            self.env=Some(web::environment(&home()?.join("WebView2")).context("Minazuki needs the Microsoft Edge WebView2 Evergreen Runtime. Install or repair it and reopen Minazuki.")?);
        }
        Ok(())
    }
    fn open(&mut self) {
        if let Some((_, w)) = &self.ui {
            w.show();
            return;
        }
        let result = (|| -> Result<()> {
            self.connect()?;
            let window = Window::settings()?;
            let page = Page::open(self.env.as_ref().unwrap(), window.0, true, &self.store)?;
            self.ui = Some((page, window));
            self.startup = platform::startup();
            Ok(())
        })();
        if let Err(e) = result {
            log(&format!("Settings error. {e:#}"));
            alert(&format!("Could not open settings.\n\n{e:#}"))
        }
    }
    fn save(&mut self) {
        self.save_at = None;
        match self.options.save(&self.path) {
            Ok(()) => self.save_state = "Saved",
            Err(e) => {
                self.save_state = "Save failed";
                self.notice = format!("Could not save changes. {e}");
                log(&self.notice)
            }
        }
    }
    fn close(&mut self) {
        self.ui = None;
        self.release_browser();
        self.preview.clear();
        if self.save_at.is_some() {
            self.save()
        }
    }
    fn release_browser(&mut self) {
        if self.ui.is_none() && !matches!(self.wall, Some((Surface::Web(_), _))) {
            self.env = None
        }
    }
    fn detach(&mut self) {
        if let Some((_, d)) = &mut self.wall {
            d.target("", &self.tray.window)
        }
        self.wall = None;
        self.ready_id.clear();
        self.broken = false;
        self.retry = Instant::now();
        self.state = "Connecting";
    }
    fn restart(&mut self) {
        self.detach();
        self.native_failed = false;
        self.active_id.clear();
        self.broken = false;
        self.missing = false;
        self.notice.clear();
        self.state = "Connecting";
        self.retry = Instant::now();
        self.poll_at = self.retry;
    }
    fn attach(&mut self, use_native: bool) -> Result<()> {
        self.retry = Instant::now() + Duration::from_secs(4);
        let Some(host) = Desktop::attach(self.options.prefer_worker) else {
            self.state = "Waiting for Explorer";
            return Ok(());
        };
        if use_native {
            match native::Native::new(
                host.window.0,
                &self.options,
                self.red,
                self.paused || self.full,
            ) {
                Ok(scene) => {
                    self.wall = Some((Surface::Native(Box::new(scene)), host));
                    self.state = "Running";
                    self.release_browser();
                    return Ok(());
                }
                Err(err) => {
                    log(&format!("Direct3D unavailable. Using WebView2. {err:#}"));
                    self.native_failed = true
                }
            }
        }
        self.connect()?;
        let page = Page::open(
            self.env.as_ref().unwrap(),
            host.window.0,
            false,
            &self.store,
        )?;
        self.wall = Some((Surface::Web(page), host));
        self.attached = Instant::now();
        self.state = "Connecting";
        Ok(())
    }
    fn fallback(&mut self, e: anyhow::Error) {
        log(&format!(
            "Native display failed. Switching to WebView2. {e:#}"
        ));
        self.native_failed = true;
        self.detach();
    }
    fn sync_desktop(&mut self, imported: bool) {
        let native = !imported && !self.options.web_renderer && !self.native_failed;
        if self
            .wall
            .as_ref()
            .is_some_and(|(surface, _)| native != matches!(surface, Surface::Native(_)))
        {
            self.detach();
        }
        if let Some((Surface::Native(scene), _)) = &mut self.wall {
            if let Err(e) = scene.configure(&self.options, self.red, self.paused || self.full) {
                self.fallback(e)
            }
        }
        if self.wall.is_none() && Instant::now() >= self.retry {
            if let Err(e) = self.attach(native && !self.native_failed) {
                self.fault(format!("Desktop connection failed. {e:#}"));
                self.retry = Instant::now() + Duration::from_secs(15)
            }
        }
        self.release_browser();
    }
    fn fault(&mut self, msg: String) {
        self.state = "Needs attention";
        log(&msg);
        self.notice = msg
    }
    // Don't rebuild the settings JSON and wallpaper catalog on every idle
    // timer message. Changes from controls and window events also refresh.
    fn tick(&mut self, instance: &Instance) -> bool {
        let now = Instant::now();
        let mut changed = self.imports.is_some() || (self.wall.is_none() && now >= self.retry);
        if instance.show() {
            self.open();
            changed = true
        }
        if self.save_at.is_some_and(|time| now >= time) {
            self.save();
            changed = true
        }
        self.import_updates();
        if now >= self.poll_at {
            self.poll_at = now + Duration::from_millis(500);
            let previous = self.reading.clone();
            let full = self.options.pause_full && desktop::fullscreen();
            self.power.read(&mut self.reading);
            changed |= previous != self.reading || full != self.full;
            self.full = full;
            if self.wall.as_mut().is_some_and(|(s, d)| {
                !d.place() || matches!(s,Surface::Native(scene) if scene.resized())
            }) {
                self.restart();
                changed = true
            }
            if self.wall.is_some()
                && self.state == "Connecting"
                && self.attached.elapsed().as_secs() > 25
            {
                self.fault("Wallpaper did not start. Try compatibility mode in Power sync.".into());
                changed = true
            }
        }
        changed
    }
    fn import(&mut self) -> Result<()> {
        let Some((_, w)) = &self.ui else {
            return Ok(());
        };
        if self.imports.is_some() {
            return Ok(());
        }
        let files = platform::choose(w.0)?;
        if files.is_empty() {
            return Ok(());
        }
        let store = self.store.clone();
        let left = 500usize.saturating_sub(self.options.papers.len());
        let (tx, rx) = mpsc::sync_channel(1);
        self.notice = format!("Importing {} file(s)…", files.len());
        self.imports = Some(Imports {
            rx,
            added: 0,
            errors: Vec::new(),
        });
        std::thread::spawn(move || {
            let mut added = 0;
            for file in files {
                if added >= left {
                    let _ = tx.send(ImportEvent::Done(Err(
                        "Remove a wallpaper before adding more than 500.".into(),
                    )));
                    break;
                }
                let result = store
                    .import(&file)
                    .or_else(|err| {
                        let review = err.downcast::<Review>()?;
                        let (reply, answer) = mpsc::sync_channel(1);
                        let name = file
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        if tx.send(ImportEvent::Review(name, reply)).is_err()
                            || !answer.recv().unwrap_or(false)
                        {
                            anyhow::bail!("Web import cancelled.");
                        }
                        store.import_approved(&file, &review.0)
                    })
                    .map_err(|e| {
                        format!(
                            "{} — {e}",
                            file.file_name().unwrap_or_default().to_string_lossy()
                        )
                    });
                if result.is_ok() {
                    added += 1
                }
                if let Err(err) = tx.send(ImportEvent::Done(result.map(Box::new))) {
                    if let ImportEvent::Done(Ok(p)) = err.0 {
                        let _ = store.remove(&p.id);
                    }
                    break;
                }
            }
        });
        Ok(())
    }
    fn import_updates(&mut self) {
        let Some(mut imports) = self.imports.take() else {
            return;
        };
        let mut changed = false;
        loop {
            match imports.rx.try_recv() {
                Ok(ImportEvent::Review(name, reply)) => {
                    let trusted = self
                        .ui
                        .as_ref()
                        .is_some_and(|(_, w)| w.visible() && platform::confirm_web(w.0, &name));
                    let _ = reply.send(trusted);
                }
                Ok(ImportEvent::Done(Ok(p))) => {
                    self.recent = p.id.clone();
                    self.options.papers.insert(0, *p);
                    imports.added += 1;
                    self.import_number += 1;
                    changed = true
                }
                Ok(ImportEvent::Done(Err(e))) => {
                    log(&e);
                    imports.errors.push(e)
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.imports = Some(imports);
                    break;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.notice = if let Some(first) = imports.errors.first() {
                        format!("{} could not be imported. {first}", imports.errors.len())
                    } else if imports.added == 1 {
                        "Added to your wallpapers. Choose where to use it.".into()
                    } else {
                        format!("{} wallpapers added.", imports.added)
                    };
                    break;
                }
            }
        }
        if changed {
            self.save()
        }
    }
    fn panel_command(&mut self, c: Command) {
        let (key, v) = (c.key.as_str(), c.value.as_str());
        let flag = v == "true";
        let o = &mut self.options;
        let changed = match c.kind.as_str() {
            "ready" => {
                if let Some((page, _)) = &mut self.ui {
                    page.loaded()
                }
                self.preview.clear();
                log(concat!(
                    "Settings ready. Minazuki ",
                    env!("CARGO_PKG_VERSION")
                ));
                false
            }
            "hostError" => {
                self.close();
                log(&c.message);
                alert(&c.message);
                false
            }
            "musicPreview" => {
                self.preview = c.key;
                if let Some(f) = &mut self.feed {
                    f.resend = true
                }
                false
            }
            "import" => {
                if let Err(e) = self.import() {
                    self.notice = e.to_string()
                }
                false
            }
            "remove" => {
                if let (Some((_, w)), Some(p)) = (&self.ui, o.find(v)) {
                    if platform::confirm(w.0, &p.name) {
                        match self.store.remove(v) {
                            Ok(()) => {
                                o.forget(v);
                                self.recent.clear();
                                self.notice = "Removed from your wallpapers.".into();
                                self.save()
                            }
                            Err(e) => self.notice = format!("Unable to remove the copy. {e}"),
                        }
                    }
                }
                false
            }
            "assign" => {
                let ok = o.assign(key, v);
                if ok {
                    self.notice.clear()
                }
                ok
            }
            "paper" => o
                .papers
                .iter_mut()
                .find(|p| p.id == c.message)
                .is_some_and(|p| p.set(key, v)),
            "slider" => v.parse().is_ok_and(|n| o.slider(key, n)),
            "toggle" => match key {
                "startup" => {
                    match platform::set_startup(flag) {
                        Ok(()) => {
                            self.startup = platform::startup();
                            self.notice.clear()
                        }
                        Err(e) => self.notice = format!("Could not change startup. {e}"),
                    }
                    false
                }
                "neutral" => {
                    o.neutral = flag;
                    true
                }
                "pauseFull" => {
                    o.pause_full = flag;
                    self.full = flag && desktop::fullscreen();
                    true
                }
                "webRenderer" => {
                    o.web_renderer = flag;
                    self.restart();
                    true
                }
                "preferWorker" => {
                    o.prefer_worker = flag;
                    self.restart();
                    true
                }
                _ => false,
            },
            "select" if key == "brand" => {
                let Some(brand) = Brand::parse(v) else { return };
                if !o.select_brand(brand) {
                    return;
                }
                self.power = power::Provider::start(brand);
                self.reading = Reading {
                    firmware: "Checking".into(),
                    ..Default::default()
                };
                self.power.read(&mut self.reading);
                self.last_mode = Mode::Silent;
                self.red = false;
                self.notice.clear();
                true
            }
            "select" if key == "source" && o.brand.supports(v) => {
                o.source = c.value;
                true
            }
            "select" if key == "performance" && matches!(v, "red" | "hold" | "mono") => {
                o.performance = c.value;
                true
            }
            "learn" if matches!(key, "silent" | "turbo") => {
                self.power.read(&mut self.reading);
                match self.reading.learn(o, key == "turbo") {
                    Ok(()) => {
                        self.notice = format!(
                            "{} match saved.",
                            o.brand.title(if key == "turbo" {
                                Mode::Turbo
                            } else {
                                Mode::Silent
                            })
                        );
                        true
                    }
                    Err(e) => {
                        self.notice = e.to_string();
                        false
                    }
                }
            }
            "clear" => {
                o.silent_key.clear();
                o.turbo_key.clear();
                self.notice = "Saved matches cleared.".into();
                true
            }
            "reset" => {
                o.reset_art();
                true
            }
            "pause" => {
                self.paused = !self.paused;
                false
            }
            "restart" => {
                self.restart();
                false
            }
            "dismiss" => {
                self.notice.clear();
                false
            }
            _ => false,
        };
        if changed {
            self.save_state = "Saving";
            self.save_at = Some(Instant::now() + Duration::from_millis(350))
        }
    }
    fn wall_command(&mut self, c: Command) {
        match c.kind.as_str() {
            "ready" => {
                if let Some((Surface::Web(page), _)) = &mut self.wall {
                    page.loaded()
                }
                self.ready_id.clear()
            }
            "painted" => self.state = "Running",
            "mediaError" if self.active_id == c.key => {
                self.ready_id.clear();
                self.broken = true;
                if let Some(p) = self.options.find(&c.key) {
                    self.notice = format!(
                        "Could not play {}. Showing Minazuki instead. Try H.264 MP4 or WebM.",
                        p.name
                    );
                    log(&self.notice)
                }
            }
            "mediaReady" if self.active_id == c.key => {
                self.broken = false;
                self.ready_id = c.key;
                if let Some(f) = &mut self.feed {
                    f.resend = true
                }
            }
            "error" | "hostError" => {
                self.ready_id.clear();
                self.fault(c.message)
            }
            _ => (),
        }
    }
    fn refresh(&mut self) {
        let o = &self.options;
        let (mode, source) = self.reading.detect(o);
        self.red = mode.red(&o.performance, self.red);
        if mode != Mode::Unknown {
            self.last_mode = mode
        }
        let chosen = o.active(self.last_mode).filter(|p| !p.locked);
        let current = chosen.map_or("", |p| p.id.as_str());
        if self.active_id != current {
            self.active_id = current.into();
            self.broken = false;
            self.ready_id.clear();
            self.missing = chosen.is_some_and(|p| self.store.resolve(&p.id, &p.entry).is_none());
            if self.missing {
                self.notice = "The local copy of this wallpaper is missing. Add it again.".into()
            }
        }
        let imported = chosen.is_some() && !self.missing;
        self.sync_desktop(imported);
        let o = &self.options;
        let p = o
            .active(self.last_mode)
            .filter(|p| !p.locked && !self.missing);
        let live = p.filter(|_| !self.broken);
        let active = live.map_or("", |p| p.id.as_str());
        let style = p.filter(|_| !self.broken).map_or_else(
            || {
                if self.red {
                    "Red"
                } else if o.neutral {
                    "Monochrome"
                } else {
                    "Original"
                }
            },
            |p| &p.name,
        );
        let label = o.brand.title(mode);
        let status = if self.state != "Running" {
            self.state
        } else if self.paused {
            "Paused"
        } else if self.full {
            "Full screen"
        } else {
            "Running"
        };
        self.summary = format!("{label}  /  {style}");
        self.tray.update(format!("Minazuki · {label} · {status}"));
        let pause = self.paused || self.full;
        let running =
            p.filter(|p| !pause && self.wall.is_some() && p.id == self.ready_id && !self.broken);
        if let Some((Surface::Web(page), desktop)) = &mut self.wall {
            desktop.target(
                running
                    .filter(|p| p.mouse_interaction)
                    .map_or("", |p| &p.id),
                &self.tray.window,
            );
            if page.ready {
                page.update(json!({"type":"scene","paper":p,"settings":o.sliders,"neutral":o.neutral,"red":self.red,"paused":pause}).to_string())
            }
        }
        let layout = self
            .wall
            .as_ref()
            .map_or("Disconnected", |(_, d)| d.layout());
        let renderer = match &self.wall {
            Some((Surface::Native(_), _)) => "Built-in wallpaper uses Direct3D 11.",
            Some((Surface::Web(_), _)) if imported => "Imported wallpaper uses WebView2.",
            Some(_) if self.native_failed => "Direct3D unavailable. Using WebView2.",
            Some(_) => "Built-in wallpaper uses WebView2.",
            None => "Waiting for a desktop.",
        };
        let mut preview = None;
        if let Some((page, window)) = &mut self.ui {
            if page.ready {
                page.update(json!({"type":"status","options":o,"profiles":PROFILES,"importing":self.imports.is_some(),"importNumber":self.import_number,
     "recent":self.recent,"activeId":active,"liveControls":live.map(|p|&p.controls),"red":self.red,"paused":self.paused,"full":self.full,"startup":self.startup,
     "source":source,"notice":self.notice,"status":status,"saveState":self.save_state,"mode":mode,"style":style,
     "plan":self.reading.plan,"planId":self.reading.plan_id,"firmware":self.reading.firmware,"overlay":self.reading.windows_label(),
     "layout":layout,"renderer":renderer,"canLearn":!self.reading.key().is_empty()}).to_string());
                if window.visible() {
                    preview = o.find(&self.preview)
                }
            }
        }
        let targets = [running, preview].map(|p| {
            p.filter(|p| p.media_enabled())
                .map(|p| p.id.clone())
                .unwrap_or_default()
        });
        if targets != self.targets {
            self.targets = targets;
            if self.targets.iter().all(String::is_empty) {
                self.feed = None;
                self.tray.window.timer(3, 0)
            } else {
                self.feed.get_or_insert_with(media::Feed::start).resend = true;
                self.tray.window.timer(3, 33)
            }
        }
        self.sync_lyrics();
    }
    fn pages(&self) -> [Option<&Page>; 2] {
        [
            self.wall.as_ref().and_then(|v| v.0.page()),
            self.ui.as_ref().map(|v| &v.0),
        ]
    }
    fn sync_lyrics(&self) {
        for (page, id) in self.pages().into_iter().zip(&self.targets) {
            if let Some(page) = page {
                let enabled = self
                    .options
                    .find(id)
                    .is_some_and(|p| p.media_enabled() && p.online_lyrics);
                if enabled {
                    page.lyrics(id, self.feed.as_ref().and_then(|f| f.track.as_deref()))
                } else {
                    page.lyrics("", None)
                }
            }
        }
    }
    fn music(&mut self) {
        let Some(f) = &mut self.feed else { return };
        let mut packets = vec![];
        if let Ok(playback) = f.playback.try_recv() {
            let (track, time) = playback.unzip();
            if f.resend || track != f.track {
                packets.push(json!({"track":track.as_deref()}));
                f.track = track;
                f.resend = false
            }
            if let Some(t) = time {
                packets.push(json!({"timeline":t}))
            }
        } else if f.resend && f.track.is_some() {
            packets.push(json!({"track":f.track.as_deref()}));
            f.resend = false
        }
        if let Ok(levels) = f.levels.try_recv() {
            packets.push(json!({"audio":levels}))
        }
        if packets.is_empty() {
            return;
        }
        self.sync_lyrics();
        for (page, id) in self.pages().into_iter().zip(&self.targets) {
            if let Some(page) = page.filter(|_| !id.is_empty()) {
                for packet in &packets {
                    page.send(&json!({"type":"music","id":id,"data":packet}).to_string());
                }
            }
        }
    }
    fn pump(&mut self, instance: &Instance, quiet: bool) -> Result<()> {
        // Give normal launches a visible window before doing Explorer or firmware work.
        if !quiet {
            self.open()
        }
        let mut msg = MSG::default();
        let pacer = native::Pacer::new();
        'messages: loop {
            let deadline = match &self.wall {
                Some((Surface::Native(scene), _)) => scene.deadline(),
                _ => None,
            };
            unsafe {
                if let Some(due) = deadline {
                    pacer.wait(due);
                    if Instant::now() >= due {
                        if let Some((Surface::Native(scene), _)) = &mut self.wall {
                            if let Err(err) = scene.paint() {
                                self.fallback(err);
                                self.refresh()
                            }
                        }
                    }
                    if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
                        continue;
                    }
                    if msg.message == WM_QUIT {
                        break;
                    }
                } else if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let mut dirty = false;
            while let Some(event) = platform::next() {
                match event {
                    Event::End => break 'messages,
                    Event::Close(h) if self.ui.as_ref().is_some_and(|(_, w)| w.0 == h) => {
                        self.close()
                    }
                    Event::Close(h) if h == self.tray.window.0 => break 'messages,
                    Event::Resize(h) => {
                        if let Some((page, w)) = &self.ui {
                            if h == w.0 {
                                page.resize(w.visible())
                            }
                        }
                        if let Some((Surface::Web(page), d)) = &self.wall {
                            if h == d.window.0 {
                                page.resize(true)
                            }
                        }
                    }
                    Event::Open => self.open(),
                    Event::Menu => match self.tray.menu(&self.summary, self.paused) {
                        1 => self.open(),
                        2 => self.paused = !self.paused,
                        3 => self.restart(),
                        4 => break 'messages,
                        _ => (),
                    },
                    Event::Explorer => {
                        self.tray.reset();
                        self.restart()
                    }
                    Event::Tick(1) => {
                        if instance.stop() {
                            break 'messages;
                        }
                        dirty |= self.tick(instance);
                        continue;
                    }
                    Event::Tick(2) => {
                        if let Some((_, d)) = &mut self.wall {
                            d.sample(None, 0)
                        }
                        continue;
                    }
                    Event::Tick(3) => {
                        self.music();
                        continue;
                    }
                    Event::Mouse(down, wheel) => {
                        if let Some((_, d)) = &mut self.wall {
                            d.sample(down, wheel)
                        }
                        continue;
                    }
                    _ => continue,
                }
                dirty = true
            }
            while let Some(c) = self.ui.as_ref().and_then(|v| v.0.rx.try_recv().ok()) {
                self.panel_command(c);
                dirty = true
            }
            while let Some(c) = self
                .wall
                .as_ref()
                .and_then(|v| v.0.page())
                .and_then(|p| p.rx.try_recv().ok())
            {
                self.wall_command(c);
                dirty = true
            }
            if dirty {
                self.refresh()
            }
            if let Some((Surface::Web(page), d)) = &mut self.wall {
                page.dispatch(&mut d.route)
            }
        }
        self.close();
        self.restart();
        self.feed = None;
        Ok(())
    }
}
