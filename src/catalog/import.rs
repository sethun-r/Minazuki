//! Inspect every entry before writing anything. Archive paths are virtual names
//! only. Interactive projects need native consent tied to the exact asset map.
use super::{ext, kind, mime, regular, safe, Paper, Store};
use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;
use zip::ZipArchive;

const MIB: u64 = 1024 * 1024;
const MAX_TOTAL: u64 = 2048 * MIB;
const MAX_WEB: u64 = 256 * MIB;
const MAX_TEXT: u64 = 8 * MIB;
const MAX_ENTRIES: usize = 4096;
const MAX_INDEX: u64 = 8 * MIB;

// Only native import handlers may resubmit this digest after confirmation.
#[derive(Debug)]
pub struct Review(pub String);
impl fmt::Display for Review {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Web wallpapers can run JavaScript. Only import projects you trust.")
    }
}
impl std::error::Error for Review {}

// For web content the values are SHA-256 digests. A single empty digest
// registers just the playable media file, including older local media.
pub(super) type Assets = BTreeMap<String, String>;

fn receipt(entry: &str, index: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"Minazuki web v1\0");
    hash.update(entry);
    hash.update([0]);
    hash.update(index);
    format!("{:x}", hash.finalize())
}
fn fingerprint(mut input: impl Read, size: u64, mut out: impl Write) -> Result<String> {
    let mut sha = Sha256::new();
    let mut buf = [0; 65536];
    let mut left = size;
    loop {
        let cap = buf.len().min((left + 1) as usize);
        let n = input.read(&mut buf[..cap])?;
        if n == 0 {
            break;
        }
        ensure!(n as u64 <= left, "File exceeded its declared size.");
        left -= n as u64;
        sha.update(&buf[..n]);
        out.write_all(&buf[..n])?;
    }
    ensure!(left == 0, "Incomplete wallpaper file.");
    Ok(format!("{:x}", sha.finalize()))
}

