use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const META_FILES: [&str; 2] = ["_order.txt", "_poradie.txt"];
const SKIP_DIRS: [&str; 2] = ["styles", "trash"];
const VALID_ANIMS: [&str; 16] = [
    "drift",
    "embers",
    "aurora",
    "rays",
    "horizon",
    "mist",
    "starfield",
    "waves",
    "dust",
    "halo",
    "rainfall",
    "fireflies",
    "vignette",
    "xmas-snow",
    "xmas-star",
    "xmas-candle",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default = "default_lines")]
    pub visible_lines: u8,
    #[serde(default = "default_speed")]
    pub speed: f64,
    #[serde(default = "default_align")]
    pub align: String,
    #[serde(default = "default_size")]
    pub size: f64,
}

fn default_lang() -> String {
    "en".to_string()
}
fn default_lines() -> u8 {
    7
}
fn default_speed() -> f64 {
    0.6
}
fn default_align() -> String {
    "center".to_string()
}
fn default_size() -> f64 {
    1.0
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            lang: default_lang(),
            visible_lines: default_lines(),
            speed: default_speed(),
            align: default_align(),
            size: default_size(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongStyle {
    #[serde(default = "default_anim")]
    pub anim: String,
    #[serde(default = "default_auto")]
    pub color: String,
    #[serde(default = "default_auto")]
    pub color2: String,
    #[serde(default = "default_bg_speed")]
    pub bg_speed: String,
}

fn default_anim() -> String {
    "drift".to_string()
}
fn default_auto() -> String {
    "auto".to_string()
}
fn default_bg_speed() -> String {
    "medium".to_string()
}

impl Default for SongStyle {
    fn default() -> Self {
        Self {
            anim: default_anim(),
            color: default_auto(),
            color2: default_auto(),
            bg_speed: default_bg_speed(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SongEntry {
    pub file: String,
    pub title: String,
    pub text: String,
    pub style: SongStyle,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkspacePayload {
    pub settings: AppSettings,
    pub presets: BTreeMap<String, SongStyle>,
    pub songs: Vec<SongEntry>,
    pub trash: Vec<SongEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveSongResult {
    pub file: String,
    pub style: SongStyle,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSongResult {
    pub ok: bool,
    pub trash_file: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreTrashResult {
    pub ok: bool,
    pub file: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub index: usize,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub is_current: bool,
}

struct WorkspacePaths {
    songs_dir: PathBuf,
    styles_dir: PathBuf,
    trash_dir: PathBuf,
    trash_styles_dir: PathBuf,
    settings_file: PathBuf,
    presets_file: PathBuf,
    order_file: PathBuf,
}

fn is_dir_writable(dir: &Path) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".tol_write_probe");
    if fs::write(&probe, b"").is_ok() {
        let _ = fs::remove_file(&probe);
        true
    } else {
        false
    }
}

fn resolve_workspace_root(app: &AppHandle) -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.clone());
        if let Some(parent) = cwd.parent() {
            candidates.push(parent.to_path_buf());
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let exe_str = exe_dir.to_string_lossy();
            if !exe_str.contains(".app/Contents/MacOS") {
                candidates.push(exe_dir.to_path_buf());
            }
        }
    }
    for cand in &candidates {
        if cand.join("songs").is_dir() && is_dir_writable(cand) {
            return cand.clone();
        }
    }
    if let Ok(app_data) = app.path().app_data_dir() {
        if is_dir_writable(&app_data) {
            return app_data;
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn workspace_paths(app: &AppHandle) -> Result<WorkspacePaths, String> {
    let root = resolve_workspace_root(app);
    let songs_dir = root.join("songs");
    let styles_dir = songs_dir.join("styles");
    let trash_dir = songs_dir.join("trash");
    let trash_styles_dir = trash_dir.join("styles");
    let settings_dir = root.join("settings");
    fs::create_dir_all(&styles_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&trash_styles_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&settings_dir).map_err(|e| e.to_string())?;

    Ok(WorkspacePaths {
        settings_file: settings_dir.join("settings.json"),
        presets_file: settings_dir.join("presets.json"),
        order_file: songs_dir.join("_order.txt"),
        songs_dir,
        styles_dir,
        trash_dir,
        trash_styles_dir,
    })
}

fn safe_title(t: &str) -> String {
    let replaced: String = t
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) < 0x20 {
                ' '
            } else {
                c
            }
        })
        .collect();
    let collapsed = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_end_matches(|c| c == '.' || c == ' ');
    if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

fn is_meta_file(name: &str) -> bool {
    let low = name.to_lowercase();
    META_FILES.iter().any(|m| *m == low)
}

fn has_txt_ext(name: &str) -> bool {
    name.to_lowercase().ends_with(".txt")
}

fn normalize_rel_param(raw: &str) -> Option<String> {
    let clean = raw.replace('\\', "/");
    let trimmed = clean.trim_start_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for seg in trimmed.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return None;
        }
        parts.push(seg);
    }
    let norm = parts.join("/");
    let base = parts.last().copied()?;
    if !has_txt_ext(base) || is_meta_file(base) {
        return None;
    }
    Some(norm)
}

fn style_path_for(styles_dir: &Path, rel_txt: &str) -> PathBuf {
    let norm = rel_txt.replace('\\', "/");
    let stem = if norm.to_lowercase().ends_with(".txt") {
        &norm[..norm.len() - 4]
    } else {
        &norm
    };
    let json_rel = format!("{stem}.json");
    let mut out = styles_dir.to_path_buf();
    for part in json_rel.split('/') {
        if !part.is_empty() {
            out.push(part);
        }
    }
    out
}

fn txt_path_for(root_dir: &Path, rel_txt: &str) -> PathBuf {
    let mut out = root_dir.to_path_buf();
    for part in rel_txt.replace('\\', "/").split('/') {
        if !part.is_empty() {
            out.push(part);
        }
    }
    out
}

fn hsl_to_hex(h: f64) -> String {
    let s = 0.65_f64;
    let l = 0.48_f64;
    let f = |n: f64| -> u8 {
        let k = (n + h / 30.0) % 12.0;
        let a = s * l.min(1.0 - l);
        let val = l - a * (-1.0_f64).max((k - 3.0).min(9.0 - k).min(1.0));
        (val * 255.0).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(0.0), f(8.0), f(4.0))
}

fn parse_hex_color(raw: &str) -> Option<String> {
    let c = raw.trim().to_lowercase();
    if c == "auto" {
        return Some("auto".to_string());
    }
    let hex = c.strip_prefix('#')?;
    if hex.len() == 6 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Some(format!("#{hex}"));
    }
    if hex.len() == 3 && hex.chars().all(|ch| ch.is_ascii_hexdigit()) {
        let mut out = String::from("#");
        for ch in hex.chars() {
            out.push(ch);
            out.push(ch);
        }
        return Some(out);
    }
    None
}

fn normalize_style_value(raw: &Value) -> SongStyle {
    let obj = raw.as_object();
    let anim = obj
        .and_then(|m| m.get("anim"))
        .and_then(|v| v.as_str())
        .filter(|a| VALID_ANIMS.contains(a))
        .unwrap_or("drift")
        .to_string();

    let color = match obj.and_then(|m| m.get("color")).and_then(|v| v.as_str()) {
        Some(s) => parse_hex_color(s).unwrap_or_else(|| "auto".to_string()),
        None => match obj.and_then(|m| m.get("hue")) {
            Some(v) if !v.is_null() && v.as_str() != Some("auto") => {
                let h = v.as_f64().unwrap_or(0.0).clamp(0.0, 359.0);
                hsl_to_hex(h)
            }
            _ => "auto".to_string(),
        },
    };

    let color2 = match obj.and_then(|m| m.get("color2")).and_then(|v| v.as_str()) {
        Some(s) => parse_hex_color(s).unwrap_or_else(|| "auto".to_string()),
        None if color != "auto" => color.clone(),
        None => "auto".to_string(),
    };

    let bg_speed = obj
        .and_then(|m| m.get("bgSpeed"))
        .and_then(|v| v.as_str())
        .filter(|s| matches!(*s, "slow" | "medium" | "fast"))
        .unwrap_or("medium")
        .to_string();

    SongStyle {
        anim,
        color,
        color2,
        bg_speed,
    }
}

fn normalize_settings(raw: AppSettings) -> AppSettings {
    let lang = if matches!(raw.lang.as_str(), "en" | "sk" | "uk") {
        raw.lang
    } else {
        "en".to_string()
    };
    let visible_lines = if matches!(raw.visible_lines, 1 | 3 | 5 | 7 | 9) {
        raw.visible_lines
    } else {
        7
    };
    let speed = if raw.speed.is_finite() && raw.speed > 0.0 {
        raw.speed.clamp(0.2, 2.0)
    } else {
        0.6
    };
    let align = if raw.align == "left" {
        "left".to_string()
    } else {
        "center".to_string()
    };
    let size = if raw.size.is_finite() && raw.size > 0.0 {
        raw.size.clamp(0.5, 3.0)
    } else {
        1.0
    };
    AppSettings {
        lang,
        visible_lines,
        speed,
        align,
        size,
    }
}

fn default_presets() -> BTreeMap<String, SongStyle> {
    let defs = [
        ("1", "drift", "#3f5578", "#25395b", "medium"),
        ("2", "embers", "#c46a34", "#5f2516", "medium"),
        ("3", "aurora", "#2b8a78", "#284a7e", "medium"),
        ("4", "waves", "#3b6ea5", "#1f365c", "medium"),
        ("5", "rays", "#9c7840", "#332920", "slow"),
        ("6", "horizon", "#b45a3e", "#2c3556", "slow"),
        ("7", "starfield", "#2a3d66", "#12182b", "slow"),
        ("8", "xmas-candle", "#c97a32", "#5a2818", "medium"),
        ("9", "xmas-snow", "#4d7399", "#1d2f4a", "medium"),
    ];
    let mut map = BTreeMap::new();
    for (k, anim, c1, c2, spd) in defs {
        map.insert(
            k.to_string(),
            SongStyle {
                anim: anim.to_string(),
                color: c1.to_string(),
                color2: c2.to_string(),
                bg_speed: spd.to_string(),
            },
        );
    }
    map
}

fn normalize_presets_value(raw: &Value) -> BTreeMap<String, SongStyle> {
    let defs = default_presets();
    let obj = raw.as_object();
    let mut out = BTreeMap::new();
    for i in 1..=9 {
        let k = i.to_string();
        let st = obj
            .and_then(|m| m.get(&k))
            .map(normalize_style_value)
            .unwrap_or_else(|| defs[&k].clone());
        out.insert(k, st);
    }
    out
}

fn read_settings_from(file: &Path) -> AppSettings {
    if let Ok(raw) = fs::read_to_string(file) {
        if let Ok(parsed) = serde_json::from_str::<AppSettings>(&raw) {
            return normalize_settings(parsed);
        }
    }
    let def = AppSettings::default();
    if let Ok(json) = serde_json::to_string_pretty(&def) {
        let _ = fs::write(file, format!("{json}\n"));
    }
    def
}

fn read_presets_from(file: &Path) -> BTreeMap<String, SongStyle> {
    if let Ok(raw) = fs::read_to_string(file) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            return normalize_presets_value(&val);
        }
    }
    let def = default_presets();
    if let Ok(json) = serde_json::to_string_pretty(&def) {
        let _ = fs::write(file, format!("{json}\n"));
    }
    def
}

fn list_txt_files_rec(root_dir: &Path, cur_dir: &Path, rel_prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(cur_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let full = entry.path();
        let rel = if rel_prefix.is_empty() {
            name.clone()
        } else {
            format!("{rel_prefix}/{name}")
        };
        let Ok(meta) = fs::metadata(&full) else {
            continue;
        };
        if meta.is_dir() {
            if rel_prefix.is_empty() && SKIP_DIRS.contains(&name.to_lowercase().as_str()) {
                continue;
            }
            list_txt_files_rec(root_dir, &full, &rel, out);
        } else if meta.is_file() && has_txt_ext(&name) && !is_meta_file(&name) {
            out.push(rel);
        }
    }
}

fn resolve_safe_disk_name(dir: &Path, raw_name: &str) -> Option<String> {
    let norm = normalize_rel_param(raw_name)?;
    let mut all = Vec::new();
    list_txt_files_rec(dir, dir, "", &mut all);
    if let Some(exact) = all.iter().find(|f| **f == norm) {
        return Some(exact.clone());
    }
    let low = norm.to_lowercase();
    all.into_iter().find(|f| f.to_lowercase() == low)
}

fn unique_file_name(dir: &Path, desired_name: &str, ignore_name: Option<&str>) -> String {
    let existing: Vec<String> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            if has_txt_ext(&n) && !is_meta_file(&n) {
                Some(n)
            } else {
                None
            }
        })
        .collect();

    let clean = desired_name.replace('\\', "/");
    let fname = clean.rsplit('/').next().unwrap_or("Untitled.txt");
    let base = if fname.to_lowercase().ends_with(".txt") {
        &fname[..fname.len() - 4]
    } else {
        fname
    };
    let ignore_low = ignore_name
        .map(|s| s.replace('\\', "/"))
        .and_then(|s| s.rsplit('/').next().map(|b| b.to_lowercase()));

    let mut candidate = format!("{base}.txt");
    let mut n = 2_u32;
    loop {
        let cand_low = candidate.to_lowercase();
        let conflict = existing.iter().any(|f| {
            let f_low = f.to_lowercase();
            f_low == cand_low && ignore_low.as_ref().map_or(true, |ig| *ig != f_low)
        });
        if !conflict {
            return candidate;
        }
        candidate = format!("{base} {n}.txt");
        n += 1;
    }
}

