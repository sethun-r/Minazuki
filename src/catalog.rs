use anyhow::{ensure, Result};
use percent_encoding::{percent_decode_str, utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};
mod import;
use import::Assets;
pub use import::Review;

pub fn valid_id(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
pub fn encode(s: &str) -> String {
    const URL_PART: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
        .remove(b'.')
        .remove(b'-')
        .remove(b'_')
        .remove(b'~');
    utf8_percent_encode(s, URL_PART).to_string()
}
fn ext(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
fn kind(name: &str) -> &'static str {
    match ext(name).as_str() {
        "mp4" | "m4v" | "webm" => "video",
        "png" | "apng" | "jpg" | "jpeg" | "webp" | "gif" => "image",
        "html" | "htm" => "web",
        _ => "",
    }
}
pub fn mime(name: &str) -> Option<&'static str> {
    Some(match ext(name).as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "gif" => "image/gif",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "apng" => "image/apng",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "htm" | "html" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "txt" | "vert" | "frag" | "glsl" => "text/plain",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "otf" => "font/otf",
        "ttf" => "font/ttf",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "gltf" => "model/gltf+json",
        "glb" => "model/gltf-binary",
        "bin" => "application/octet-stream",
        _ => return None,
    })
}
pub fn safe(name: &str) -> bool {
    if name.encode_utf16().count() > 512
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}') || "\\:*?\"<>|".contains(c))
    {
        return false;
    }
    name.split('/').all(|p| {
        if p.is_empty() || p.ends_with([' ', '.']) || p.encode_utf16().count() > 240 {
            return false;
        }
        let base = p
            .split('.')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_uppercase();
        !matches!(
            base.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) && !["LPT", "COM"].iter().any(|prefix| {
            base.strip_prefix(prefix)
                .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        })
    })
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Paper {
    pub id: String,
    pub name: String,
    pub entry: String,
    pub kind: String,
    pub fit: String,
    pub rate: i32,
    pub brightness: i32,
    pub contrast: i32,
    pub saturation: i32,
    pub hue: i32,
    pub blur: i32,
    pub zoom: i32,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, serde_json::Value>,
    #[serde(skip)]
    pub controls: Vec<crate::properties::Control>,
    #[serde(skip_deserializing)]
    pub lively: bool,
    pub colors: bool,
    pub mouse_interaction: bool,
    pub music: bool,
    pub online_lyrics: bool,
    // Always regenerate privileges and URL from the local copy, never from user JSON.
    #[serde(rename = "Cosmo", skip_deserializing)]
    pub cosmo: bool,
    #[serde(skip_deserializing)]
    pub locked: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub approval: String,
    #[serde(rename = "Url", skip_deserializing)]
    pub url: String,
}
impl Default for Paper {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            entry: String::new(),
            kind: String::new(),
            fit: "cover".into(),
            rate: 100,
            brightness: 100,
            contrast: 100,
            saturation: 100,
            hue: 0,
            blur: 0,
            zoom: 100,
            properties: BTreeMap::new(),
            controls: Vec::new(),
            lively: false,
            colors: false,
            mouse_interaction: true,
            music: true,
            online_lyrics: false,
            cosmo: false,
            locked: false,
            approval: String::new(),
            url: String::new(),
        }
    }
}
impl Paper {
    pub fn normalize(&mut self) -> bool {
        if !valid_id(&self.id) || self.name.trim().is_empty() || !safe(&self.entry) {
            return false;
        }
        self.kind = kind(&self.entry).into();
        if self.kind.is_empty() {
            return false;
        }
        self.name = self.name.chars().take(98).collect();
        if !matches!(self.fit.as_str(), "contain" | "fill") {
            self.fit = "cover".into()
        }
        self.rate = self.rate.clamp(25, 300);
        self.brightness = self.brightness.clamp(10, 180);
        self.contrast = self.contrast.clamp(0, 200);
        self.saturation = self.saturation.clamp(0, 200);
        self.hue = self.hue.clamp(-180, 180);
        self.blur = self.blur.clamp(0, 20);
        self.zoom = self.zoom.clamp(100, 200);
        let path = self
            .entry
            .split('/')
            .map(encode)
            .collect::<Vec<_>>()
            .join("/");
        self.url = format!("https://{}.paper.example/{path}", self.id);
        true
    }
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let flag = value == "true";
        if let Some(k) = key.strip_prefix("property:") {
            return self.set_property(k, value);
        }
        match key {
            "resetAppearance" => {
                // Keep identity, privacy and input settings unchanged.
                self.rate = 100;
                self.brightness = 100;
                self.contrast = 100;
                self.saturation = 100;
                self.zoom = 100;
                self.blur = 0;
                self.hue = 0;
                self.fit = "cover".into();
                self.colors = false;
                self.properties = self
                    .controls
                    .iter()
                    .map(|c| (c.key.clone(), c.initial.clone()))
                    .collect();
            }
            "brightness" | "rate" | "contrast" | "saturation" | "hue" | "blur" | "zoom" => {
                let Ok(n) = value.parse() else { return false };
                match key {
                    "rate" => self.rate = n,
                    "contrast" => self.contrast = n,
                    "saturation" => self.saturation = n,
                    "hue" => self.hue = n,
                    "blur" => self.blur = n,
                    "zoom" => self.zoom = n,
                    _ => self.brightness = n,
                }
            }
            "fit" => self.fit = value.into(),
            "colors" => self.colors = flag,
            "mouseInteraction" => self.mouse_interaction = flag,
            "music" if self.cosmo => self.music = flag,
            "onlineLyrics" if self.cosmo => self.online_lyrics = flag,
            _ => return false,
        }
        self.normalize()
    }
    pub fn media_enabled(&self) -> bool {
        !self.locked && self.cosmo && self.music
    }
}