impl Store {
    // Only serve paths explicitly registered for this wallpaper. No raw
    // archive names or unverified legacy web folders reach either webview.
    pub fn resolve(&self, id: &str, name: &str) -> Option<PathBuf> {
        if !safe(name) || mime(name).is_none() {
            return None;
        }
        let hash = self.1.read().ok()?.get(id)?.get(name)?.clone();
        if hash.is_empty() {
            return self.local_file(id, name);
        }
        let path = self.local_file(id, &format!("{hash}.asset"))?;
        let file = File::open(&path).ok()?;
        let size = file.metadata().ok()?.len();
        if size > MAX_WEB {
            return None;
        }
        // Recheck scriptable responses even if changed while the app is open.
        if text_asset(name)
            && (size > MAX_TEXT || fingerprint(file, size, io::sink()).ok()? != hash)
        {
            return None;
        }
        Some(path)
    }
    fn verified_index(&self, paper: &Paper) -> Result<Assets> {
        ensure!(paper.approval.len() == 64, "Web project needs review.");
        let path = self
            .local_file(&paper.id, "assets.json")
            .context("Missing web index")?;
        let mut data = Vec::new();
        File::open(path)?
            .take(MAX_INDEX + 1)
            .read_to_end(&mut data)?;
        ensure!(
            data.len() as u64 <= MAX_INDEX && receipt(&paper.entry, &data) == paper.approval,
            "The project changed."
        );
        let index: Assets = serde_json::from_slice(&data)?;
        ensure!(
            index.len() <= MAX_ENTRIES && index.contains_key(&paper.entry),
            "Invalid web index"
        );
        let mut left = MAX_WEB;
        for (name, hash) in &index {
            ensure!(
                safe(name)
                    && mime(name).is_some()
                    && hash.len() == 64
                    && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                "Invalid web asset"
            );
            let path = self
                .local_file(&paper.id, &format!("{hash}.asset"))
                .context("Missing web asset")?;
            let file = File::open(path)?;
            let size = file.metadata()?.len();
            ensure!(
                size <= left && fingerprint(file, size, io::sink())? == *hash,
                "The project changed."
            );
            left -= size;
        }
        Ok(index)
    }
    pub fn register(&self, paper: &mut Paper) {
        paper.cosmo = false;
        paper.locked = false;
        let assets = if kind(&paper.entry) == "web" {
            match self.verified_index(paper) {
                Ok(index) => index,
                Err(_) => {
                    self.1.write().unwrap().remove(&paper.id);
                    paper.locked = true;
                    paper.controls.clear();
                    paper.lively = false;
                    return;
                }
            }
        } else {
            BTreeMap::from([(paper.entry.clone(), String::new())])
        };
        self.1.write().unwrap().insert(paper.id.clone(), assets);
        self.load_controls(paper);
        paper.cosmo = self.is_cosmo(paper);
    }
    pub fn import(&self, src: &Path) -> Result<Paper> {
        self.import_approved(src, "")
    }
    pub fn import_approved(&self, src: &Path, approval: &str) -> Result<Paper> {
        ensure!(
            regular(src).is_some_and(|m| m.is_file()),
            "Select a regular local wallpaper file."
        );
        let name = src
            .file_stem()
            .context("Missing file name")?
            .to_string_lossy()
            .into_owned();
        let mut source = File::open(src)?;
        let size = source.metadata()?.len();
        ensure!(
            (1..=MAX_TOTAL).contains(&size),
            "Wallpaper must be nonempty and at most 2 GiB."
        );
        let mut suffix = ext(&src.to_string_lossy());
        if suffix == "web" {
            let mut start = [0; 2];
            source.read_exact(&mut start)?;
            source.rewind()?;
            suffix = if &start == b"PK" { "zip" } else { "html" }.into();
        }
        let (mut input, mut files) = if suffix == "zip" {
            let count = check_directory(&mut source, size)?;
            let mut zip = ZipArchive::new(source)?;
            ensure!(
                zip.len() == count && zip.offset() == 0,
                "Inconsistent or duplicate ZIP entries."
            );
            let entries = check_entries(&mut zip)?;
            (Input::Zip(zip), entries)
        } else {
            let leaf = format!("wallpaper.{suffix}");
            ensure!(!kind(&leaf).is_empty(), "Unsupported file format.");
            (Input::Single(source), vec![Member::new(0, leaf, size)])
        };

        let mut manifests = Vec::new();
        for member in &mut files {
            let mut data = input.read(member.index)?;
            let (hash, document) = inspect(&member.name, member.size, &mut data)?;
            member.hash = hash;
            if let Some(info) = document {
                manifests.push((member.name.clone(), info))
            }
        }
        let selected = choose(&files, manifests)?;
        ensure!(selected.size > 0, "Empty wallpaper.");
        let web = kind(&selected.name) == "web";
        let mut paper = Paper {
            id: Uuid::new_v4().simple().to_string(),
            name,
            entry: if web {
                selected.name.clone()
            } else {
                format!("wallpaper.{}", ext(&selected.name))
            },
            ..Default::default()
        };
        ensure!(paper.normalize(), "Invalid wallpaper.");
        let mut index = None;
        if web {
            ensure!(
                files.iter().map(|f| f.size).sum::<u64>() <= MAX_WEB,
                "Web projects must be at most 256 MiB."
            );
            let assets: Assets = files
                .iter()
                .filter(|m| mime(&m.name).is_some())
                .map(|m| (m.name.clone(), m.hash.clone()))
                .collect();
            let json = serde_json::to_vec(&assets)?;
            ensure!(json.len() as u64 <= MAX_INDEX, "Web index too large.");
            let digest = receipt(&paper.entry, &json);
            if approval.is_empty() {
                return Err(Review(digest).into());
            }
            ensure!(
                approval == digest,
                "The project changed during review. Add it again."
            );
            paper.approval = digest;
            index = Some(json);
        } else {
            ensure!(
                approval.is_empty(),
                "The file changed during review. Add it again."
            );
        }

        // Only generated names reach disk. Never restore links, file modes,
        // platform metadata, scripts with shell associations, or extra media.
        let stage = self.0.join(format!(".pending-{}", paper.id));
        fs::create_dir(&stage)?;
        let result = (|| -> Result<()> {
            let mut written = HashSet::new();
            for member in &files {
                let leaf = if web {
                    if mime(&member.name).is_none() || !written.insert(&member.hash) {
                        continue;
                    }
                    format!("{}.asset", member.hash)
                } else if member.index == selected.index {
                    paper.entry.clone()
                } else {
                    continue;
                };
                let out = create_file(&stage.join(leaf))?;
                let hash = fingerprint(input.read(member.index)?, member.size, out)?;
                ensure!(hash == member.hash, "The source changed during import.");
            }
            if let Some(data) = index {
                create_file(&stage.join("assets.json"))?.write_all(&data)?;
            }
            fs::rename(&stage, self.0.join(&paper.id))?;
            Ok(())
        })();
        if let Err(e) = result {
            let _ = fs::remove_dir_all(stage);
            return Err(e);
        }
        self.register(&mut paper);
        if paper.locked || self.resolve(&paper.id, &paper.entry).is_none() {
            let _ = self.remove(&paper.id);
            bail!("Wallpaper verification failed.");
        }
        if paper.cosmo {
            paper.name = "Cosmo Media Player Pro (v1.02)".into()
        }
        Ok(paper)
    }
}