fn cmp_natural(a: &str, b: &str) -> std::cmp::Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek(), ib.peek()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(&ca), Some(&cb)) if ca.is_ascii_digit() && cb.is_ascii_digit() => {
                let mut na = String::new();
                while let Some(&c) = ia.peek() {
                    if c.is_ascii_digit() {
                        na.push(c);
                        ia.next();
                    } else {
                        break;
                    }
                }
                let mut nb = String::new();
                while let Some(&c) = ib.peek() {
                    if c.is_ascii_digit() {
                        nb.push(c);
                        ib.next();
                    } else {
                        break;
                    }
                }
                let va = na.trim_start_matches('0');
                let vb = nb.trim_start_matches('0');
                let ord = va.len().cmp(&vb.len()).then_with(|| va.cmp(vb));
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
            }
            (Some(&ca), Some(&cb)) => {
                let la = ca.to_lowercase().to_string();
                let lb = cb.to_lowercase().to_string();
                let ord = la.cmp(&lb);
                if ord != std::cmp::Ordering::Equal {
                    return ord;
                }
                ia.next();
                ib.next();
            }
        }
    }
}

fn read_song_list(dir: &Path, styles_dir: &Path) -> Vec<SongEntry> {
    let mut files = Vec::new();
    list_txt_files_rec(dir, dir, "", &mut files);
    let mut list = Vec::new();
    for rel in files {
        let full = txt_path_for(dir, &rel);
        let Ok(raw_text) = fs::read_to_string(&full) else {
            continue;
        };
        let text = raw_text.trim_start_matches('\u{FEFF}').to_string();
        let style = fs::read_to_string(style_path_for(styles_dir, &rel))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .map(|v| normalize_style_value(&v))
            .unwrap_or_default();
        let base = rel.rsplit('/').next().unwrap_or(&rel);
        let title = if base.len() >= 4 && base.to_lowercase().ends_with(".txt") {
            base[..base.len() - 4].to_string()
        } else {
            base.to_string()
        };
        list.push(SongEntry {
            file: rel,
            title,
            text,
            style,
        });
    }
    list
}

