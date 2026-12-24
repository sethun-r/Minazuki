//! Read supported settings from an imported web project's local manifest.
//! Only the user's overrides go into settings.json. Labels and constraints
//! are rebuilt from the installed copy, never interpreted as HTML or code.
use crate::catalog::{Paper, Store};
use serde::Serialize;
use serde_json::{json, Value};
use std::fs;

#[derive(Debug, Clone, Serialize)]
pub struct Control {
    pub key: String,
    label: String,
    #[serde(flatten)]
    kind: Kind,
    pub initial: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Kind {
    Slider { min: f64, max: f64, step: f64 },
    Switch,
    Color,
    Choice { items: Vec<(String, Value)> },
}

fn label(text: &Value, fallback: &str, locale: &Value) -> String {
    let id = text.as_str().unwrap_or(fallback);
    let name = locale.get(id).and_then(Value::as_str).unwrap_or(id).trim();
    let plain = if name.is_empty() || name.contains(['<', '>']) {
        fallback
    } else {
        name
    };
    plain.chars().filter(|c| !c.is_control()).take(90).collect()
}

fn is_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())
}

fn color_hex(raw: &str) -> Option<String> {
    if is_color(raw) {
        return Some(raw.to_owned());
    }
    let mut rgb = String::from("#");
    for channel in raw.split_whitespace() {
        let n = channel.parse::<f64>().ok()?;
        if !(0.0..=1.0).contains(&n) {
            return None;
        }
        rgb.push_str(&format!("{:02x}", (n * 255.).round() as u8));
    }
    is_color(&rgb).then_some(rgb)
}

impl Control {
    fn read(key: &str, meta: &Value, locale: &Value) -> Option<Self> {
        if key.is_empty()
            || key.len() > 64
            || !key
                .bytes()
                .all(|v| v.is_ascii_alphanumeric() || v == b'_' || v == b'-')
            || matches!(
                key,
                "constructor" | "prototype" | "__proto__" | "schemecolor"
            )
        {
            return None;
        }
        let mut initial = meta.get("value")?.clone();
        let kind = match meta["type"].as_str()? {
            "slider" => {
                let min = meta["min"].as_f64()?;
                let max = meta["max"].as_f64()?;
                let step = meta["step"].as_f64().unwrap_or_else(|| {
                    let decimals = meta["precision"].as_i64().unwrap_or(0).clamp(0, 6);
                    10f64.powi(-decimals as i32)
                });
                if min >= max || min < -1e7 || max > 1e7 || !(1e-6..=1e7).contains(&step) {
                    return None;
                }
                Kind::Slider { min, max, step }
            }
            "bool" | "checkbox" => Kind::Switch,
            "color" => {
                initial = json!(color_hex(initial.as_str()?)?);
                Kind::Color
            }
            "combo" | "dropdown" => {
                let entries = meta
                    .get("options")
                    .or_else(|| meta.get("items"))?
                    .as_array()?;
                let items = entries
                    .iter()
                    .take(64)
                    .enumerate()
                    .filter_map(|(i, entry)| {
                        let (text, value) = if entry.is_string() {
                            (entry, json!(i))
                        } else {
                            (&entry["label"], entry.get("value")?.clone())
                        };
                        if !(value.is_number()
                            || value.is_boolean()
                            || value.as_str().is_some_and(|s| s.len() <= 96))
                        {
                            return None;
                        }
                        Some((label(text, &value.to_string(), locale), value))
                    })
                    .collect();
                Kind::Choice { items }
            }
            _ => return None,
        };
        let c = Self {
            key: key.into(),
            label: label(&meta["text"], key, locale),
            kind,
            initial,
        };
        c.accepts(&c.initial).then_some(c)
    }

    fn accepts(&self, v: &Value) -> bool {
        match &self.kind {
            Kind::Slider { min, max, .. } => v.as_f64().is_some_and(|n| n >= *min && n <= *max),
            Kind::Switch => v.is_boolean(),
            Kind::Color => v.as_str().is_some_and(is_color),
            Kind::Choice { items } => items.iter().any(|(_, value)| value == v),
        }
    }
}

impl Paper {
    pub(crate) fn set_property(&mut self, key: &str, raw: &str) -> bool {
        let Ok(value) = serde_json::from_str::<Value>(raw) else {
            return false;
        };
        if !self
            .controls
            .iter()
            .any(|c| c.key == key && c.accepts(&value))
        {
            return false;
        }
        self.properties.insert(key.into(), value);
        true
    }
}

impl Store {
    pub fn load_controls(&self, p: &mut Paper) {
        p.controls.clear();
        p.lively = false;
        if p.kind == "web" {
            let mut prefix = p.entry.rsplit_once('/').map_or("", |(parent, _)| parent);
            // The entry page may be nested below the package manifest.
            for _ in 0..8 {
                for leaf in [
                    "project.json",
                    "LivelyProperties.json",
                    "livelyproperties.json",
                ] {
                    let name = if prefix.is_empty() {
                        leaf.to_owned()
                    } else {
                        format!("{prefix}/{leaf}")
                    };
                    let Some(path) = self.resolve(&p.id, &name) else {
                        continue;
                    };
                    if !fs::metadata(&path).is_ok_and(|m| m.len() <= 256 * 1024) {
                        continue;
                    }
                    let Ok(text) = fs::read_to_string(path) else {
                        continue;
                    };
                    let Ok(doc) =
                        serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
                    else {
                        continue;
                    };
                    let lively = leaf != "project.json";
                    let section = if lively {
                        &doc
                    } else {
                        &doc["general"]["properties"]
                    };
                    let Some(props) = section.as_object() else {
                        continue;
                    };
                    let locale = &doc["general"]["localization"]["en-us"];
                    let mut controls: Vec<_> = props
                        .iter()
                        .filter_map(|(key, meta)| {
                            let order = meta["order"]
                                .as_i64()
                                .or_else(|| meta["index"].as_i64())
                                .unwrap_or(i64::MAX);
                            Some((order, Control::read(key, meta, locale)?))
                        })
                        .collect();
                    if controls.is_empty() {
                        continue;
                    }
                    controls.sort_by_key(|(order, _)| *order);
                    p.controls = controls.into_iter().take(64).map(|(_, c)| c).collect();
                    p.lively = lively;
                    break;
                }
                if !p.controls.is_empty() || prefix.is_empty() {
                    break;
                }
                prefix = prefix.rsplit_once('/').map_or("", |(parent, _)| parent);
            }
        }
        p.properties
            .retain(|key, v| p.controls.iter().any(|c| &c.key == key && c.accepts(v)));
    }
}