fn create_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    Ok(options.open(path)?)
}
enum Input {
    Single(File),
    Zip(ZipArchive<File>),
}
impl Input {
    fn read(&mut self, index: usize) -> Result<Box<dyn Read + '_>> {
        match self {
            Input::Single(f) => {
                f.rewind()?;
                Ok(Box::new(f))
            }
            Input::Zip(z) => Ok(Box::new(z.by_index(index)?)),
        }
    }
}
struct Member {
    index: usize,
    name: String,
    size: u64,
    hash: String,
}
impl Member {
    fn new(index: usize, name: String, size: u64) -> Self {
        Self {
            index,
            name,
            size,
            hash: String::new(),
        }
    }
}

// Bound the directory before asking the ZIP library to allocate its index.
// Compare both headers so name aliases and duplicate central records cannot
// disappear into the library's name-keyed collection.
fn check_directory(file: &mut File, size: u64) -> Result<usize> {
    fn short(b: &[u8], at: usize) -> usize {
        u16::from_le_bytes([b[at], b[at + 1]]) as usize
    }
    fn long(b: &[u8], at: usize) -> u64 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
    }
    let mut tail = vec![0; size.min(65535 + 22) as usize];
    file.seek(SeekFrom::End(-(tail.len() as i64)))?;
    file.read_exact(&mut tail)?;
    let end = tail
        .windows(4)
        .rposition(|b| b == b"PK\x05\x06")
        .context("Missing ZIP directory.")?;
    let footer = &tail[end..];
    ensure!(
        footer.len() >= 22 && footer.len() == 22 + short(footer, 20),
        "Invalid ZIP footer."
    );
    let count = short(footer, 10);
    let bytes = long(footer, 12);
    let offset = long(footer, 16);
    ensure!(
        (1..=MAX_ENTRIES).contains(&count) && bytes <= MAX_INDEX,
        "ZIP directory exceeds 4096 entries or 8 MiB."
    );
    ensure!(
        long(footer, 4) == 0
            && short(footer, 8) == count
            && offset + bytes == size - footer.len() as u64,
        "Use a single standard ZIP without ZIP64 or split volumes."
    );
    let mut directory = vec![0; bytes as usize];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut directory)?;
    let mut rest = &directory[..];
    let mut spans = Vec::with_capacity(count);
    for _ in 0..count {
        ensure!(
            rest.len() >= 46 && rest.starts_with(b"PK\x01\x02"),
            "Invalid ZIP record."
        );
        let len = short(rest, 28);
        let record = 46 + len + short(rest, 30) + short(rest, 32);
        let start = long(rest, 42);
        ensure!(
            len > 0
                && len <= 2048
                && record <= rest.len()
                && start + 30 <= offset
                && short(rest, 34) == 0,
            "Invalid ZIP entry."
        );
        ensure!(
            short(rest, 8) & !0x080e == 0
                && matches!(short(rest, 10), 0 | 8)
                && short(rest, 38) & 0x0400 == 0,
            "Encrypted or unsupported ZIP entry."
        );
        ensure!(
            long(rest, 20) <= MAX_TOTAL && long(rest, 24) <= MAX_TOTAL,
            "ZIP entry too large."
        );
        file.seek(SeekFrom::Start(start))?;
        let mut h = [0; 30];
        file.read_exact(&mut h)?;
        ensure!(
            h.starts_with(b"PK\x03\x04") && h[6..10] == rest[8..12] && short(&h, 26) == len,
            "Inconsistent ZIP headers."
        );
        if short(&h, 6) & 8 == 0 {
            ensure!(
                h[14..26] == rest[16..28],
                "Inconsistent ZIP sizes or checksum."
            );
        }
        let mut name = vec![0; len];
        file.read_exact(&mut name)?;
        ensure!(
            name == rest[46..46 + len] && !name.contains(&0),
            "Ambiguous ZIP name."
        );
        let finish = start + 30 + len as u64 + short(&h, 28) as u64 + long(rest, 20);
        ensure!(finish <= offset, "Truncated ZIP data.");
        spans.push((start, finish));
        rest = &rest[record..];
    }
    spans.sort_unstable();
    ensure!(
        rest.is_empty() && spans[0].0 == 0 && spans.windows(2).all(|w| w[0].1 <= w[1].0),
        "Overlapping or inconsistent ZIP records."
    );
    file.rewind()?;
    Ok(count)
}