fn remove_from_order(order_file: &Path, file_name: &str) {
    let Ok(raw) = fs::read_to_string(order_file) else {
        return;
    };
    let low = file_name.to_lowercase();
    let lines: Vec<&str> = raw
        .lines()
        .filter(|l| !l.is_empty() && l.to_lowercase() != low)
        .collect();
    let out = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    let _ = fs::write(order_file, out);
}

#[tauri::command]
fn get_workspace_dir(app: AppHandle) -> Result<String, String> {
    let paths = workspace_paths(&app)?;
    Ok(paths.songs_dir.to_string_lossy().to_string())
}

#[tauri::command]
fn load_workspace(app: AppHandle) -> Result<WorkspacePayload, String> {
    let paths = workspace_paths(&app)?;
    let settings = read_settings_from(&paths.settings_file);
    let presets = read_presets_from(&paths.presets_file);

    let order: Vec<String> = fs::read_to_string(&paths.order_file)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();

    let mut songs = read_song_list(&paths.songs_dir, &paths.styles_dir);
    songs.sort_by(|a, b| {
        let ra = order.iter().position(|x| x == &a.file);
        let rb = order.iter().position(|x| x == &b.file);
        match (ra, rb) {
            (Some(ia), Some(ib)) => ia.cmp(&ib),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => cmp_natural(&a.title, &b.title),
        }
    });

    let mut trash = read_song_list(&paths.trash_dir, &paths.trash_styles_dir);
    trash.sort_by(|a, b| cmp_natural(&a.title, &b.title));

    Ok(WorkspacePayload {
        settings,
        presets,
        songs,
        trash,
    })
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    let paths = workspace_paths(&app)?;
    let clean = normalize_settings(settings);
    let json = serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())?;
    fs::write(&paths.settings_file, format!("{json}\n")).map_err(|e| e.to_string())?;
    Ok(clean)
}

