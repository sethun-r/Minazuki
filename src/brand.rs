//! Each brand maps its own mode names onto the same three wallpaper slots.
//! Only providers with a known, read-only WMI method are ever queried.
use crate::model::Mode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Brand {
    #[default]
    Asus,
    Lenovo,
    Acer,
    Msi,
    Hp,
    Dell,
    Razer,
    Gigabyte,
    #[serde(other)]
    Other,
}
#[derive(Debug, Serialize)]
pub struct Profile {
    pub id: Brand,
    pub label: &'static str,
    pub tool: &'static str,
    pub modes: [&'static str; 3],
    pub firmware: Option<&'static str>,
}
use Brand::*;
pub const PROFILES: [Profile; 9] = [
    Profile {
        id: Asus,
        label: "ASUS · ROG / TUF",
        tool: "Armoury Crate or Fn + F5",
        modes: ["Silent", "Performance", "Turbo"],
        firmware: Some("ASUS firmware"),
    },
    Profile {
        id: Lenovo,
        label: "Lenovo · Legion / LOQ",
        tool: "Lenovo Vantage or Fn + Q",
        modes: ["Quiet", "Balance", "Performance"],
        firmware: Some("Lenovo firmware"),
    },
    Profile {
        id: Acer,
        label: "Acer · Predator / Nitro",
        tool: "PredatorSense or NitroSense",
        modes: ["Quiet", "Balanced", "Turbo"],
        firmware: None,
    },
    Profile {
        id: Msi,
        label: "MSI",
        tool: "MSI Center",
        modes: ["Silent", "Balanced", "Extreme Performance"],
        firmware: None,
    },
    Profile {
        id: Hp,
        label: "HP · OMEN / Victus",
        tool: "OMEN Gaming Hub",
        modes: ["Eco", "Balanced", "Performance"],
        firmware: None,
    },
    Profile {
        id: Dell,
        label: "Dell · Alienware / G",
        tool: "Alienware Command Center",
        modes: ["Quiet", "Balanced", "Performance"],
        firmware: None,
    },
    Profile {
        id: Razer,
        label: "Razer · Blade",
        tool: "Razer Synapse",
        modes: ["Silent", "Balanced", "Boost"],
        firmware: None,
    },
    Profile {
        id: Gigabyte,
        label: "Gigabyte · AORUS",
        tool: "GIGABYTE Control Center",
        modes: ["Quiet", "Normal", "Performance"],
        firmware: None,
    },
    Profile {
        id: Other,
        label: "Other · Windows",
        tool: "Windows power settings",
        modes: ["Efficiency", "Balanced", "Best performance"],
        firmware: None,
    },
];
impl Brand {
    pub fn profile(self) -> &'static Profile {
        PROFILES
            .iter()
            .find(|p| p.id == self)
            .expect("profile for every brand")
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "asus" => Some(Asus),
            "lenovo" => Some(Lenovo),
            "acer" => Some(Acer),
            "msi" => Some(Msi),
            "hp" => Some(Hp),
            "dell" => Some(Dell),
            "razer" => Some(Razer),
            "gigabyte" => Some(Gigabyte),
            "other" => Some(Other),
            _ => None,
        }
    }
    pub fn identify(maker: &str) -> Self {
        let s = maker.trim().to_ascii_lowercase();
        if s.contains("asus") {
            Asus
        } else if s.contains("lenovo") {
            Lenovo
        } else if s.contains("acer") {
            Acer
        } else if s.contains("micro-star") || s == "msi" {
            Msi
        } else if s.starts_with("hp") || s.contains("hewlett-packard") {
            Hp
        } else if s.contains("dell") || s.contains("alienware") {
            Dell
        } else if s.contains("razer") {
            Razer
        } else if s.contains("gigabyte") || s.contains("aorus") {
            Gigabyte
        } else {
            Other
        }
    }
    pub fn title(self, mode: Mode) -> &'static str {
        let labels = self.profile().modes;
        match mode {
            Mode::Silent => labels[0],
            Mode::Performance => labels[1],
            Mode::Turbo => labels[2],
            Mode::Unknown => "Unknown mode",
        }
    }
    pub fn supports(self, source: &str) -> bool {
        matches!(
            source,
            "auto" | "windows" | "plan" | "low" | "middle" | "high"
        ) || source == "firmware" && self.profile().firmware.is_some()
    }
    pub fn plan(self, name: &str, id: &str) -> Mode {
        let normalized = name
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let has = |words: &[&str]| {
            words
                .iter()
                .any(|label| normalized.split_whitespace().any(|s| s == *label))
        };
        // Explicit product modes win over a shared Windows Balanced plan GUID.
        if has(&["silent", "quiet", "efficiency", "eco", "powersave", "saver"])
            || normalized.contains("battery saving")
        {
            return Mode::Silent;
        }
        if has(&["turbo", "boost", "extreme", "overdrive"])
            || [
                "high performance",
                "ultimate performance",
                "best performance",
                "maximum performance",
            ]
            .iter()
            .any(|s| normalized.contains(s))
        {
            return Mode::Turbo;
        }
        match self {
            Asus => match id {
                "64a64f24-65b9-4b56-befd-5ec1eaced9b3" => return Mode::Silent,
                "6fecc5ae-f350-48a5-b669-b472cb895ccf" => return Mode::Turbo,
                _ => {}
            },
            Lenovo if normalized.contains("intelligent cooling") => return Mode::Performance,
            Dell if has(&["cool"]) => return Mode::Silent,
            Dell if normalized.contains("full speed") || normalized.contains("g mode") => {
                return Mode::Turbo
            }
            Msi if normalized.contains("super battery") => return Mode::Silent,
            Razer if has(&["gaming", "creator"]) => return Mode::Turbo,
            Gigabyte if has(&["meeting", "saving"]) => return Mode::Silent,
            Gigabyte if has(&["gaming", "creator", "sport"]) => return Mode::Turbo,
            Acer if has(&["default"]) => return Mode::Performance,
            Hp if has(&["comfort", "cool"]) => return Mode::Silent,
            _ => {}
        }
        if has(&["balanced", "balance", "normal", "standard", "optimized"]) {
            return Mode::Performance;
        }
        if has(&["performance"]) {
            return if self == Asus {
                Mode::Performance
            } else {
                Mode::Turbo
            };
        }
        match id {
            "a1841308-3541-4fab-bc81-f71556f20b4a" => Mode::Silent,
            "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" | "e9a42b02-d5df-448d-aa00-03f14749eb61" => {
                Mode::Turbo
            }
            "381b4222-f694-41f0-9685-ff5bb260df2e" => Mode::Performance,
            _ => Mode::Unknown,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub source: String,
    pub silent_key: String,
    pub turbo_key: String,
    pub performance: String,
}
impl Preferences {
    pub fn normalize(&mut self, brand: Brand) {
        if self.source == "asus" && brand == Asus {
            self.source = "firmware".into()
        }
        if !brand.supports(&self.source) {
            self.source = "auto".into()
        }
        if !matches!(self.performance.as_str(), "mono" | "hold" | "red") {
            self.performance = "mono".into()
        }
        if self.silent_key.len() > 128 {
            self.silent_key.clear()
        }
        if self.turbo_key.len() > 128 || self.turbo_key == self.silent_key {
            self.turbo_key.clear()
        }
    }
}