fn check_entries(zip: &mut ZipArchive<File>) -> Result<Vec<Member>> {
    let mut left = MAX_TOTAL;
    let mut seen = HashSet::new();
    let mut parents = HashSet::new();
    let mut leaves = HashSet::new();
    let mut files = Vec::new();
    for i in 0..zip.len() {
        let item = zip.by_index(i)?;
        let raw = item.name().replace('\\', "/");
        let raw = raw.strip_prefix("./").unwrap_or(&raw);
        let name = raw.strip_suffix('/').unwrap_or(raw);
        let directory = item.is_dir();
        let mode = item.unix_mode().unwrap_or_default() & 0o170000;
        ensure!(
            !item.encrypted()
                && !item.is_symlink()
                && (mode == 0 || mode == if directory { 0o040000 } else { 0o100000 }),
            "ZIP links and special files are blocked."
        );
        ensure!(
            safe(name) && name.split('/').count() <= 32 && !name.contains('\u{fffd}'),
            "Unsafe ZIP path."
        );
        let key = name.to_lowercase();
        ensure!(seen.insert(key.clone()), "Duplicate ZIP path.");
        for (pos, _) in key.match_indices('/') {
            ensure!(!leaves.contains(&key[..pos]), "Conflicting ZIP paths.");
            parents.insert(key[..pos].to_owned());
        }
        let size = item.size();
        ensure!(
            size <= left
                && item.compressed_size() <= MAX_TOTAL
                && size <= MIB + item.compressed_size() * 250,
            "ZIP exceeds size or compression limits."
        );
        left -= size;
        if directory {
            ensure!(size == 0, "Invalid ZIP directory.");
            continue;
        }
        ensure!(!parents.contains(&key), "Conflicting ZIP paths.");
        leaves.insert(key);
        let leaf = name.rsplit('/').next().unwrap_or("");
        // Finder metadata never enters the project or the extraction pass.
        if leaf == ".DS_Store"
            || (name.starts_with("__MACOSX/")
                && leaf.starts_with("._")
                && (mime(leaf).is_some() || leaf == "._.DS_Store"))
        {
            continue;
        }
        ensure!(
            (mime(name).is_some() && ext(name) != "bin") || leaf.eq_ignore_ascii_case("readme.md"),
            "Blocked unsupported file in ZIP. Include only wallpaper assets."
        );
        ensure!(
            !text_asset(name) || size <= MAX_TEXT,
            "Text files must be 8 MiB or smaller."
        );
        files.push(Member::new(i, name.to_owned(), size));
    }
    Ok(files)
}

fn text_asset(name: &str) -> bool {
    matches!(
        ext(name).as_str(),
        "html"
            | "htm"
            | "css"
            | "js"
            | "mjs"
            | "json"
            | "txt"
            | "vert"
            | "frag"
            | "glsl"
            | "gltf"
            | "svg"
            | "md"
    )
}