#[tauri::command]
fn save_presets(
    app: AppHandle,
    presets: Value,
) -> Result<BTreeMap<String, SongStyle>, String> {
    let paths = workspace_paths(&app)?;
    let clean = normalize_presets_value(&presets);
    let json = serde_json::to_string_pretty(&clean).map_err(|e| e.to_string())?;
    fs::write(&paths.presets_file, format!("{json}\n")).map_err(|e| e.to_string())?;
    Ok(clean)
}

#[tauri::command]
fn save_song(
    app: AppHandle,
    title: String,
    text: String,
    prev_file: Option<String>,
    style: Value,
) -> Result<SaveSongResult, String> {
    let paths = workspace_paths(&app)?;
    let prev_disk = prev_file
        .as_deref()
        .and_then(|pf| resolve_safe_disk_name(&paths.songs_dir, pf));

    let sub_rel = prev_disk
        .as_deref()
        .and_then(|p| p.rsplit_once('/').map(|(d, _)| d))
        .unwrap_or("");
    let target_txt_dir = if sub_rel.is_empty() {
        paths.songs_dir.clone()
    } else {
        txt_path_for(&paths.songs_dir, sub_rel)
    };

    let base = safe_title(&title);
    let local_name = unique_file_name(&target_txt_dir, &format!("{base}.txt"), prev_disk.as_deref());
    let file = if sub_rel.is_empty() {
        local_name
    } else {
        format!("{sub_rel}/{local_name}")
    };

    let dst_txt = txt_path_for(&paths.songs_dir, &file);
    let dst_style = style_path_for(&paths.styles_dir, &file);
    if let Some(p) = dst_txt.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    if let Some(p) = dst_style.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }

    if let Some(ref prev) = prev_disk {
        if prev != &file {
            let _ = fs::rename(txt_path_for(&paths.songs_dir, prev), &dst_txt);
            let _ = fs::rename(style_path_for(&paths.styles_dir, prev), &dst_style);
        }
    }

    fs::write(&dst_txt, text).map_err(|e| e.to_string())?;
    let clean_style = normalize_style_value(&style);
    let style_json = serde_json::to_string_pretty(&clean_style).map_err(|e| e.to_string())?;
    fs::write(&dst_style, format!("{style_json}\n")).map_err(|e| e.to_string())?;

    Ok(SaveSongResult {
        file,
        style: clean_style,
    })
}

