use crate::catalog::{Paper, Store};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::Path,
};

const SLIDERS: [(&str, i32, i32, i32); 11] = [
    ("speed", 10, 200, 100),
    ("transition", 25, 200, 100),
    ("motion", 0, 200, 100),
    ("fps", 15, 120, 60),
    ("density", 50, 160, 100),
    ("size", 4, 14, 6),
    ("particles", 0, 200, 100),
    ("blood", 0, 200, 100),
    ("fog", 0, 200, 100),
    ("glow", 0, 200, 100),
    ("light", 20, 200, 100),
];
fn defaults() -> BTreeMap<String, i32> {
    SLIDERS
        .iter()
        .map(|&(key, _, _, v)| (key.to_owned(), v))
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sliders: BTreeMap<String, i32>,
    pub neutral: bool,
    pub pause_full: bool,
    pub prefer_worker: bool,
    pub performance: String,
    pub source: String,
    pub silent_key: String,
    pub turbo_key: String,
    pub papers: Vec<Paper>,
    pub silent_paper: String,
    pub turbo_paper: String,
    pub performance_paper: String,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            sliders: defaults(),
            neutral: true,
            pause_full: true,
            prefer_worker: false,
            performance: "mono".into(),
            source: "auto".into(),
            silent_key: String::new(),
            turbo_key: String::new(),
            papers: vec![],
            silent_paper: String::new(),
            turbo_paper: String::new(),
            performance_paper: String::new(),
        }
    }
}
impl Options {
    pub fn load(file: &Path, store: &Store) -> Result<Self> {
        if !file.exists() {
            return Ok(Self::default());
        }
        ensure!(
            fs::metadata(file)?.len() <= 4 * 1024 * 1024,
            "Settings file too large"
        );
        let raw = fs::read_to_string(file)?;
        let mut o: Self = serde_json::from_str(raw.trim_start_matches('\u{feff}'))?;
        let mut seen = HashSet::new();
        o.papers
            .retain_mut(|p| p.normalize() && seen.insert(p.id.clone()) && seen.len() <= 500);
        for p in &mut o.papers {
            p.cosmo = store.is_cosmo(p)
        }
        for id in [
            &mut o.silent_paper,
            &mut o.turbo_paper,
            &mut o.performance_paper,
        ] {
            if !o.papers.iter().any(|p| &p.id == id) {
                id.clear()
            }
        }
        if !matches!(o.source.as_str(), "auto" | "asus" | "windows" | "plan") {
            o.source = "auto".into()
        }
        if !matches!(o.performance.as_str(), "red" | "mono" | "hold") {
            o.performance = "mono".into()
        }
        if o.turbo_key == o.silent_key || o.turbo_key.len() > 128 {
            o.turbo_key.clear()
        }
        if o.silent_key.len() > 128 {
            o.silent_key.clear()
        }
        let old = std::mem::replace(&mut o.sliders, defaults());
        for (key, v) in old {
            o.slider(&key, v);
        }
        Ok(o)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let temp = path.with_extension("json.tmp");
        let mut f = fs::File::create(&temp)?;
        serde_json::to_writer(&mut f, self)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&temp, path)?;
        Ok(())
    }
    pub fn slider(&mut self, key: &str, n: i32) -> bool {
        if let Some(&(_, lo, hi, _)) = SLIDERS.iter().find(|s| s.0 == key) {
            self.sliders.insert(key.into(), n.clamp(lo, hi));
            true
        } else {
            false
        }
    }
    pub fn reset_art(&mut self) {
        self.sliders = defaults();
        self.neutral = true;
    }
    pub fn find(&self, id: &str) -> Option<&Paper> {
        self.papers.iter().find(|p| p.id == id)
    }
    pub fn assign(&mut self, mode: &str, id: &str) -> bool {
        if !id.is_empty() && self.find(id).is_none() {
            return false;
        }
        match mode {
            "all" => {
                self.silent_paper = id.into();
                self.performance_paper = id.into();
                self.turbo_paper = id.into()
            }
            "silent" => self.silent_paper = id.into(),
            "performance" => self.performance_paper = id.into(),
            "turbo" => self.turbo_paper = id.into(),
            _ => return false,
        }
        true
    }
    pub fn forget(&mut self, id: &str) {
        self.papers.retain(|p| p.id != id);
        for slot in [
            &mut self.silent_paper,
            &mut self.turbo_paper,
            &mut self.performance_paper,
        ] {
            if slot == id {
                slot.clear()
            }
        }
    }
    pub fn active(&self, mode: Mode) -> Option<&Paper> {
        self.find(match mode {
            Mode::Performance => &self.performance_paper,
            Mode::Turbo => &self.turbo_paper,
            _ => &self.silent_paper,
        })
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize)]
pub enum Mode {
    Silent,
    Performance,
    Turbo,
    #[default]
    Unknown,
}
impl Mode {
    pub fn from_asus(n: u32) -> Self {
        if n & 0x10000 == 0 || n >= 0x80000000 {
            return Self::Unknown;
        }
        match n & 0xffff {
            0 => Self::Performance,
            1 => Self::Turbo,
            2 => Self::Silent,
            _ => Self::Unknown,
        }
    }
    pub fn red(self, policy: &str, last: bool) -> bool {
        match self {
            Self::Silent => false,
            Self::Turbo => true,
            Self::Performance if policy != "hold" => policy == "red",
            _ => last,
        }
    }
}
#[derive(Default, Clone, Debug)]
pub struct Reading {
    pub plan: String,
    pub plan_id: String,
    pub overlay: String,
    pub asus: Mode,
    pub firmware: String,
}
impl Reading {
    pub fn key(&self) -> String {
        if self.plan_id.is_empty() && self.overlay.is_empty() && self.asus == Mode::Unknown {
            return String::new();
        }
        format!("{}|{}|{:?}", self.plan_id, self.overlay, self.asus)
    }
    pub fn plan_mode(&self) -> Mode {
        let s = self.plan.to_lowercase();
        if s.contains("silent") || s.contains("quiet") {
            return Mode::Silent;
        }
        if s.contains("turbo") {
            return Mode::Turbo;
        }
        match self.plan_id.as_str() {
            "64a64f24-65b9-4b56-befd-5ec1eaced9b3" => Mode::Silent,
            "6fecc5ae-f350-48a5-b669-b472cb895ccf" => Mode::Turbo,
            "381b4222-f694-41f0-9685-ff5bb260df2e" => Mode::Performance,
            _ if s.contains("balanced") || s.contains("performance") => Mode::Performance,
            "a1841308-3541-4fab-bc81-f71556f20b4a" => Mode::Silent,
            _ if s.contains("power saver") => Mode::Silent,
            _ => Mode::Unknown,
        }
    }
    pub fn windows_mode(&self) -> Mode {
        match self.overlay.as_str() {
            "ded574b5-45a0-4f42-8737-46345c09c238" => Mode::Turbo,
            "961cc777-2547-4f9d-8174-7d86181b8a7a" => Mode::Silent,
            "00000000-0000-0000-0000-000000000000" | "381b4222-f694-41f0-9685-ff5bb260df2e" => {
                Mode::Performance
            }
            _ => Mode::Unknown,
        }
    }
    pub fn windows_label(&self) -> &'static str {
        match self.windows_mode() {
            Mode::Turbo => "Best performance",
            Mode::Silent => "Best power efficiency",
            Mode::Performance => "Balanced",
            _ => "Unavailable",
        }
    }
    pub fn detect(&self, options: &Options) -> (Mode, &'static str) {
        let plan = (self.plan_mode(), "Power plan");
        let fw = (self.asus, "ASUS firmware");
        let os = (self.windows_mode(), "Windows power mode");
        match options.source.as_str() {
            "plan" => return plan,
            "asus" => return fw,
            "windows" => return os,
            _ => {}
        }
        let key = self.key();
        if !key.is_empty() {
            if key == options.silent_key {
                return (Mode::Silent, "Saved match");
            }
            if key == options.turbo_key {
                return (Mode::Turbo, "Saved match");
            }
        }
        for x in [plan, fw, os] {
            if matches!(x.0, Mode::Silent | Mode::Turbo) {
                return x;
            }
        }
        for x in [fw, plan, os] {
            if x.0 == Mode::Performance {
                return x;
            }
        }
        (Mode::Unknown, "No readable mode")
    }
    pub fn learn(&self, o: &mut Options, turbo: bool) -> Result<()> {
        let key = self.key();
        ensure!(!key.is_empty(), "No mode data is available yet.");
        let (dest, other) = if turbo {
            (&mut o.turbo_key, &o.silent_key)
        } else {
            (&mut o.silent_key, &o.turbo_key)
        };
        ensure!(&key!=other,"Both modes look identical. Wait for a different reading after switching, then try again.");
        *dest = key;
        o.source = "auto".into();
        Ok(())
    }
}
