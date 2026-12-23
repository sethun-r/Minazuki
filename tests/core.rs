use minazuki::{
    audio::{Spectrum, Timeline},
    catalog::*,
    model::*,
    mouse::Route,
};
use std::{fs, io::Write, path::PathBuf};
use uuid::Uuid;
use zip::{write::SimpleFileOptions, ZipWriter};
struct Temp(PathBuf, Store);
impl Temp {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("minazuki-{}", Uuid::new_v4()));
        let store = Store::new(dir.join("papers")).unwrap();
        Self(dir, store)
    }
    fn file(&self, name: &str, data: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, data).unwrap();
        path
    }
    fn archive(&self, entries: &[(&str, &str)]) -> PathBuf {
        let path = self.0.join("City.web");
        let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
        for &(name, s) in entries {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(s.as_bytes()).unwrap()
        }
        zip.finish().unwrap();
        path
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn old_settings_and_privilege_revalidation() {
    let temp = Temp::new();
    let json = r#"{"sliders":{"speed":125,"fps":300,"motion":0,"extra":23},"performance":"red","turboKey":"remembered","papers":[{"id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Kept","entry":"index.html","Cosmo":true,"Url":"https://invalid.example/"},{"id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","entry":"wallpaper.html","name":"Other","mouseInteraction":false}],"silentPaper":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","turboPaper":"bad"}"#;
    let path = temp.file("settings.json", &format!("\u{feff}{json}"));
    let o = Options::load(&path, &temp.1).unwrap();
    assert_eq!(o.performance, "red");
    assert_eq!(o.turbo_key, "remembered");
    assert_eq!(o.sliders.len(), 11);
    assert_eq!(o.sliders["speed"], 125);
    assert_eq!(o.sliders["fps"], 120);
    assert_eq!(o.sliders["motion"], 0);
    let kept = o.active(Mode::Silent).unwrap();
    assert!(kept.mouse_interaction && !kept.media_enabled() && !o.papers[1].mouse_interaction);
    assert_eq!(
        kept.url,
        "https://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.paper.example/index.html"
    );
    assert!(o.turbo_paper.is_empty());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("\u{feff}{json}")
    );
    o.save(&path).unwrap();
    let restored = Options::load(&path, &temp.1).unwrap();
    assert_eq!(restored.silent_paper, kept.id);
    assert!(!restored.papers[1].mouse_interaction);
}
#[test]
fn mode_selection_and_learning() {
    let mut o = Options::default();
    let mut r = Reading::default();
    assert_eq!(r.detect(&o).0, Mode::Unknown);
    assert!(r.learn(&mut o, true).is_err());
    for (raw, mode) in [
        (0, Mode::Unknown),
        (65536, Mode::Performance),
        (65537, Mode::Turbo),
        (65538, Mode::Silent),
        (0xfffffffe, Mode::Unknown),
        (0x80010001, Mode::Unknown),
    ] {
        assert_eq!(Mode::from_asus(raw), mode)
    }
    r.firmware_mode = Mode::Silent;
    r.overlay = "ded574b5-45a0-4f42-8737-46345c09c238".into();
    assert_eq!(r.detect(&o).0, Mode::Silent);
    r.plan = "ASUS Turbo".into();
    assert_eq!(r.detect(&o).0, Mode::Turbo);
    r.plan = "Balanced".into();
    r.firmware_mode = Mode::Unknown;
    assert_eq!(r.detect(&o).0, Mode::Turbo);
    r.learn(&mut o, false).unwrap();
    assert_eq!(r.detect(&o).0, Mode::Silent);
    assert!(r.learn(&mut o, true).is_err());
    o.source = "windows".into();
    assert_eq!(r.detect(&o).0, Mode::Turbo);
    assert!(
        Mode::Unknown.red("mono", true)
            && Mode::Performance.red("hold", true)
            && Mode::Performance.red("red", false)
    );
    assert!(
        !Mode::Performance.red("mono", true)
            && !Mode::Silent.red("red", true)
            && Mode::Turbo.red("mono", false)
    );
}
#[test]
fn import_assign_and_remove() {
    let temp = Temp::new();
    let original = temp.file("City #1.mp4", "sample");
    let mut video = temp.1.import(&original).unwrap();
    assert_eq!(video.kind, "video");
    assert_eq!(video.name, "City #1");
    assert!(video.set("rate", "150") && video.set("fit", "contain") && video.set("colors", "true"));
    let path = temp.file("Project.web", "<!doctype html><title>Test</title>");
    let mut web = temp.1.import(&path).unwrap();
    assert!(web.mouse_interaction);
    assert_eq!(web.kind, "web");
    assert!(web.set("mouseInteraction", "false"));
    assert!(!web.set("music", "true"));
    let mut o = Options {
        papers: vec![web.clone(), video.clone()],
        ..Options::default()
    };
    assert!(o.assign("all", &video.id));
    assert!(o.assign("turbo", &web.id));
    assert!(!o.assign("silent", "invalid"));
    assert!(o.active(Mode::Performance).unwrap().mouse_interaction);
    assert!(!o.active(Mode::Turbo).unwrap().mouse_interaction);
    let path = temp.0.join("settings.json");
    o.save(&path).unwrap();
    o = Options::load(&path, &temp.1).unwrap();
    assert_eq!(o.active(Mode::Silent).unwrap().rate, 150);
    temp.1.remove(&video.id).unwrap();
    o.forget(&video.id);
    assert!(original.is_file() && o.silent_paper.is_empty() && o.performance_paper.is_empty());
    assert!(o.assign("all", "") && o.active(Mode::Turbo).is_none());
}
#[test]
fn web_zip_metadata_and_encoding() {
    let t = Temp::new();
    let src = t.archive(&[
        ("outer/project.json", r#"{"file":"Page #1.html"}"#),
        ("outer/Page #1.html", "hello"),
        ("outer/index.html", "not selected"),
        ("outer/bad.exe", "ignored"),
    ]);
    let p = t.1.import(&src).unwrap();
    assert_eq!(p.entry, "outer/Page #1.html");
    assert!(p.url.ends_with("/outer/Page%20%231.html"));
    let url = format!("{}?v=1", p.url);
    let (id, path) = local_url(&url).unwrap();
    assert_eq!(
        t.1.resolve(id, &path),
        Some(t.1 .0.join(&p.id).join(&p.entry))
    );
    assert!(!t.1 .0.join(id).join("outer/bad.exe").exists());
}
#[test]
fn unsafe_imports_are_cleaned_up() {
    let t = Temp::new();
    for bad in [
        "../escape.html",
        "C:/evil.html",
        "dir/../index.html",
        "index.html:evil",
        "CON.html",
        "sub/aux/file.html",
        "foo./file.html",
    ] {
        assert!(!safe(bad));
        assert!(t.1.import(&t.archive(&[(bad, "test")])).is_err(), "{bad}");
    }
    assert!(t.1.import(&t.file("h.web", "junk")).is_err());
    assert!(t.1.import(&t.archive(&[("foo.js", "nothing")])).is_err());
    assert_eq!(fs::read_dir(&t.1 .0).unwrap().count(), 0);
}
#[test]
fn scoped_requests() {
    let host = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.paper.example";
    for u in [
        format!("https://{host}/%2e%2e/read.html"),
        format!("https://{host}.evil/index.html"),
        format!("http://{host}/go.html"),
        format!("https://{host}/a%5cb.html"),
    ] {
        assert!(local_url(&u).is_none(), "{u}");
    }
}
#[test]
fn byte_ranges() {
    for (s, bounds) in [
        ("", Some((0, 100))),
        ("bytes=25-", Some((25, 100))),
        ("bytes=-15", Some((85, 100))),
        ("bytes=5-900", Some((5, 100))),
        ("bytes=10-10", Some((10, 11))),
        ("bytes=100-", None),
        ("bytes=19-10", None),
        ("bytes=0-2,5-6", None),
        ("bytes=-0", None),
    ] {
        assert_eq!(byte_range(s, 100), bounds)
    }
}
#[test]
fn desktop_input_guard_and_release() {
    let mut r = Route::default();
    r.sample(false, true, 2, 3, 1., 0);
    r.sample(true, true, 45, 60, 1.5, 0);
    r.sample(true, false, 45, 60, 1.5, 0);
    assert!(r.take().is_none());
    r.sample(true, false, 120, 150, 1.5, 0);
    r.sample(true, true, 120, 150, 1.5, 0);
    for x in 121..=360 {
        r.sample(true, true, x, 270, 1.5, 0)
    }
    assert_eq!(r.take().unwrap().x, 80.);
    assert_eq!(r.take().unwrap().kind, "mousePressed");
    let last = r.take().unwrap();
    assert_eq!((last.x, last.y, last.buttons), (240., 180., 1));
    r.sample(true, false, 360, 270, 1.5, 0);
    r.reset(false);
    assert!(r.take().unwrap().x < 0.);
    assert_eq!(r.take().unwrap().kind, "mouseReleased");
    assert!(r.take().is_none());
    r.sample(true, false, 2, 3, 1., 120);
    r.take();
    assert_eq!(r.take().unwrap().delta_y, 120);
}
#[test]
fn media_clock_and_stereo_fft() {
    let time = Timeline::from_clock(12., 100., 2., 1.5, true);
    assert_eq!(time.position, 15.);
    assert_eq!(Timeline::from_clock(99., 100., 2., 1., true).position, 100.);
    assert_eq!(Timeline::from_clock(5., 100., 30., 1., false).position, 5.);
    let mut fft = Spectrum::new(48000);
    for i in 0..2048 {
        fft.push((std::f32::consts::TAU * 440. * i as f32 / 48000.).sin(), 0.)
    }
    let data = fft.read();
    assert_eq!(data.len(), 128);
    assert!(data[..64].iter().any(|n| *n > 40000));
    assert!(data[64..].iter().all(|n| *n == 0));
    for _ in 0..2048 {
        fft.push(0., 0.)
    }
    assert!(fft.read().iter().all(|n| *n == 0));
}

#[test]
fn manufacturer_profiles_and_plan_names() {
    use minazuki::brand::{Brand::*, PROFILES};
    for (maker, brand, plan, mode) in [
        (
            "ASUSTeK COMPUTER INC.",
            Asus,
            "Performance",
            Mode::Performance,
        ),
        ("LENOVO", Lenovo, "Legion Performance Mode", Mode::Turbo),
        ("Acer", Acer, "Predator Default", Mode::Performance),
        (
            "Micro-Star International",
            Msi,
            "Super Battery",
            Mode::Silent,
        ),
        ("HP", Hp, "OMEN Comfort", Mode::Silent),
        ("Alienware", Dell, "G Mode", Mode::Turbo),
        ("Razer", Razer, "Gaming", Mode::Turbo),
        ("Gigabyte Technology", Gigabyte, "Meeting", Mode::Silent),
        ("Unknown", Other, "High performance", Mode::Turbo),
    ] {
        assert_eq!(minazuki::brand::Brand::identify(maker), brand);
        assert_eq!(
            brand.plan(plan, "381b4222-f694-41f0-9685-ff5bb260df2e"),
            mode
        );
    }
    for p in PROFILES {
        for (mode, label) in [Mode::Silent, Mode::Performance, Mode::Turbo]
            .into_iter()
            .zip(p.modes)
        {
            assert_eq!(p.id.plan(label, ""), mode, "{} {label}", p.label);
        }
    }
}
#[test]
fn lenovo_priority_manual_and_saved_profiles() {
    use minazuki::brand::Brand;
    let t = Temp::new();
    let path = t.file(
        "options.json",
        r#"{"source":"asus","turboKey":"old","performance":"hold"}"#,
    );
    let mut o = Options::load_for(&path, &t.1, Brand::Lenovo).unwrap();
    assert_eq!(o.brand, Brand::Asus);
    assert_eq!(o.source, "firmware");
    assert!(o.select_brand(Brand::Lenovo));
    assert!(o.turbo_key.is_empty());
    assert_eq!(o.performance, "mono");
    let mut r = Reading {
        plan: "High performance".into(),
        plan_id: "shared".into(),
        ..Default::default()
    };
    for (code, mode) in [(1, Mode::Silent), (2, Mode::Performance), (3, Mode::Turbo)] {
        r.firmware_mode = Mode::from_lenovo(code);
        assert_eq!(r.detect(&o), (mode, "Lenovo firmware"))
    }
    for code in [0, 4, 255, u32::MAX] {
        assert_eq!(Mode::from_lenovo(code), Mode::Unknown)
    }
    r.firmware_mode = Mode::Unknown;
    r.firmware = "Custom".into();
    r.learn(&mut o, false).unwrap();
    assert_eq!(r.detect(&o).0, Mode::Silent);
    o.performance = "red".into();
    o.select_brand(Brand::Msi);
    assert_eq!(r.detect(&o).0, Mode::Turbo);
    assert!(!o.brand.supports("firmware"));
    o.source = "middle".into();
    assert_eq!(r.detect(&o), (Mode::Performance, "Manual"));
    o.save(&path).unwrap();
    let mut loaded = Options::load_for(&path, &t.1, Brand::Other).unwrap();
    assert_eq!(loaded.brand, Brand::Msi);
    assert_eq!(loaded.source, "middle");
    loaded.select_brand(Brand::Lenovo);
    assert_eq!(loaded.performance, "red");
    assert_eq!(r.detect(&loaded).0, Mode::Silent);
    loaded.select_brand(Brand::Asus);
    assert_eq!(loaded.turbo_key, "old");
    assert_eq!(loaded.performance, "hold");
}