#[tauri::command]
fn delete_song(app: AppHandle, file: String) -> Result<DeleteSongResult, String> {
    let paths = workspace_paths(&app)?;
    let Some(disk_file) = resolve_safe_disk_name(&paths.songs_dir, &file) else {
        return Ok(DeleteSongResult {
            ok: true,
            trash_file: None,
        });
    };
    let src_txt = txt_path_for(&paths.songs_dir, &disk_file);
    let src_style = style_path_for(&paths.styles_dir, &disk_file);
    let base_name = disk_file.rsplit('/').next().unwrap_or(&disk_file);
    let trash_file = unique_file_name(&paths.trash_dir, base_name, None);
    let dst_txt = paths.trash_dir.join(&trash_file);
    let dst_style = style_path_for(&paths.trash_styles_dir, &trash_file);

    fs::rename(&src_txt, &dst_txt).map_err(|e| e.to_string())?;
    let _ = fs::rename(&src_style, &dst_style);
    remove_from_order(&paths.order_file, &disk_file);

    Ok(DeleteSongResult {
        ok: true,
        trash_file: Some(trash_file),
    })
}

#[tauri::command]
fn restore_trash(app: AppHandle, file: String) -> Result<RestoreTrashResult, String> {
    let paths = workspace_paths(&app)?;
    let disk_file = resolve_safe_disk_name(&paths.trash_dir, &file)
        .ok_or_else(|| "Trash file not found".to_string())?;
    let src_txt = txt_path_for(&paths.trash_dir, &disk_file);
    let src_style = style_path_for(&paths.trash_styles_dir, &disk_file);
    let base_name = disk_file.rsplit('/').next().unwrap_or(&disk_file);
    let restored_file = unique_file_name(&paths.songs_dir, base_name, None);

    fs::rename(&src_txt, paths.songs_dir.join(&restored_file)).map_err(|e| e.to_string())?;
    let _ = fs::rename(&src_style, style_path_for(&paths.styles_dir, &restored_file));

    Ok(RestoreTrashResult {
        ok: true,
        file: restored_file,
    })
}