fn inspect(
    name: &str,
    size: u64,
    mut input: impl Read,
) -> Result<(String, Option<serde_json::Value>)> {
    let mut data = Vec::new();
    let text = text_asset(name);
    ensure!(
        !text || size <= MAX_TEXT,
        "Text files must be 8 MiB or smaller."
    );
    let limit = if text { size } else { size.min(64) };
    input.by_ref().take(limit).read_to_end(&mut data)?;
    let b = &data[..];
    let hash = fingerprint(b.chain(input), size, io::sink())?;
    let mut manifest = None;
    let suffix = ext(name);
    if text {
        let s = std::str::from_utf8(b)
            .context("Web files must be UTF-8.")?
            .trim_start_matches('\u{feff}')
            .trim_start();
        const BLOCKED: &[&str] = &["MZ", "#!", "PK\x03\x04", "\x7fELF", "Rar!\x1a", "@echo off"];
        ensure!(
            !b.contains(&0) && !BLOCKED.iter().any(|prefix| s.starts_with(prefix)),
            "Blocked binary or launcher in a text file."
        );
        if matches!(suffix.as_str(), "html" | "htm" | "svg") {
            ensure!(s.starts_with('<'), "Expected an HTML or SVG document.");
        }
        if suffix == "json"
            && size <= 262144
            && matches!(
                name.rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
                "project.json" | "livelyinfo.json"
            )
        {
            manifest = serde_json::from_str(s).ok();
        }
    } else {
        let magic = match suffix.as_str() {
            "png" | "apng" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
            "jpg" | "jpeg" => b.starts_with(b"\xff\xd8\xff"),
            "gif" => b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a"),
            "webp" | "wav" => {
                b.starts_with(b"RIFF")
                    && b.get(8..12) == Some(if suffix == "wav" { b"WAVE" } else { b"WEBP" })
            }
            "webm" => b.starts_with(b"\x1aE\xdf\xa3"),
            "mp4" | "m4v" | "avif" => b.first() == Some(&0) && b.get(4..8) == Some(b"ftyp"),
            "ico" => b.starts_with(b"\x00\x00\x01\x00"),
            "woff" => b.starts_with(b"wOFF"),
            "woff2" => b.starts_with(b"wOF2"),
            "otf" => b.starts_with(b"OTTO"),
            "ttf" => b.starts_with(b"\x00\x01\x00\x00") || b.starts_with(b"true"),
            "ogg" => b.starts_with(b"OggS"),
            "mp3" => {
                b.starts_with(b"ID3")
                    || (b.first() == Some(&255) && b.get(1).is_some_and(|v| v & 0xe0 == 0xe0))
            }
            "glb" => b.starts_with(b"glTF"),
            _ => false,
        };
        ensure!(magic, "A wallpaper asset does not match its file type.");
    }
    Ok((hash, manifest))
}

fn choose(files: &[Member], mut manifests: Vec<(String, serde_json::Value)>) -> Result<&Member> {
    manifests.sort_by_key(|(name, _)| name.len());
    for (meta, info) in manifests {
        let prefix = meta
            .rsplit_once('/')
            .map_or("", |(dir, _)| &meta[..dir.len() + 1]);
        for key in ["file", "FileName", "filename"] {
            if let Some(value) = info[key].as_str() {
                let value = value.replace('\\', "/");
                let target = format!("{prefix}{}", value.strip_prefix("./").unwrap_or(&value));
                ensure!(
                    safe(&target) && !kind(&target).is_empty(),
                    "Unsafe or unsupported project entry."
                );
                if let Some(f) = files.iter().find(|f| f.name.eq_ignore_ascii_case(&target)) {
                    return Ok(f);
                }
            }
        }
    }
    if let Some(page) = files
        .iter()
        .filter(|f| kind(&f.name) == "web")
        .min_by_key(|f| {
            let file = f.name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
            (
                !matches!(file.as_str(), "index.html" | "index.htm"),
                f.name.len(),
            )
        })
    {
        return Ok(page);
    }
    let preview = regex::Regex::new(r"(?i)^(preview|thumbnail|thumb|cover|icon|screenshot)\d*$")?;
    files
        .iter()
        .filter(|f| {
            matches!(kind(&f.name), "video" | "image")
                && !preview.is_match(
                    Path::new(&f.name)
                        .file_stem()
                        .and_then(|x| x.to_str())
                        .unwrap_or(""),
                )
        })
        .max_by_key(|f| (kind(&f.name) == "video", f.size))
        .context("No playable HTML, movie or image in the ZIP.")
}