// Imported frames have a unique origin per random directory. Decode only after
// matching the complete HTTPS authority and re-check every path component.
pub fn local_url(uri: &str) -> Option<(&str, String)> {
    let (host, path) = uri.strip_prefix("https://")?.split_once('/')?;
    let id = host.strip_suffix(".paper.example")?;
    if !valid_id(id) {
        return None;
    }
    let path = percent_decode_str(path.split(['?', '#']).next()?)
        .decode_utf8()
        .ok()?
        .into_owned();
    safe(&path).then_some((id, path))
}
fn regular(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    if meta.file_type().is_symlink() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    Some(meta)
}

#[derive(Clone, Debug)]
pub struct Store(pub PathBuf, Arc<RwLock<HashMap<String, Assets>>>);
impl Store {
    pub fn new(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&dir)?;
        ensure!(
            regular(&dir).is_some_and(|m| m.is_dir()),
            "Invalid wallpaper folder"
        );
        Ok(Self(dir, Default::default()))
    }
    fn local_file(&self, id: &str, name: &str) -> Option<PathBuf> {
        if !valid_id(id) || !safe(name) {
            return None;
        }
        let mut p = self.0.join(id);
        for part in name.split('/') {
            if !regular(&p)?.is_dir() {
                return None;
            }
            p.push(part)
        }
        regular(&p)?.is_file().then_some(p)
    }
    pub fn is_cosmo(&self, p: &Paper) -> bool {
        if !p
            .entry
            .rsplit('/')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("index.html"))
        {
            return false;
        }
        let prefix = p
            .entry
            .rsplit_once('/')
            .map(|(f, _)| format!("{f}/"))
            .unwrap_or_default();
        let mut key = Sha256::new();
        for name in [
            "index.html",
            "css/style.css",
            "js/analyzer.js",
            "js/app.js",
            "js/flow.js",
            "js/lyrics.js",
            "js/palette.js",
            "js/settings-panel.js",
        ] {
            let Some(path) = self.resolve(&p.id, &format!("{prefix}{name}")) else {
                return false;
            };
            if fs::metadata(&path).map_or(true, |m| m.len() > 65536) {
                return false;
            }
            let Ok(text) = fs::read_to_string(path) else {
                return false;
            };
            key.update(Sha256::digest(
                text.trim_start_matches('\u{feff}')
                    .replace("\r\n", "\n")
                    .as_bytes(),
            ))
        }
        format!("{:x}", key.finalize())
            == "8300a8a2054b45453626f9d7bbba37f11e9af8580f6bd4ac96e77ccac881e20d"
    }
    pub fn remove(&self, id: &str) -> Result<()> {
        ensure!(valid_id(id), "Invalid wallpaper ID");
        self.1.write().unwrap().remove(id);
        let dir = self.0.join(id);
        if dir.exists() {
            ensure!(
                regular(&dir).is_some_and(|m| m.is_dir()),
                "Invalid wallpaper folder"
            );
            fs::remove_dir_all(dir)?
        }
        Ok(())
    }
}
// Inclusive start, exclusive end. No multipart ranges.
pub fn byte_range(header: &str, length: u64) -> Option<(u64, u64)> {
    if header.is_empty() {
        return Some((0, length));
    }
    if length == 0 {
        return None;
    }
    let (a, b) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    if a.is_empty() {
        let n = b.parse::<u64>().ok()?;
        return (n > 0).then_some((length.saturating_sub(n), length));
    }
    let start = a.parse::<u64>().ok()?;
    let end = if b.is_empty() {
        length
    } else {
        b.parse::<u64>().ok()?.saturating_add(1).min(length)
    };
    (start < end).then_some((start, end))
}