#[tauri::command]
fn delete_trash_item(app: AppHandle, file: String) -> Result<bool, String> {
    let paths = workspace_paths(&app)?;
    if let Some(disk_file) = resolve_safe_disk_name(&paths.trash_dir, &file) {
        let _ = fs::remove_file(txt_path_for(&paths.trash_dir, &disk_file));
        let _ = fs::remove_file(style_path_for(&paths.trash_styles_dir, &disk_file));
    }
    Ok(true)
}

#[tauri::command]
fn empty_trash(app: AppHandle) -> Result<bool, String> {
    let paths = workspace_paths(&app)?;
    if let Ok(entries) = fs::read_dir(&paths.trash_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if has_txt_ext(&name) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    if let Ok(entries) = fs::read_dir(&paths.trash_styles_dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".json") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    Ok(true)
}

#[tauri::command]
fn save_order(app: AppHandle, order: Vec<String>) -> Result<bool, String> {
    let paths = workspace_paths(&app)?;
    let mut seen = HashSet::new();
    let mut list = Vec::new();
    for item in order {
        if let Some(norm) = normalize_rel_param(&item) {
            if seen.insert(norm.to_lowercase()) {
                list.push(norm);
            }
        }
    }
    let out = if list.is_empty() {
        String::new()
    } else {
        format!("{}\n", list.join("\n"))
    };
    fs::write(&paths.order_file, out).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
fn get_monitors(window: tauri::WebviewWindow) -> Result<Vec<MonitorInfo>, String> {
    let current = window.current_monitor().ok().flatten();
    let cur_pos = current.as_ref().map(|m| (m.position().x, m.position().y));
    let monitors = window.available_monitors().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (idx, m) in monitors.into_iter().enumerate() {
        let scale = m.scale_factor().max(1.0);
        let pos = m.position();
        let size = m.size();
        let is_cur = cur_pos.map_or(false, |(cx, cy)| cx == pos.x && cy == pos.y);
        let name = m
            .name()
            .cloned()
            .unwrap_or_else(|| format!("Screen {}", idx + 1));
        out.push(MonitorInfo {
            index: idx,
            name,
            x: pos.x as f64 / scale,
            y: pos.y as f64 / scale,
            width: size.width as f64 / scale,
            height: size.height as f64 / scale,
            is_current: is_cur,
        });
    }
    Ok(out)
}

#[tauri::command]
async fn open_output_window(
    app: AppHandle,
    window: tauri::WebviewWindow,
    monitor_index: Option<usize>,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
) -> Result<bool, String> {
    let target_monitor = monitor_index.and_then(|idx| {
        window
            .available_monitors()
            .ok()
            .and_then(|list| list.into_iter().nth(idx))
    });

    if let Some(win) = app.get_webview_window("output") {
        if let Some(m) = target_monitor {
            let _ = win.set_position(tauri::Position::Physical(*m.position()));
            let _ = win.set_size(tauri::Size::Physical(*m.size()));
        } else {
            if let (Some(px), Some(py)) = (x, y) {
                let _ = win.set_position(tauri::LogicalPosition::new(px, py));
            }
            if let (Some(w), Some(h)) = (width, height) {
                let _ = win.set_size(tauri::LogicalSize::new(w, h));
            }
        }
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(true);
    }

    let builder = WebviewWindowBuilder::new(
        &app,
        "output",
        WebviewUrl::App("index.html".into()),
    )
    .title("TimeOutLyrics — Output")
    .initialization_script("window.__TOL_OUTPUT__ = true;")
    .inner_size(width.unwrap_or(1280.0), height.unwrap_or(720.0))
    .visible(true)
    .focused(true);

    let win = builder.build().map_err(|e| e.to_string())?;
    if let Some(m) = target_monitor {
        let _ = win.set_position(tauri::Position::Physical(*m.position()));
        let _ = win.set_size(tauri::Size::Physical(*m.size()));
    } else {
        if let (Some(px), Some(py)) = (x, y) {
            let _ = win.set_position(tauri::LogicalPosition::new(px, py));
        }
        if let (Some(w), Some(h)) = (width, height) {
            let _ = win.set_size(tauri::LogicalSize::new(w, h));
        }
    }
    Ok(true)
}

#[tauri::command]
fn close_output_window(app: AppHandle) -> Result<bool, String> {
    if let Some(win) = app.get_webview_window("output") {
        win.close().map_err(|e| e.to_string())?;
    }
    Ok(true)
}

#[tauri::command]
fn is_output_open(app: AppHandle) -> bool {
    app.get_webview_window("output").is_some()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_workspace_dir,
            load_workspace,
            save_settings,
            save_presets,
            save_song,
            delete_song,
            restore_trash,
            delete_trash_item,
            empty_trash,
            save_order,
            get_monitors,
            open_output_window,
            close_output_window,
            is_output_open,
        ])
        .run(tauri::generate_context!())
        .expect("error while running TimeOutLyrics");
}
