use egui::{
    self, Color32, ColorImage, CornerRadius, Pos2, Rect, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

const UPLOAD_PORT: u16 = 8765;
const THEMES_ROOT: &str = "/mnt/mmc/MUOS/theme";
const LIVE_THEME_NAME: &str = "LiveWall";
const BASE_SOURCE_THEME: &str = "MustardOS";
const VIDEO_EXTS: &[&str] = &["mp4", "webm", "mov", "mkv", "m4v"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab { Wallpapers, Appearance, Free, Workshop, Downloads }
#[derive(Clone, Copy, PartialEq, Eq)] enum LocalSort { Name, Newest, Size }
#[derive(Clone, Copy, PartialEq, Eq)] enum WsSortLocal { Steam, Smallest, Largest, Name }

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum FontScale { Small, Normal, Large }
impl FontScale {
    const ALL: &'static [FontScale] = &[FontScale::Small, FontScale::Normal, FontScale::Large];
    fn label(self) -> &'static str { match self { FontScale::Small => "Small", FontScale::Normal => "Normal", FontScale::Large => "Large" } }
    fn list_sz(self) -> u8 { match self { FontScale::Small => 16, FontScale::Normal => 19, FontScale::Large => 22 } }
    fn panel_sz(self) -> u8 { match self { FontScale::Small => 17, FontScale::Normal => 20, FontScale::Large => 24 } }
    fn bar_sz(self) -> u8 { match self { FontScale::Small => 16, FontScale::Normal => 18, FontScale::Large => 21 } }
    fn pill_h(self) -> u8 { match self { FontScale::Small => 36, FontScale::Normal => 42, FontScale::Large => 48 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum LabelStyle { Off, Fit, Wide }
impl LabelStyle {
    const ALL: &'static [LabelStyle] = &[LabelStyle::Off, LabelStyle::Fit, LabelStyle::Wide];
    fn label(self) -> &'static str { match self { LabelStyle::Off => "Off", LabelStyle::Fit => "Compact", LabelStyle::Wide => "Wide" } }
    fn width(self) -> u16 { match self { LabelStyle::Off => 0, LabelStyle::Fit => 260, LabelStyle::Wide => 360 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum IconTint { White, MatchTone }
impl IconTint {
    const ALL: &'static [IconTint] = &[IconTint::White, IconTint::MatchTone];
    fn label(self) -> &'static str { match self { IconTint::White => "White", IconTint::MatchTone => "Match tone" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum FitMode { Cover, Fit, Stretch }
impl FitMode {
    fn label(self) -> &'static str { match self { FitMode::Cover => "Cover", FitMode::Fit => "Fit", FitMode::Stretch => "Stretch" } }
    fn id(self) -> &'static str { match self { FitMode::Cover => "cover", FitMode::Fit => "fit", FitMode::Stretch => "stretch" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ShadeLevel { Off, Subtle, Medium, Strong }
impl ShadeLevel {
    fn label(self) -> &'static str { match self { ShadeLevel::Off => "Off", ShadeLevel::Subtle => "Light", ShadeLevel::Medium => "Medium", ShadeLevel::Strong => "Dark" } }
    fn alpha(self) -> f32 { match self { ShadeLevel::Off => 0.0, ShadeLevel::Subtle => 0.25, ShadeLevel::Medium => 0.45, ShadeLevel::Strong => 0.65 } }
    fn id(self) -> &'static str { match self { ShadeLevel::Off => "0", ShadeLevel::Subtle => "25", ShadeLevel::Medium => "45", ShadeLevel::Strong => "65" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Quality { Compact, Balanced, High }
impl Quality {
    fn label(self) -> &'static str { match self { Quality::Compact => "Compact", Quality::Balanced => "Balanced", Quality::High => "High" } }
    fn crf(self) -> &'static str { match self { Quality::Compact => "22", Quality::Balanced => "17", Quality::High => "14" } }
    fn mpeg4_q(self) -> &'static str { match self { Quality::Compact => "3", Quality::Balanced => "1", Quality::High => "1" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum HomeLayout { BottomDock, Compact4x2, SideRail, MinimalList }
impl HomeLayout {
    const ALL: &'static [HomeLayout] = &[HomeLayout::BottomDock, HomeLayout::Compact4x2, HomeLayout::SideRail, HomeLayout::MinimalList];
    fn label(self) -> &'static str { match self { HomeLayout::BottomDock => "Dock", HomeLayout::Compact4x2 => "4x2", HomeLayout::SideRail => "Rail", HomeLayout::MinimalList => "List" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum GamesLayout { Grid3x2, Grid4x2, List }
impl GamesLayout {
    const ALL: &'static [GamesLayout] = &[GamesLayout::Grid3x2, GamesLayout::Grid4x2, GamesLayout::List];
    fn label(self) -> &'static str { match self { GamesLayout::Grid3x2 => "3x2", GamesLayout::Grid4x2 => "4x2", GamesLayout::List => "List" } }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum PalettePreset { Auto, Neutral, Ice, Sage, Amber, Rose, Violet }
impl PalettePreset {
    const ALL: &'static [PalettePreset] = &[PalettePreset::Auto, PalettePreset::Neutral, PalettePreset::Ice, PalettePreset::Sage, PalettePreset::Amber, PalettePreset::Rose, PalettePreset::Violet];
    fn label(self) -> &'static str { match self { PalettePreset::Auto => "Auto", PalettePreset::Neutral => "Mono", PalettePreset::Ice => "Ice", PalettePreset::Sage => "Sage", PalettePreset::Amber => "Warm", PalettePreset::Rose => "Rose", PalettePreset::Violet => "Plum" } }
}

#[derive(Clone, Copy)]
struct ThemePalette { base: [u8; 3], focus: [u8; 3], border: [u8; 3], text: [u8; 3], muted_border: [u8; 3] }
impl ThemePalette {
    fn neutral() -> Self { Self { base: [22, 21, 19], focus: [52, 50, 46], border: [232, 228, 220], text: [242, 239, 233], muted_border: [185, 180, 172] } }
    fn from_preset(p: PalettePreset, auto: ThemePalette) -> Self {
        match p {
            PalettePreset::Auto => auto,
            PalettePreset::Neutral => Self::neutral(),
            PalettePreset::Ice => Self { base: [16, 22, 28], focus: [38, 52, 68], border: [204, 220, 236], text: [240, 244, 248], muted_border: [162, 180, 198] },
            PalettePreset::Sage => Self { base: [18, 22, 19], focus: [42, 52, 45], border: [208, 222, 212], text: [238, 242, 239], muted_border: [172, 188, 177] },
            PalettePreset::Amber => Self { base: [26, 21, 15], focus: [62, 49, 34], border: [234, 212, 178], text: [246, 241, 232], muted_border: [198, 182, 158] },
            PalettePreset::Rose => Self { base: [26, 19, 21], focus: [62, 43, 48], border: [232, 202, 210], text: [246, 240, 242], muted_border: [198, 176, 182] },
            PalettePreset::Violet => Self { base: [21, 19, 26], focus: [50, 44, 62], border: [214, 206, 230], text: [242, 240, 246], muted_border: [182, 176, 196] },
        }
    }
    fn base_c32(self, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(self.base[0], self.base[1], self.base[2], a) }
    fn focus_c32(self, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(self.focus[0], self.focus[1], self.focus[2], a) }
    fn border_c32(self, a: u8) -> Color32 { Color32::from_rgba_unmultiplied(self.border[0], self.border[1], self.border[2], a) }
}

// Pure ink & paper UI palette (warm paper light / warm charcoal dark)
#[derive(Clone, Copy)]
struct UiSkin {
    bg: Color32,
    surface: Color32,
    rule: Color32,
    ink: Color32,
    muted: Color32,
    sel_bg: Color32,
    sel_fg: Color32,
    warn: Color32,
    dim: Color32,
}
impl UiSkin {
    fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(24, 23, 21),
            surface: Color32::from_rgb(35, 34, 31),
            rule: Color32::from_rgb(56, 54, 49),
            ink: Color32::from_rgb(239, 236, 230),
            muted: Color32::from_rgb(154, 149, 140),
            sel_bg: Color32::from_rgb(239, 236, 230),
            sel_fg: Color32::from_rgb(22, 21, 19),
            warn: Color32::from_rgb(220, 106, 90),
            dim: Color32::from_rgb(112, 108, 100),
        }
    }
}
fn hex_rgb(c: [u8; 3]) -> String { format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [u8; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s; let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs()); let m = l - c / 2.0;
    let (r, g, b) = if h < 60.0 { (c, x, 0.0) } else if h < 120.0 { (x, c, 0.0) } else if h < 180.0 { (0.0, c, x) }
        else if h < 240.0 { (0.0, x, c) } else if h < 300.0 { (x, 0.0, c) } else { (c, 0.0, x) };
    [((r + m) * 255.0).clamp(0.0, 255.0) as u8, ((g + m) * 255.0).clamp(0.0, 255.0) as u8, ((b + m) * 255.0).clamp(0.0, 255.0) as u8]
}
fn compute_auto_palette(img: &ColorImage) -> ThemePalette {
    let (mut ss, mut sc, mut ws) = (0.0_f64, 0.0_f64, 0.0_f64);
    for px in img.pixels.iter().step_by((img.pixels.len() / 2000).max(1)) {
        let (r, g, b) = (px.r() as f32 / 255.0, px.g() as f32 / 255.0, px.b() as f32 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b)); let d = mx - mn; let l = (mx + mn) * 0.5;
        if d < 0.08 || l < 0.10 || l > 0.90 { continue; }
        let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(0.001);
        let mut h = if (mx - r).abs() < 0.0001 { 60.0 * (((g - b) / d) % 6.0) } else if (mx - g).abs() < 0.0001 { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
        if h < 0.0 { h += 360.0; }
        let w = (s * (1.0 - (l - 0.5).abs() * 1.4)).max(0.0) as f64;
        let rad = (h as f64).to_radians(); ss += rad.sin() * w; sc += rad.cos() * w; ws += w;
    }
    if ws < 1.0 { return ThemePalette::neutral(); }
    let mut hue = ss.atan2(sc).to_degrees() as f32; if hue < 0.0 { hue += 360.0; }
    ThemePalette { base: hsl_to_rgb(hue, 0.18, 0.08), focus: hsl_to_rgb(hue, 0.24, 0.20), border: hsl_to_rgb(hue, 0.28, 0.82), text: hsl_to_rgb(hue, 0.08, 0.94), muted_border: hsl_to_rgb(hue, 0.14, 0.72) }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct AppSettings {
    fit: FitMode, crop_pos: f32, per_video_crop: HashMap<String, f32>, brightness: f32, speed: f32, shade: ShadeLevel, start_sec: u32, length_sec: u32, quality: Quality,
    target_bg: bool, target_screensaver: bool, home_layout: HomeLayout, games_layout: GamesLayout,
    palette: PalettePreset, card_alpha: u8, corner_radius: u8, show_home_label: bool, show_status_bar: bool,
    show_grid_text: bool, ui_dark: bool, font_scale: FontScale, label_style: LabelStyle, border_width: u8, show_footer: bool, icon_tint: IconTint,
}
impl Default for AppSettings {
    fn default() -> Self {
        Self {
            fit: FitMode::Cover, crop_pos: 0.5, per_video_crop: HashMap::new(), brightness: 1.0, speed: 1.0, shade: ShadeLevel::Off, start_sec: 0, length_sec: 0, quality: Quality::Balanced,
            target_bg: true, target_screensaver: true, home_layout: HomeLayout::BottomDock, games_layout: GamesLayout::Grid3x2,
            palette: PalettePreset::Neutral, card_alpha: 120, corner_radius: 12, show_home_label: true, show_status_bar: true,
            show_grid_text: false, ui_dark: false, font_scale: FontScale::Normal, label_style: LabelStyle::Wide, border_width: 1, show_footer: true, icon_tint: IconTint::White,
        }
    }
}

#[derive(Clone)] struct VideoItem { name: String, path: PathBuf, size_bytes: u64, modified_secs: u64 }
#[derive(Clone, Default)] struct VideoMeta { width: u32, height: u32, duration: f64, fps: f64, codec: String, has_audio: bool }
#[derive(Clone, Default, Serialize, Deserialize)] struct ActiveState { video_name: String }
#[derive(Clone, Deserialize)] struct WorkshopItem { id: String, title: String, #[serde(default)] thumb: String, #[serde(default)] size: u64, #[serde(default)] res: String, #[serde(default)] page_url: String }
#[derive(Clone)] struct DlHistoryItem { item: WorkshopItem, ok: bool, info: String }

enum WorkerMsg {
    PreviewFirst { path: PathBuf, img: ColorImage, auto_pal: ThemePalette },
    PreviewAnim { path: PathBuf, frames: Vec<ColorImage> },
    MetaLoaded { path: PathBuf, meta: VideoMeta },
    ApplyProgress(String),
    ApplyDone { ok: bool, msg: String, video_name: String },
    WsResults { ok: bool, items: Vec<WorkshopItem>, err: String, page: u32, append: bool },
    WsThumb { id: String, img: ColorImage },
    QrImage(ColorImage),
    QrDone { ok: bool, user: String, msg: String },
    WsDownloadProgress(f32, String),
    WsDownloadDone { ok: bool, msg: String, file_name: String },
    WebQrNeedLogin,
    RefreshNeeded,
    OptProgress(String),
    OptDone { msg: String },
    LiveAutoPal { epoch: u64, pal: ThemePalette },
}

fn fnv1a64(s: &str) -> u64 { let mut h: u64 = 0xcbf29ce484222325; for b in s.as_bytes() { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); } h }
fn human_size(bytes: u64) -> String { if bytes >= 1048576 { format!("{:.1} MB", bytes as f64 / 1048576.0) } else if bytes >= 1024 { format!("{} KB", bytes / 1024) } else { format!("{} B", bytes) } }
fn ffmpeg_bin(app_dir: &Path) -> PathBuf { let p = app_dir.join("tools/ffmpeg"); if p.is_file() { p } else { PathBuf::from("ffmpeg") } }
fn ffprobe_bin(app_dir: &Path) -> PathBuf { let p = app_dir.join("tools/ffprobe"); if p.is_file() { p } else { PathBuf::from("ffprobe") } }
fn aspect_scale_vf(w: u32, h: u32, tw: u32, th: u32) -> String {
    if w == 0 || h == 0 { return format!("scale={tw}:{th}:flags=bicubic:force_original_aspect_ratio=increase,scale=trunc(iw/2)*2:trunc(ih/2)*2"); }
    let ar = w as f32 / h as f32;
    let tar = tw as f32 / th as f32;
    if ar > tar + 0.05 {
        format!("scale=-2:{th}:flags=bicubic")
    } else if ar < tar - 0.05 {
        format!("scale={tw}:-2:flags=bicubic")
    } else {
        format!("scale={tw}:{th}:flags=bicubic")
    }
}
fn is_already_optimized(ext: &str, m: &VideoMeta, tw: u32, th: u32) -> bool {
    let max_w = (tw * 2).min(1920);
    let max_h = (th * 2).min(1920);
    ext == "mp4" && m.codec == "h264" && !m.has_audio && m.fps <= 31.0
        && m.width >= tw && m.height >= th
        && ((m.height == th && m.width <= max_w) || (m.width == tw && m.height <= max_h))
}
fn read_u32_file(path: &str) -> Option<u32> {
    fs::read_to_string(path).ok()?.trim().parse::<u32>().ok().filter(|&v| v >= 240 && v <= 3840)
}
fn detect_device_screen() -> (u32, u32) {
    let pairs = [
        ("/opt/muos/device/config/mux/width", "/opt/muos/device/config/mux/height"),
        ("/opt/muos/device/config/screen/width", "/opt/muos/device/config/screen/height"),
        ("/opt/muos/device/config/screen/internal/width", "/opt/muos/device/config/screen/internal/height"),
    ];
    for (wp, hp) in pairs {
        if let (Some(w), Some(h)) = (read_u32_file(wp), read_u32_file(hp)) {
            return (w, h);
        }
    }
    (640, 480)
}
fn screen_dir_name(tw: u32, th: u32) -> String { format!("{}x{}", tw, th) }
fn is_free_item(it: &WorkshopItem) -> bool { it.id.starts_with("mbg_") }
fn is_scene_item(it: &WorkshopItem) -> bool { it.res.to_ascii_lowercase().contains("scene") }
fn detect_app_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| PathBuf::from(".")) }
fn detect_local_ip() -> String {
    if let Ok(out) = Command::new("sh").arg("-c").arg("ip -4 route get 1.1.1.1 2>/dev/null | awk '{for(i=1;i<=NF;i++) if($i==\"src\") print $(i+1)}' | head -n1").output() {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string(); if !s.is_empty() { return s; }
    }
    "192.168.1.42".to_string()
}
fn is_video_file(path: &Path) -> bool { path.extension().and_then(|e| e.to_str()).map(|e| VIDEO_EXTS.contains(&e.to_ascii_lowercase().as_str())).unwrap_or(false) }
fn scan_videos(dir: &Path) -> Vec<VideoItem> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && is_video_file(&p) {
                let md = e.metadata().ok(); let sz = md.as_ref().map(|m| m.len()).unwrap_or(0); let ts = md.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0); out.push(VideoItem { name: p.file_name().unwrap_or_default().to_string_lossy().to_string(), path: p, size_bytes: sz, modified_secs: ts });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())); out
}
fn probe_video_fallback(ff: &Path, path: &Path) -> VideoMeta {
    let mut meta = VideoMeta::default();
    if let Ok(o) = Command::new(ff).args(["-nostdin", "-i"]).arg(path).output() {
        let txt = String::from_utf8_lossy(&o.stderr);
        for line in txt.lines() {
            if let Some(dp) = line.find("Duration:") {
                let rest = line[dp + 9..].trim();
                if let Some(hms) = rest.split(',').next() {
                    let ps: Vec<f64> = hms.trim().split(':').filter_map(|x| x.parse().ok()).collect();
                    if ps.len() == 3 { meta.duration = ps[0] * 3600.0 + ps[1] * 60.0 + ps[2]; }
                }
            }
            if line.contains("Audio:") { meta.has_audio = true; }
            if line.contains("Video:") {
                for tok in line.split(',') {
                    let t = tok.trim();
                    if meta.codec.is_empty() && t.contains("Video:") {
                        if let Some(c) = t.split("Video:").nth(1) {
                            meta.codec = c.trim().split_whitespace().next().unwrap_or("").to_ascii_lowercase();
                        }
                    }
                    if meta.width == 0 && t.contains('x') {
                        let dim_part = t.split_whitespace().next().unwrap_or("");
                        if let Some((a, b)) = dim_part.split_once('x') {
                            if let (Ok(w), Ok(h)) = (a.parse::<u32>(), b.parse::<u32>()) {
                                if w >= 64 && h >= 64 { meta.width = w; meta.height = h; }
                            }
                        }
                    }
                    if t.ends_with(" fps") || t.ends_with(" tbr") {
                        if let Ok(f) = t.split_whitespace().next().unwrap_or("").parse::<f64>() {
                            if f > 0.0 && meta.fps == 0.0 { meta.fps = f; }
                        }
                    }
                }
            }
        }
    }
    meta
}
fn probe_video(path: &Path) -> VideoMeta {
    let mut meta = VideoMeta::default();
    if let Ok(o) = Command::new("ffprobe").args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name,codec_type,width,height,r_frame_rate,duration", "-show_entries", "format=duration", "-of", "default=noprint_wrappers=1"]).arg(path).output() {
        if o.status.success() {
            for line in String::from_utf8_lossy(&o.stdout).lines() {
                if let Some((k, v)) = line.split_once('=') {
                    match k.trim() {
                        "codec_name" => if meta.codec.is_empty() { meta.codec = v.trim().to_ascii_lowercase(); },
                        "codec_type" => if v.trim() == "audio" { meta.has_audio = true; },
                        "width" => if meta.width == 0 { meta.width = v.trim().parse().unwrap_or(0); },
                        "height" => if meta.height == 0 { meta.height = v.trim().parse().unwrap_or(0); },
                        "duration" => if let Ok(d) = v.trim().parse::<f64>() { if d > meta.duration { meta.duration = d; } },
                        "r_frame_rate" => if let Some((a, b)) = v.trim().split_once('/') { let (na, nb): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(1.0)); if nb > 0.0 { meta.fps = na / nb; } },
                        _ => {}
                    }
                }
            }
        }
    }
    if meta.width == 0 {
        let ff = ffmpeg_bin(&detect_app_dir());
        return probe_video_fallback(&ff, path);
    }
    meta
}
fn thumb_key(item: &VideoItem) -> String { format!("{:016x}", fnv1a64(&format!("{}|{}", item.name, item.size_bytes))) }
fn decode_image_file(path: &Path) -> Option<ColorImage> {
    let rgba = image::load_from_memory(&fs::read(path).ok()?).ok()?.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}
fn load_or_make_thumb(item: &VideoItem, thumbs_dir: &Path) -> Option<ColorImage> {
    let _ = fs::create_dir_all(thumbs_dir);
    let tp = thumbs_dir.join(format!("{}_tf.jpg", thumb_key(item)));
    if tp.is_file() { if let Some(im) = decode_image_file(&tp) { return Some(im); } }
    for ss in ["0.5", "0"] {
        let ok = Command::new("ffmpeg").args(["-y", "-nostdin", "-loglevel", "error", "-ss", ss, "-i"]).arg(&item.path).args(["-frames:v", "1", "-vf", "scale=360:240:flags=bicubic:force_original_aspect_ratio=decrease,scale=trunc(iw/2)*2:trunc(ih/2)*2", "-q:v", "5"]).arg(&tp).status().map(|s| s.success()).unwrap_or(false);
        if ok && tp.is_file() { if let Some(im) = decode_image_file(&tp) { return Some(im); } }
    }
    None
}
fn load_or_make_anim(item: &VideoItem, thumbs_dir: &Path) -> Vec<ColorImage> {
    let _ = fs::create_dir_all(thumbs_dir);
    let key = thumb_key(item); let mut cached = Vec::new();
    for i in 1..=6 { let p = thumbs_dir.join(format!("{}_af{}.jpg", key, i)); if p.is_file() { if let Some(im) = decode_image_file(&p) { cached.push(im); } } }
    if cached.len() >= 2 { return cached; }
    let pattern = thumbs_dir.join(format!("{}_af%d.jpg", key));
    let _ = Command::new("ffmpeg").args(["-y", "-nostdin", "-loglevel", "error", "-skip_frame", "nokey", "-t", "9", "-i"]).arg(&item.path).args(["-vf", "fps=0.7,scale=320:210:flags=bicubic:force_original_aspect_ratio=decrease,scale=trunc(iw/2)*2:trunc(ih/2)*2", "-frames:v", "6", "-q:v", "6"]).arg(&pattern).status();
    let mut out = Vec::new();
    for i in 1..=6 { let p = thumbs_dir.join(format!("{}_af{}.jpg", key, i)); if p.is_file() { if let Some(im) = decode_image_file(&p) { out.push(im); } } }
    out
}
fn cache_key(item: &VideoItem, s: &AppSettings) -> String { format!("{:016x}", fnv1a64(&format!("{}|{}|{}|{:.2}|{:.2}|{}|{}|{}|{}|{}", item.name, item.size_bytes, s.fit.id(), s.brightness, s.speed, s.shade.id(), s.start_sec, s.length_sec, s.quality.crf(), (s.crop_pos * 100.0).round() as i32))) }
fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? { let e = e?; let (sp, dp) = (e.path(), dst.join(e.file_name())); if sp.is_dir() { copy_dir_recursive(&sp, &dp)?; } else if sp.is_file() { fs::copy(&sp, &dp)?; } }
    Ok(())
}
fn patch_ini(path: &Path, updates: &[(&str, &str, String)]) -> std::io::Result<()> {
    let mut lines: Vec<String> = fs::read_to_string(path).unwrap_or_default().lines().map(|l| l.to_string()).collect();
    for (sec, key, val) in updates {
        let sec_hdr = format!("[{}]", sec); let (mut sec_start, mut sec_end) = (None, lines.len());
        for (i, line) in lines.iter().enumerate() { let t = line.trim(); if t.starts_with('[') && t.ends_with(']') { if sec_start.is_some() { sec_end = i; break; } if t.eq_ignore_ascii_case(&sec_hdr) { sec_start = Some(i); } } }
        let new_line = format!("{} = {}", key, val);
        if let Some(ss) = sec_start {
            let mut replaced = false;
            for line in lines.iter_mut().take(sec_end).skip(ss + 1) { if let Some((k, _)) = line.trim().split_once('=') { if k.trim().eq_ignore_ascii_case(key) { *line = new_line.clone(); replaced = true; break; } } }
            if !replaced { lines.insert(sec_end, new_line); }
        } else { if !lines.is_empty() && !lines.last().unwrap().trim().is_empty() { lines.push(String::new()); } lines.push(sec_hdr); lines.push(new_line); }
    }
    if let Some(parent) = path.parent() { fs::create_dir_all(parent)?; }
    let mut out = lines.join("\n"); out.push('\n'); fs::write(path, out)
}
fn copy_scaled_dock_icons(src_dir: &Path, dst_grid: &Path, dst_glyph: &Path, tw: u32, th: u32) {
    let _ = fs::create_dir_all(dst_grid); let _ = fs::create_dir_all(dst_glyph);
    if let Ok(rd) = fs::read_dir(dst_glyph) { for e in rd.flatten() { let _ = fs::remove_file(e.path()); } }
    if tw == 640 && th == 480 {
        let _ = copy_dir_recursive(src_dir, dst_grid);
        let _ = copy_dir_recursive(src_dir, dst_glyph);
        return;
    }
    let sc = ((tw as f32 / 640.0).min(th as f32 / 480.0)).clamp(0.75, 2.2);
    let nw = ((66.0 * sc).round() as u32).max(40);
    let nh = ((62.0 * sc).round() as u32).max(38);
    if let Ok(rd) = fs::read_dir(src_dir) {
        for e in rd.flatten() {
            let sp = e.path();
            if !sp.is_file() { continue; }
            let fname = e.file_name();
            if let Ok(bytes) = fs::read(&sp) {
                if let Ok(im) = image::load_from_memory(&bytes) {
                    let rz = image::imageops::resize(&im.to_rgba8(), nw, nh, image::imageops::FilterType::Lanczos3);
                    let _ = rz.save(dst_grid.join(&fname));
                    let _ = rz.save(dst_glyph.join(&fname));
                    continue;
                }
            }
            let _ = fs::copy(&sp, dst_grid.join(&fname));
            let _ = fs::copy(&sp, dst_glyph.join(&fname));
        }
    }
}

fn ensure_livewall_base_theme(app_dir: &Path, tw: u32, th: u32, force_reset: bool) -> std::io::Result<PathBuf> {
    let res = screen_dir_name(tw, th);
    let theme_dir = Path::new(THEMES_ROOT).join(LIVE_THEME_NAME);
    let mmc_src = Path::new(THEMES_ROOT).join(BASE_SOURCE_THEME);
    let src_dir = if mmc_src.is_dir() { mmc_src } else { PathBuf::from("/opt/muos/share/theme").join(BASE_SOURCE_THEME) };
    if force_reset && theme_dir.exists() { let _ = fs::remove_dir_all(&theme_dir); }
    let need_init = !theme_dir.join("name.txt").exists() || !theme_dir.join("scheme/global.ini").exists();
    fs::create_dir_all(theme_dir.join("scheme"))?;
    fs::create_dir_all(theme_dir.join(format!("{res}/scheme")))?;
    fs::create_dir_all(theme_dir.join(format!("{res}/image/wall")))?;
    if need_init {
        if src_dir.is_dir() {
            if !theme_dir.join("version.txt").exists() && src_dir.join("version.txt").exists() { let _ = fs::copy(src_dir.join("version.txt"), theme_dir.join("version.txt")); }
            if !theme_dir.join("scheme/global.ini").exists() && src_dir.join("scheme/global.ini").exists() { let _ = fs::copy(src_dir.join("scheme/global.ini"), theme_dir.join("scheme/global.ini")); }
            if !theme_dir.join("glyph").exists() && src_dir.join("glyph").is_dir() { let _ = copy_dir_recursive(&src_dir.join("glyph"), &theme_dir.join("glyph")); }
            if !theme_dir.join("sound").exists() && src_dir.join("sound").is_dir() { let _ = copy_dir_recursive(&src_dir.join("sound"), &theme_dir.join("sound")); }
            let prev_res = src_dir.join(format!("{res}/preview.png"));
            let prev_fb = src_dir.join("640x480/preview.png");
            let prev_dst = theme_dir.join(format!("{res}/preview.png"));
            if !prev_dst.exists() {
                if prev_res.is_file() { let _ = fs::copy(prev_res, prev_dst); }
                else if prev_fb.is_file() { let _ = fs::copy(prev_fb, prev_dst); }
            }
        }
        fs::write(theme_dir.join("name.txt"), LIVE_THEME_NAME)?;
        fs::write(theme_dir.join("credits.txt"), "LiveWall for muOS")?;
        if !theme_dir.join("version.txt").exists() { let _ = fs::write(theme_dir.join("version.txt"), "2606.0"); }
    }
    let dock_src = app_dir.join("assets/dock");
    let dst_grid = theme_dir.join(format!("{res}/image/grid/muxlaunch"));
    if dock_src.is_dir() && !dst_grid.join("explore.png").is_file() {
        copy_scaled_dock_icons(&dock_src, &dst_grid, &theme_dir.join("glyph/muxlaunch"), tw, th);
    }
    Ok(theme_dir)
}

fn sync_grid_logos(app_dir: &Path, layout: GamesLayout, tw: u32, th: u32) {
    let grid_dir = Path::new("/mnt/mmc/MUOS/info/catalogue/Folder/grid");
    if !grid_dir.is_dir() { return; }
    let orig_dir = app_dir.join("data/grid_originals");
    let _ = fs::create_dir_all(&orig_dir);

    // Balanced compact target sizes (visual-area normalized so square logos never look huge!)
    let sc = ((tw as f32 / 640.0).min(th as f32 / 480.0)).clamp(0.75, 2.2);
    let (max_w, max_h, max_area): (f32, f32, f32) = match layout {
        GamesLayout::Grid4x2 => (108.0 * sc, 68.0 * sc, 5400.0 * sc * sc),
        _ => (136.0 * sc, 86.0 * sc, 8600.0 * sc * sc),
    };

    let Ok(rd) = fs::read_dir(grid_dir) else { return; };
    for entry in rd.flatten() {
        let dst = entry.path();
        let is_png = dst.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("png")).unwrap_or(false);
        if !dst.is_file() || !is_png { continue; }
        let Some(fname) = dst.file_name() else { continue; };
        let orig = orig_dir.join(fname);
        if !orig.is_file() {
            let _ = fs::copy(&dst, &orig);
        }
        let src = if orig.is_file() { &orig } else { &dst };
        let Ok(bytes) = fs::read(src) else { continue; };
        let Ok(dyn_img) = image::load_from_memory(&bytes) else { continue; };
        let rgba = dyn_img.to_rgba8();
        let (iw, ih) = (rgba.width(), rgba.height());
        if iw == 0 || ih == 0 { continue; }

        // Trim transparent padding around the actual logo
        let (mut x0, mut y0, mut x1, mut y1) = (iw, ih, 0u32, 0u32);
        for y in 0..ih {
            for x in 0..iw {
                if rgba.get_pixel(x, y)[3] > 12 {
                    if x < x0 { x0 = x; }
                    if y < y0 { y0 = y; }
                    if x + 1 > x1 { x1 = x + 1; }
                    if y + 1 > y1 { y1 = y + 1; }
                }
            }
        }
        if x1 <= x0 || y1 <= y0 { continue; }
        let (cw, ch) = (x1 - x0, y1 - y0);
        let cropped = image::imageops::crop_imm(&rgba, x0, y0, cw, ch).to_image();

        // Scale to fit both bounding box AND uniform visual area
        let s_box = (max_w / cw as f32).min(max_h / ch as f32);
        let s_area = (max_area / (cw as f32 * ch as f32)).sqrt();
        let scale = s_box.min(s_area).min(1.0);
        let nw = ((cw as f32 * scale).round() as u32).max(12);
        let nh = ((ch as f32 * scale).round() as u32).max(12);

        let resized = image::imageops::resize(&cropped, nw, nh, image::imageops::FilterType::Lanczos3);
        let tmp = dst.with_extension("tmp_logo.png");
        if resized.save(&tmp).is_ok() {
            let _ = fs::rename(&tmp, &dst);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

fn write_livewall_inis(theme_dir: &Path, s: &AppSettings, pal: ThemePalette, tw: u32, th_scr: u32) -> std::io::Result<()> {
    let res = screen_dir_name(tw, th_scr);
    let sx = tw as f32 / 640.0;
    let sy = th_scr as f32 / 480.0;
    let smin = sx.min(sy);
    let scx = |v: f32| (v * sx).round() as i32;
    let scy = |v: f32| (v * sy).round() as i32;
    let scm = |v: f32| (v * smin).round() as i32;

    let (bh, fh, brh, mbh, th) = (hex_rgb(pal.base), hex_rgb(pal.focus), hex_rgb(pal.border), hex_rgb(pal.muted_border), hex_rgb(pal.text));
    let ca = s.card_alpha;
    let fa = if ca == 0 { 140 } else { ca.saturating_add(70).min(235) };
    let r = scm(s.corner_radius as f32).max(0);
    let rl = r.min(scm(14.0));
    let bw = s.border_width;
    let def_brd_a = if bw == 0 || ca == 0 { 0 } else { 48 };
    let foc_brd_a = if bw == 0 { 0 } else { 235 };

    let f_list = scm(s.font_scale.list_sz() as f32).max(12);
    let f_panel = scm(s.font_scale.panel_sz() as f32).max(13);
    let f_bar = scm(s.font_scale.bar_sz() as f32).max(12);

    let hdr_a = if s.show_status_bar { "235" } else { "0" };
    let hdr_h = if s.show_status_bar { scm(36.0) } else { 0 };
    let ftr_a = if s.show_footer { "235" } else { "0" };
    let ftr_h = if s.show_footer { scm(36.0) } else { 0 };

    let lbl_on = s.label_style != LabelStyle::Off;
    let lbl_w = scx(s.label_style.width() as f32).min(tw as i32 - scm(24.0)).max(0);
    let lbl_h = if lbl_on { scm(s.font_scale.pill_h() as f32) } else { 0 };
    let lbl_bg_a = if lbl_on { "190" } else { "0" };
    let lbl_txt_a = if lbl_on { "255" } else { "0" };
    let lbl_brd_a = if lbl_on && bw > 0 { "120" } else { "0" };
    let lbl_bw = if lbl_on { bw.min(1) } else { 0 };
    let gta = if s.show_grid_text { "225" } else { "0" };
    let rec_a = match s.icon_tint { IconTint::White => "0", IconTint::MatchTone => "230" };

    // Dock geometry dynamically centered for any width/height (640x480, 720x720, 1024x768, 1280x720)
    let dock_cw = scm(66.0); let dock_ch = scm(62.0);
    let dock_col_w = ((tw as i32 - scm(32.0)) / 8).max(dock_cw + 4);
    let dock_lx = ((tw as i32 - dock_col_w * 8) / 2).max(4);
    let dock_y = th_scr as i32 - ftr_h - dock_ch - scm(16.0);
    let dock_lbl_off = -((th_scr as i32 - dock_y) + scm(10.0));

    let updates: Vec<(&str, &str, String)> = vec![
        ("background", "BACKGROUND", bh.clone()), ("background", "BACKGROUND_ALPHA", "0".into()), ("background", "BACKGROUND_GRADIENT_DIRECTION", "0".into()),
        ("font", "FONT_LIST_SIZE", f_list.to_string()), ("font", "FONT_PANEL_SIZE", f_panel.to_string()),
        ("font", "FONT_HEADER_SIZE", f_bar.to_string()), ("font", "FONT_FOOTER_SIZE", f_bar.to_string()),
        ("header", "HEADER_HEIGHT", hdr_h.to_string()), ("header", "HEADER_BACKGROUND_ALPHA", "0".into()), ("header", "HEADER_TEXT", th.clone()), ("header", "HEADER_TEXT_ALPHA", hdr_a.into()),
        ("date", "DATETIME_TEXT", th.clone()), ("date", "DATETIME_ALPHA", hdr_a.into()),
        ("battery", "BATTERY_NORMAL", th.clone()), ("battery", "BATTERY_NORMAL_ALPHA", hdr_a.into()),
        ("network", "NETWORK_ACTIVE", th.clone()), ("network", "NETWORK_ACTIVE_ALPHA", hdr_a.into()),
        ("bluetooth", "BLUETOOTH_ACTIVE", brh.clone()), ("bluetooth", "BLUETOOTH_ACTIVE_ALPHA", hdr_a.into()),
        ("footer", "FOOTER_HEIGHT", ftr_h.to_string()), ("footer", "FOOTER_BACKGROUND_ALPHA", "0".into()), ("footer", "FOOTER_TEXT", th.clone()), ("footer", "FOOTER_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_LR_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_LR_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_UD_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_UD_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_A_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_A_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_B_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_B_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_C_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_C_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_X_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_X_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_Y_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_Y_TEXT_ALPHA", ftr_a.into()),
        ("navigation", "NAV_MENU_GLYPH_ALPHA", ftr_a.into()), ("navigation", "NAV_MENU_TEXT_ALPHA", ftr_a.into()),
        ("help", "HELP_BACKGROUND", bh.clone()), ("help", "HELP_BACKGROUND_ALPHA", "230".into()), ("help", "HELP_BORDER", brh.clone()), ("help", "HELP_BORDER_ALPHA", "110".into()), ("help", "HELP_TITLE", th.clone()), ("help", "HELP_RADIUS", rl.to_string()),
        ("grid", "BACKGROUND_ALPHA", "0".into()), ("grid", "CELL_RADIUS", r.to_string()), ("grid", "CELL_BORDER_WIDTH", bw.to_string()),
        ("grid", "CELL_SHADOW_WIDTH", "0".into()), ("grid", "CELL_SHADOW_X_OFFSET", "0".into()), ("grid", "CELL_SHADOW_Y_OFFSET", "0".into()),
        ("grid", "CELL_DEFAULT_BACKGROUND", bh.clone()), ("grid", "CELL_DEFAULT_BACKGROUND_GRADIENT_COLOR", bh.clone()), ("grid", "CELL_DEFAULT_BACKGROUND_GRADIENT_DIRECTION", "0".into()), ("grid", "CELL_DEFAULT_BACKGROUND_ALPHA", ca.to_string()),
        ("grid", "CELL_DEFAULT_BORDER", mbh.clone()), ("grid", "CELL_DEFAULT_BORDER_ALPHA", def_brd_a.to_string()),
        ("grid", "CELL_FOCUS_BACKGROUND", fh.clone()), ("grid", "CELL_FOCUS_BACKGROUND_GRADIENT_COLOR", fh.clone()), ("grid", "CELL_FOCUS_BACKGROUND_GRADIENT_DIRECTION", "0".into()), ("grid", "CELL_FOCUS_BACKGROUND_ALPHA", fa.to_string()),
        ("grid", "CELL_FOCUS_BORDER", brh.clone()), ("grid", "CELL_FOCUS_BORDER_ALPHA", foc_brd_a.to_string()),
        ("grid", "CURRENT_ITEM_LABEL_ALIGNMENT", "5".into()),
        ("grid", "CURRENT_ITEM_LABEL_WIDTH", lbl_w.to_string()), ("grid", "CURRENT_ITEM_LABEL_HEIGHT", lbl_h.to_string()),
        ("grid", "CURRENT_ITEM_LABEL_BACKGROUND", bh.clone()), ("grid", "CURRENT_ITEM_LABEL_BACKGROUND_GRADIENT_COLOR", bh.clone()), ("grid", "CURRENT_ITEM_LABEL_BACKGROUND_GRADIENT_DIRECTION", "0".into()), ("grid", "CURRENT_ITEM_LABEL_BACKGROUND_ALPHA", lbl_bg_a.into()),
        ("grid", "CURRENT_ITEM_LABEL_TEXT", th.clone()), ("grid", "CURRENT_ITEM_LABEL_TEXT_ALPHA", lbl_txt_a.into()), ("grid", "CURRENT_ITEM_LABEL_TEXT_ALIGNMENT", "2".into()),
        ("grid", "CURRENT_ITEM_LABEL_TEXT_PADDING_TOP", scm(4.0).to_string()), ("grid", "CURRENT_ITEM_LABEL_TEXT_PADDING_BOTTOM", scm(4.0).to_string()),
        ("grid", "CURRENT_ITEM_LABEL_TEXT_PADDING_LEFT", scm(14.0).to_string()), ("grid", "CURRENT_ITEM_LABEL_TEXT_PADDING_RIGHT", scm(14.0).to_string()),
        ("grid", "CURRENT_ITEM_LABEL_BORDER", brh.clone()), ("grid", "CURRENT_ITEM_LABEL_BORDER_ALPHA", lbl_brd_a.into()), ("grid", "CURRENT_ITEM_LABEL_BORDER_WIDTH", lbl_bw.to_string()),
        ("grid", "CURRENT_ITEM_LABEL_RADIUS", rl.to_string()), ("grid", "CURRENT_ITEM_LABEL_SHADOW_WIDTH", "0".into()), ("grid", "CURRENT_ITEM_LABEL_LABEL_LONG_MODE", "3".into()),
        ("list", "LIST_DEFAULT_BACKGROUND", bh.clone()), ("list", "LIST_DEFAULT_BACKGROUND_ALPHA", (ca / 2).to_string()), ("list", "LIST_DEFAULT_TEXT", th.clone()), ("list", "LIST_DEFAULT_GLYPH_RECOLOUR", th.clone()),
        ("list", "LIST_FOCUS_BACKGROUND", fh.clone()), ("list", "LIST_FOCUS_BACKGROUND_ALPHA", fa.to_string()), ("list", "LIST_FOCUS_INDICATOR", brh.clone()), ("list", "LIST_FOCUS_TEXT", th.clone()),
        ("bar", "BAR_BACKGROUND", bh.clone()), ("bar", "BAR_BORDER", brh.clone()), ("bar", "BAR_PROGRESS_ACTIVE_BACKGROUND", brh.clone()), ("bar", "BAR_ICON", th.clone()),
        ("notification", "MSG_BACKGROUND", bh.clone()), ("notification", "MSG_BORDER", brh.clone()), ("notification", "MSG_TEXT", th.clone()),
        ("keyboard", "OSK_BACKGROUND", bh.clone()), ("keyboard", "OSK_BORDER", brh.clone()), ("keyboard", "OSK_ITEM_BACKGROUND_FOCUS", fh.clone()), ("keyboard", "OSK_ITEM_BORDER_FOCUS", brh.clone()), ("keyboard", "OSK_TEXT_FOCUS", th.clone()),
        ("glyph", "LIST", "0".into()), ("glyph", "FOOTER", "0".into()), ("glyph", "HEADER", "0".into()), ("glyph", "GRID", "0".into()),
    ];
    patch_ini(&theme_dir.join("scheme/global.ini"), &updates)?;

    let la2 = ca / 2;
    let common_lbl = format!(
        "CURRENT_ITEM_LABEL_WIDTH = {lbl_w}\nCURRENT_ITEM_LABEL_HEIGHT = {lbl_h}\nCURRENT_ITEM_LABEL_RADIUS = {rl}\nCURRENT_ITEM_LABEL_BACKGROUND = {bh}\nCURRENT_ITEM_LABEL_BACKGROUND_ALPHA = {lbl_bg_a}\nCURRENT_ITEM_LABEL_TEXT = {th}\nCURRENT_ITEM_LABEL_TEXT_ALPHA = {lbl_txt_a}\nCURRENT_ITEM_LABEL_TEXT_ALIGNMENT = 2\nCURRENT_ITEM_LABEL_TEXT_PADDING_TOP = {pt}\nCURRENT_ITEM_LABEL_TEXT_PADDING_BOTTOM = {pt}\nCURRENT_ITEM_LABEL_TEXT_PADDING_LEFT = {pl}\nCURRENT_ITEM_LABEL_TEXT_PADDING_RIGHT = {pl}\nCURRENT_ITEM_LABEL_BORDER = {brh}\nCURRENT_ITEM_LABEL_BORDER_ALPHA = {lbl_brd_a}\nCURRENT_ITEM_LABEL_BORDER_WIDTH = {lbl_bw}\nCURRENT_ITEM_LABEL_SHADOW_WIDTH = 0\nCURRENT_ITEM_LABEL_LABEL_LONG_MODE = 3\n",
        pt = scm(4.0), pl = scm(14.0)
    );
    let hdr_ftr = format!("[background]\nBACKGROUND_ALPHA = 0\nBACKGROUND_GRADIENT_DIRECTION = 0\n[header]\nHEADER_HEIGHT = {hdr_h}\nHEADER_BACKGROUND_ALPHA = 0\nHEADER_TEXT_ALPHA = 0\n[footer]\nFOOTER_HEIGHT = {ftr_h}\nFOOTER_BACKGROUND_ALPHA = 0\nFOOTER_TEXT_ALPHA = {ftr_a}\n");

    let launch_ini = match s.home_layout {
        HomeLayout::BottomDock => format!(
            "{hdr_ftr}[grid]\nNAVIGATION_TYPE = 2\nLOCATION_X = {dock_lx}\nLOCATION_Y = {dock_y}\nCOLUMN_COUNT = 8\nROW_COUNT = 1\nCOLUMN_WIDTH = {dock_col_w}\nROW_HEIGHT = {rh}\nCELL_WIDTH = {dock_cw}\nCELL_HEIGHT = {dock_ch}\nCELL_RADIUS = {r}\nCELL_BORDER_WIDTH = {bw}\nCELL_SHADOW_WIDTH = 0\nCELL_SHADOW_X_OFFSET = 0\nCELL_SHADOW_Y_OFFSET = 0\nCELL_IMAGE_PADDING_TOP = 0\nCELL_DEFAULT_BACKGROUND = {bh}\nCELL_DEFAULT_BACKGROUND_ALPHA = {ca}\nCELL_DEFAULT_BORDER = {mbh}\nCELL_DEFAULT_BORDER_ALPHA = {def_brd_a}\nCELL_DEFAULT_IMAGE_ALPHA = 235\nCELL_DEFAULT_IMAGE_RECOLOUR = {th}\nCELL_DEFAULT_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_DEFAULT_TEXT_ALPHA = 0\nCELL_FOCUS_BACKGROUND = {fh}\nCELL_FOCUS_BACKGROUND_ALPHA = {fa}\nCELL_FOCUS_BORDER = {brh}\nCELL_FOCUS_BORDER_ALPHA = {foc_brd_a}\nCELL_FOCUS_IMAGE_ALPHA = 255\nCELL_FOCUS_IMAGE_RECOLOUR = {brh}\nCELL_FOCUS_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_FOCUS_TEXT_ALPHA = 0\n{common_lbl}CURRENT_ITEM_LABEL_OFFSET_Y = {dock_lbl_off}\n",
            rh = dock_ch + scm(8.0)
        ),
        HomeLayout::Compact4x2 => {
            let (col_w, row_h, cw, ch) = (scx(130.0), scy(124.0), scm(112.0), scm(104.0));
            let lx = (tw as i32 - col_w * 4) / 2;
            let ly = (th_scr as i32 - row_h * 2) / 2 - scm(10.0);
            format!(
                "{hdr_ftr}[grid]\nNAVIGATION_TYPE = 2\nLOCATION_X = {lx}\nLOCATION_Y = {ly}\nCOLUMN_COUNT = 4\nROW_COUNT = 2\nCOLUMN_WIDTH = {col_w}\nROW_HEIGHT = {row_h}\nCELL_WIDTH = {cw}\nCELL_HEIGHT = {ch}\nCELL_RADIUS = {r}\nCELL_BORDER_WIDTH = {bw}\nCELL_SHADOW_WIDTH = 0\nCELL_SHADOW_X_OFFSET = 0\nCELL_SHADOW_Y_OFFSET = 0\nCELL_IMAGE_PADDING_TOP = 0\nCELL_DEFAULT_BACKGROUND = {bh}\nCELL_DEFAULT_BACKGROUND_ALPHA = {ca}\nCELL_DEFAULT_BORDER = {mbh}\nCELL_DEFAULT_BORDER_ALPHA = {def_brd_a}\nCELL_DEFAULT_IMAGE_ALPHA = 240\nCELL_DEFAULT_IMAGE_RECOLOUR = {th}\nCELL_DEFAULT_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_DEFAULT_TEXT_ALPHA = 0\nCELL_FOCUS_BACKGROUND = {fh}\nCELL_FOCUS_BACKGROUND_ALPHA = {fa}\nCELL_FOCUS_BORDER = {brh}\nCELL_FOCUS_BORDER_ALPHA = {foc_brd_a}\nCELL_FOCUS_IMAGE_ALPHA = 255\nCELL_FOCUS_IMAGE_RECOLOUR = {brh}\nCELL_FOCUS_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_FOCUS_TEXT_ALPHA = 0\n{common_lbl}CURRENT_ITEM_LABEL_OFFSET_Y = {off}\n",
                off = -scy(56.0)
            )
        }
        HomeLayout::SideRail => format!(
            "{hdr_ftr}[grid]\nNAVIGATION_TYPE = 2\nLOCATION_X = {lx}\nLOCATION_Y = {ly}\nCOLUMN_COUNT = 1\nROW_COUNT = 5\nCOLUMN_WIDTH = {col_w}\nROW_HEIGHT = {row_h}\nCELL_WIDTH = {cw}\nCELL_HEIGHT = {cw}\nCELL_RADIUS = {r}\nCELL_BORDER_WIDTH = {bw}\nCELL_SHADOW_WIDTH = 0\nCELL_SHADOW_X_OFFSET = 0\nCELL_SHADOW_Y_OFFSET = 0\nCELL_IMAGE_PADDING_TOP = 0\nCELL_DEFAULT_BACKGROUND = {bh}\nCELL_DEFAULT_BACKGROUND_ALPHA = {ca}\nCELL_DEFAULT_BORDER = {mbh}\nCELL_DEFAULT_BORDER_ALPHA = {def_brd_a}\nCELL_DEFAULT_IMAGE_ALPHA = 235\nCELL_DEFAULT_IMAGE_RECOLOUR = {th}\nCELL_DEFAULT_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_DEFAULT_TEXT_ALPHA = 0\nCELL_FOCUS_BACKGROUND = {fh}\nCELL_FOCUS_BACKGROUND_ALPHA = {fa}\nCELL_FOCUS_BORDER = {brh}\nCELL_FOCUS_BORDER_ALPHA = {foc_brd_a}\nCELL_FOCUS_IMAGE_ALPHA = 255\nCELL_FOCUS_IMAGE_RECOLOUR = {brh}\nCELL_FOCUS_IMAGE_RECOLOUR_ALPHA = {rec_a}\nCELL_FOCUS_TEXT_ALPHA = 0\n{common_lbl}CURRENT_ITEM_LABEL_OFFSET_Y = {off}\n",
            lx = scm(14.0), ly = hdr_h + scm(14.0), col_w = scm(74.0), row_h = scy(74.0), cw = scm(64.0), off = -scy(52.0)
        ),
        HomeLayout::MinimalList => format!(
            "{hdr_ftr}[grid]\nCOLUMN_COUNT = 0\nROW_COUNT = 0\n[list]\nLIST_DEFAULT_BACKGROUND = {bh}\nLIST_DEFAULT_BACKGROUND_ALPHA = {la2}\nLIST_FOCUS_BACKGROUND = {fh}\nLIST_FOCUS_BACKGROUND_ALPHA = {fa}\nLIST_FOCUS_INDICATOR = {brh}\nLIST_FOCUS_INDICATOR_ALPHA = 255\nLIST_DEFAULT_TEXT = {th}\nLIST_FOCUS_TEXT = {th}\n[misc]\nCONTENT_ITEM_COUNT = 8\nCONTENT_WIDTH = {cw}\nCONTENT_PADDING_LEFT = {pl}\nCONTENT_PADDING_TOP = {pl}\n",
            cw = scx(290.0), pl = scm(16.0)
        ),
    };
    let scheme_dir = theme_dir.join(format!("{res}/scheme"));
    fs::create_dir_all(&scheme_dir)?;
    fs::write(scheme_dir.join("muxlaunch.ini"), launch_ini)?;

    let img_pad = (tw as i32 * 55) / 100;
    let explore_ini = match s.games_layout {
        GamesLayout::Grid3x2 => {
            let col_w = (tw as i32 - scm(40.0)) / 3;
            let row_h = (th_scr as i32 - hdr_h - ftr_h - scm(64.0)) / 2;
            let cw = col_w - scm(16.0); let ch = row_h - scm(14.0);
            let lx = (tw as i32 - col_w * 3) / 2;
            let ly = hdr_h + scm(14.0);
            format!(
                "[background]\nBACKGROUND_ALPHA = 0\n[grid]\nNAVIGATION_TYPE = 2\nLOCATION_X = {lx}\nLOCATION_Y = {ly}\nCOLUMN_COUNT = 3\nROW_COUNT = 2\nCOLUMN_WIDTH = {col_w}\nROW_HEIGHT = {row_h}\nCELL_WIDTH = {cw}\nCELL_HEIGHT = {ch}\nCELL_RADIUS = {r}\nCELL_BORDER_WIDTH = {bw}\nCELL_SHADOW_WIDTH = 0\nCELL_SHADOW_X_OFFSET = 0\nCELL_SHADOW_Y_OFFSET = 0\nCELL_IMAGE_PADDING_TOP = 0\nCELL_DEFAULT_BACKGROUND = {bh}\nCELL_DEFAULT_BACKGROUND_ALPHA = {ca}\nCELL_DEFAULT_BORDER = {mbh}\nCELL_DEFAULT_BORDER_ALPHA = {def_brd_a}\nCELL_DEFAULT_IMAGE_ALPHA = 245\nCELL_DEFAULT_IMAGE_RECOLOUR_ALPHA = 0\nCELL_DEFAULT_TEXT_ALPHA = {gta}\nCELL_FOCUS_BACKGROUND = {fh}\nCELL_FOCUS_BACKGROUND_ALPHA = {fa}\nCELL_FOCUS_BORDER = {brh}\nCELL_FOCUS_BORDER_ALPHA = {foc_brd_a}\nCELL_FOCUS_IMAGE_ALPHA = 255\nCELL_FOCUS_IMAGE_RECOLOUR_ALPHA = 0\nCELL_FOCUS_TEXT_ALPHA = {gta}\n{common_lbl}CURRENT_ITEM_LABEL_OFFSET_Y = {off}\n[image_list]\nIMAGE_LIST_PAD_LEFT = {img_pad}\n[misc]\nCONTENT_WIDTH = {tw}\n",
                off = -scy(44.0)
            )
        }
        GamesLayout::Grid4x2 => {
            let col_w = (tw as i32 - scm(32.0)) / 4;
            let row_h = (th_scr as i32 - hdr_h - ftr_h - scm(72.0)) / 2;
            let cw = col_w - scm(14.0); let ch = row_h - scm(16.0);
            let lx = (tw as i32 - col_w * 4) / 2;
            let ly = hdr_h + scm(20.0);
            format!(
                "[background]\nBACKGROUND_ALPHA = 0\n[grid]\nNAVIGATION_TYPE = 2\nLOCATION_X = {lx}\nLOCATION_Y = {ly}\nCOLUMN_COUNT = 4\nROW_COUNT = 2\nCOLUMN_WIDTH = {col_w}\nROW_HEIGHT = {row_h}\nCELL_WIDTH = {cw}\nCELL_HEIGHT = {ch}\nCELL_RADIUS = {r}\nCELL_BORDER_WIDTH = {bw}\nCELL_SHADOW_WIDTH = 0\nCELL_SHADOW_X_OFFSET = 0\nCELL_SHADOW_Y_OFFSET = 0\nCELL_IMAGE_PADDING_TOP = 0\nCELL_DEFAULT_BACKGROUND = {bh}\nCELL_DEFAULT_BACKGROUND_ALPHA = {ca}\nCELL_DEFAULT_BORDER = {mbh}\nCELL_DEFAULT_BORDER_ALPHA = {def_brd_a}\nCELL_DEFAULT_IMAGE_ALPHA = 245\nCELL_DEFAULT_IMAGE_RECOLOUR_ALPHA = 0\nCELL_DEFAULT_TEXT_ALPHA = {gta}\nCELL_FOCUS_BACKGROUND = {fh}\nCELL_FOCUS_BACKGROUND_ALPHA = {fa}\nCELL_FOCUS_BORDER = {brh}\nCELL_FOCUS_BORDER_ALPHA = {foc_brd_a}\nCELL_FOCUS_IMAGE_ALPHA = 255\nCELL_FOCUS_IMAGE_RECOLOUR_ALPHA = 0\nCELL_FOCUS_TEXT_ALPHA = {gta}\n{common_lbl}CURRENT_ITEM_LABEL_OFFSET_Y = {off}\n[image_list]\nIMAGE_LIST_PAD_LEFT = {img_pad}\n[misc]\nCONTENT_WIDTH = {tw}\n",
                off = -scy(44.0)
            )
        }
        GamesLayout::List => format!(
            "[background]\nBACKGROUND_ALPHA = 0\n[grid]\nCOLUMN_COUNT = 0\nROW_COUNT = 0\n[list]\nLIST_DEFAULT_BACKGROUND = {bh}\nLIST_DEFAULT_BACKGROUND_ALPHA = {la2}\nLIST_FOCUS_BACKGROUND = {fh}\nLIST_FOCUS_BACKGROUND_ALPHA = {fa}\nLIST_FOCUS_INDICATOR = {brh}\nLIST_FOCUS_INDICATOR_ALPHA = 255\n[image_list]\nIMAGE_LIST_PAD_LEFT = {img_pad}\n[misc]\nCONTENT_WIDTH = {cw}\n",
            cw = img_pad - scm(8.0)
        ),
    };
    fs::write(scheme_dir.join("muxplore.ini"), explore_ini)?;
    Ok(())
}

fn build_ffmpeg_filter(s: &AppSettings, tw: u32, th: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    match s.fit {
        FitMode::Cover => {
            let pos = s.crop_pos.clamp(0.0, 1.0);
            parts.push(format!("scale={tw}:{th}:flags=bicubic:force_original_aspect_ratio=increase,crop={tw}:{th}:'(iw-ow)*{pos:.3}':'(ih-oh)*{pos:.3}'", tw = tw, th = th, pos = pos));
        }
        FitMode::Fit => parts.push(format!("scale={tw}:{th}:flags=bicubic:force_original_aspect_ratio=decrease,pad={tw}:{th}:(ow-iw)/2:(oh-ih)/2:black")),
        FitMode::Stretch => parts.push(format!("scale={tw}:{th}:flags=bicubic")),
    }
    if (s.brightness - 1.0).abs() > 0.01 { parts.push(format!("eq=brightness={:.3}", (s.brightness - 1.0) * 0.55)); }
    if s.shade != ShadeLevel::Off { parts.push(format!("drawbox=x=0:y=ih-ih*0.11:w=iw:h=ih*0.11:color=black@{:.2}:t=fill", s.shade.alpha())); }
    if (s.speed - 1.0).abs() > 0.01 { parts.push(format!("setpts={:.4}*PTS", 1.0 / s.speed)); }
    parts.join(",")
}
fn run_ffmpeg_encode(ff: &Path, item: &VideoItem, s: &AppSettings, vf: &str, cap30: bool, codec_args: &[&str], out_path: &Path) -> Result<(), String> {
    let mut cmd = Command::new(ff);
    cmd.args(["-y", "-nostdin", "-loglevel", "error", "-threads", "4"]);
    if s.start_sec > 0 { cmd.args(["-ss", &s.start_sec.to_string()]); }
    cmd.arg("-i").arg(&item.path);
    if s.length_sec > 0 { cmd.args(["-t", &s.length_sec.to_string()]); }
    cmd.args(["-threads", "4"]);
    if !vf.is_empty() { cmd.args(["-vf", vf, "-pix_fmt", "yuv420p"]); if cap30 { cmd.args(["-r", "30"]); } }
    cmd.arg("-an").args(codec_args).args(["-movflags", "+faststart"]).arg(out_path);
    match cmd.output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("ffmpeg error").chars().take(68).collect()),
        Err(e) => Err(format!("{}", e)),
    }
}
fn encode_and_apply(item: VideoItem, s: AppSettings, pal: ThemePalette, app_dir: PathBuf, cache_dir: PathBuf, tw: u32, th: u32, tx: mpsc::Sender<WorkerMsg>) {
    let theme_dir = match ensure_livewall_base_theme(&app_dir, tw, th, false) {
        Ok(d) => d, Err(e) => { let _ = tx.send(WorkerMsg::ApplyDone { ok: false, msg: format!("Theme error: {}", e), video_name: item.name }); return; }
    };
    let ff = ffmpeg_bin(&app_dir);
    let img_dir = theme_dir.join(format!("{}x{}/image", tw, th)); let wall_dir = img_dir.join("wall");
    let _ = fs::create_dir_all(&wall_dir); let _ = fs::create_dir_all(&cache_dir);
    let key = cache_key(&item, &s);
    let (cached_mp4, cached_png) = (cache_dir.join(format!("{}.mp4", key)), cache_dir.join(format!("{}.png", key)));
    if !cached_mp4.exists() {
        let tmp = cache_dir.join(format!("{}.tmp.mp4", key));
        let no_fx = s.start_sec == 0 && s.length_sec == 0 && s.fit == FitMode::Cover && (s.brightness - 1.0).abs() < 0.01 && (s.speed - 1.0).abs() < 0.01 && s.shade == ShadeLevel::Off;
        let meta = probe_video(&item.path);
        let mut ok_e = false; let mut err = String::new();
        if no_fx && meta.width == tw && meta.height == th && meta.fps <= 31.0 {
            let _ = tx.send(WorkerMsg::ApplyProgress("Lossless fast copy...".into()));
            if run_ffmpeg_encode(&ff, &item, &s, "", false, &["-c:v", "copy"], &tmp).is_ok() { ok_e = true; }
        }
        if !ok_e {
            let vf = build_ffmpeg_filter(&s, tw, th);
            let _ = tx.send(WorkerMsg::ApplyProgress(format!("Encoding H.264 {}...", item.name)));
            match run_ffmpeg_encode(&ff, &item, &s, &vf, meta.fps > 31.0, &["-c:v", "libx264", "-preset", "superfast", "-crf", s.quality.crf(), "-profile:v", "high", "-level", "4.0"], &tmp) {
                Ok(()) => ok_e = true,
                Err(e) => {
                    err = e;
                    if run_ffmpeg_encode(&ff, &item, &s, &vf, meta.fps > 31.0, &["-c:v", "mpeg4", "-q:v", s.quality.mpeg4_q(), "-mbd", "2", "-vtag", "mp4v"], &tmp).is_ok() {
                        ok_e = true;
                    }
                }
            }
        }
        if ok_e { let _ = fs::rename(&tmp, &cached_mp4); } else { let _ = fs::remove_file(&tmp); let _ = tx.send(WorkerMsg::ApplyDone { ok: false, msg: format!("Encode failed: {}", err), video_name: item.name }); return; }
    } else { let _ = tx.send(WorkerMsg::ApplyProgress("Using cached video...".into())); }
    if !cached_png.exists() { let _ = Command::new(&ff).args(["-y", "-nostdin", "-loglevel", "error", "-ss", "0.5", "-i"]).arg(&cached_mp4).args(["-frames:v", "1"]).arg(&cached_png).status(); }
    let copy_at = |src: &Path, dst: &Path| -> std::io::Result<()> { let tmp = dst.with_extension("tmp_lw"); fs::copy(src, &tmp)?; fs::rename(&tmp, dst)?; Ok(()) };
    if s.target_bg { if let Err(e) = copy_at(&cached_mp4, &img_dir.join("background.mp4")) { let _ = tx.send(WorkerMsg::ApplyDone { ok: false, msg: format!("Copy error: {}", e), video_name: item.name }); return; } let _ = copy_at(&cached_mp4, &wall_dir.join("muxlaunch.mp4")); }
    if s.target_screensaver { let _ = copy_at(&cached_mp4, &img_dir.join("screensaver.mp4")); }
    if cached_png.exists() { let _ = copy_at(&cached_png, &wall_dir.join("default.png")); let _ = copy_at(&cached_png, &theme_dir.join(format!("{}x{}/preview.png", tw, th))); }
    sync_grid_logos(&app_dir, s.games_layout, tw, th);
    if let Err(e) = write_livewall_inis(&theme_dir, &s, pal, tw, th) { let _ = tx.send(WorkerMsg::ApplyDone { ok: false, msg: format!("Theme error: {}", e), video_name: item.name }); return; }
    let _ = Command::new("sync").status();
    let _ = tx.send(WorkerMsg::ApplyDone { ok: true, msg: "Applied to LiveWall theme.".into(), video_name: item.name });
}

fn url_to_qr_image(url: &str) -> Option<ColorImage> {
    let code = qrcode::QrCode::new(url.as_bytes()).ok()?;
    let m = code.width(); let q = 4usize; let w = m + q * 2;
    let mut rgba = vec![255u8; w * w * 4];
    for y in 0..m { for x in 0..m { if code[(x, y)] == qrcode::Color::Dark { let i = ((y + q) * w + (x + q)) * 4; rgba[i] = 0; rgba[i+1] = 0; rgba[i+2] = 0; rgba[i+3] = 255; } } }
    Some(ColorImage::from_rgba_unmultiplied([w, w], &rgba))
}
fn qr_lines_to_image(raw_lines: &[String]) -> Option<ColorImage> {
    let cleaned: Vec<String> = raw_lines.iter().map(|l| l.trim_end_matches(|c| c == '\r' || c == '\n' || c == ' ' || c == '\t').to_string()).filter(|l| l.chars().any(|c| matches!(c, '\u{2588}' | '\u{2580}' | '\u{2584}'))).collect();
    if cleaned.len() < 15 { return None; }
    let min_i = cleaned.iter().map(|l| l.chars().take_while(|&c| c == ' ' || c == '\t').count()).min().unwrap_or(0);
    let lines: Vec<String> = cleaned.iter().map(|l| l.chars().skip(min_i).collect()).collect();
    let mc = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0); if mc < 15 { return None; }
    let has_half = lines.iter().any(|l| l.chars().any(|c| c == '\u{2580}' || c == '\u{2584}'));
    let (cw, ch, dark): (usize, usize, Vec<bool>) = if !has_half {
        let (mw, mh) = ((mc + 1) / 2, lines.len()); let mut g = vec![false; mw * mh];
        for (ry, l) in lines.iter().enumerate() { let cs: Vec<char> = l.chars().collect(); for mx in 0..mw { g[ry * mw + mx] = cs.get(mx * 2) == Some(&'\u{2588}') || cs.get(mx * 2 + 1) == Some(&'\u{2588}'); } }
        (mw, mh, g)
    } else {
        let (rw, rh) = (mc, lines.len() * 2); let mut g = vec![false; rw * rh];
        for (ry, l) in lines.iter().enumerate() { for (rx, c) in l.chars().enumerate() { let (t, b) = match c { '\u{2588}' => (true, true), '\u{2580}' => (true, false), '\u{2584}' => (false, true), _ => (false, false) }; g[ry * 2 * rw + rx] = t; g[(ry * 2 + 1) * rw + rx] = b; } }
        (rw, rh, g)
    };
    let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0usize, 0usize);
    for y in 0..ch { for x in 0..cw { if dark[y * cw + x] { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1); } } }
    if x1 <= x0 || y1 <= y0 { return None; }
    let (mw, mh, q) = (x1 - x0, y1 - y0, 4usize); let (w, h) = (mw + q * 2, mh + q * 2);
    let mut rgba = vec![255u8; w * h * 4];
    for y in 0..mh { for x in 0..mw { if dark[(y0 + y) * cw + (x0 + x)] { let i = ((y + q) * w + (x + q)) * 4; rgba[i] = 0; rgba[i+1] = 0; rgba[i+2] = 0; rgba[i+3] = 255; } } }
    Some(ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}
fn find_largest_video(dir: &Path) -> Option<PathBuf> {
    let (mut best, mut stack): (Option<(u64, PathBuf)>, Vec<PathBuf>) = (None, vec![dir.to_path_buf()]);
    while let Some(d) = stack.pop() { if let Ok(rd) = fs::read_dir(&d) { for e in rd.flatten() { let p = e.path(); if p.is_dir() { stack.push(p); } else if p.is_file() && is_video_file(&p) { let sz = e.metadata().map(|m| m.len()).unwrap_or(0); if best.as_ref().map(|(b, _)| sz > *b).unwrap_or(true) { best = Some((sz, p)); } } } } }
    best.map(|(_, p)| p)
}
fn safe_title_stem(t: &str) -> String {
    let s: String = t.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let (mut o, mut pu) = (String::new(), false);
    for ch in s.trim_matches('_').chars() { if ch == '_' { if !pu { o.push('_'); pu = true; } } else { o.push(ch); pu = false; } if o.len() >= 34 { break; } }
    if o.is_empty() { "wallpaper".into() } else { o }
}
fn strip_ansi(s: &str) -> String { let mut o = String::with_capacity(s.len()); let mut cs = s.chars(); while let Some(c) = cs.next() { if c == '\x1b' { for n in cs.by_ref() { if n.is_ascii_alphabetic() { break; } } } else { o.push(c); } } o }
fn extract_percent(l: &str) -> Option<String> { let i = l.find('%')?; let st = l[..i].rfind(|c: char| !(c.is_ascii_digit() || c == '.')).map(|k| k + 1).unwrap_or(0); let n = &l[st..i]; if !n.is_empty() && n.chars().next().unwrap().is_ascii_digit() { Some(format!("{}%", n)) } else { None } }
fn hex_val(b: u8) -> Option<u8> { match b { b'0'..=b'9' => Some(b - b'0'), b'a'..=b'f' => Some(b - b'a' + 10), b'A'..=b'F' => Some(b - b'A' + 10), _ => None } }
fn url_decode(s: &str) -> String {
    let (bs, mut out, mut i) = (s.as_bytes(), Vec::with_capacity(s.len()), 0);
    while i < bs.len() { if bs[i] == b'%' && i + 2 < bs.len() { if let (Some(h), Some(l)) = (hex_val(bs[i+1]), hex_val(bs[i+2])) { out.push((h << 4) | l); i += 3; continue; } } else if bs[i] == b'+' { out.push(b' '); i += 1; continue; } out.push(bs[i]); i += 1; }
    String::from_utf8_lossy(&out).to_string()
}
fn sanitize_filename(raw: &str) -> Option<String> {
    let base = Path::new(&url_decode(raw)).file_name()?.to_string_lossy().to_string();
    let clean: String = base.chars().filter(|c| !matches!(c, '/' | '\\' | '\0' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let clean = clean.trim().to_string(); if clean.is_empty() || !is_video_file(Path::new(&clean)) { None } else { Some(clean) }
}
fn extract_query_param(t: &str, k: &str) -> Option<String> { let (_, q) = t.split_once('?')?; for p in q.split('&') { if let Some((pk, pv)) = p.split_once('=') { if pk == k { return Some(pv.to_string()); } } } None }

const UPLOAD_HTML: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>LiveWall</title><style>body{margin:0;font-family:system-ui,sans-serif;background:#181715;color:#efece6;display:flex;justify-content:center;padding:28px}.wrap{width:100%;max-width:520px}h1{font-size:22px;margin:0 0 4px}p{color:#9a958c;font-size:14px;margin:0 0 20px}#drop{border:1.5px dashed #4a4842;border-radius:8px;padding:34px 16px;text-align:center;cursor:pointer;background:#23221f}input{display:none}button{background:#efece6;color:#181715;border:0;border-radius:4px;padding:5px 10px;cursor:pointer;font-size:12px}#prog{margin:12px 0;font-size:13px;min-height:18px}ul{list-style:none;padding:0;margin:0}li{display:flex;justify-content:space-between;align-items:center;padding:10px 0;border-bottom:1px solid #383631;font-size:14px}</style></head><body><div class="wrap"><h1>LiveWall</h1><p>Send MP4, WEBM, MOV, or MKV videos directly to your handheld.</p><div id="drop">Click or drop videos here<input id="f" type="file" multiple accept=".mp4,.webm,.mov,.mkv,.m4v"></div><div id="prog"></div><ul id="list"></ul></div><script>const d=document.getElementById('drop'),f=document.getElementById('f'),p=document.getElementById('prog'),l=document.getElementById('list');d.onclick=()=>f.click();d.ondragover=e=>e.preventDefault();d.ondrop=e=>{e.preventDefault();up(e.dataTransfer.files)};f.onchange=()=>up(f.files);async function rf(){const a=await(await fetch('/list')).json();l.innerHTML=a.map(x=>`<li><span>${x.name} <small style="color:#9a958c">(${(x.size/1048576).toFixed(1)} MB)</small></span><button onclick="dl('${encodeURIComponent(x.name)}')">Delete</button></li>`).join('')||'<li style="color:#9a958c">No videos yet.</li>'}async function dl(n){await fetch('/delete?name='+n,{method:'DELETE'});rf()}function one(x){return new Promise(r=>{const h=new XMLHttpRequest();h.open('PUT','/upload?name='+encodeURIComponent(x.name));h.upload.onprogress=e=>{if(e.lengthComputable)p.textContent=x.name+': '+Math.round(e.loaded*100/e.total)+'%'};h.onload=()=>{p.textContent='Added '+x.name;r()};h.send(x)})}async function up(fs){for(const x of fs)await one(x);rf()}rf();</script></body></html>"#;

fn send_http(s: &mut TcpStream, st: &str, ct: &str, body: &[u8]) { let h = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", st, ct, body.len()); let _ = s.write_all(h.as_bytes()); let _ = s.write_all(body); let _ = s.flush(); }
fn handle_http_client(mut stream: TcpStream, videos_dir: PathBuf, tx: mpsc::Sender<WorkerMsg>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let Ok(cl) = stream.try_clone() else { return; }; let mut rd = BufReader::new(cl); let mut first = String::new();
    if rd.read_line(&mut first).unwrap_or(0) == 0 { return; }
    let parts: Vec<&str> = first.trim().split_whitespace().collect(); if parts.len() < 2 { return; }
    let (m, t, mut clen) = (parts[0], parts[1], 0u64);
    loop { let mut l = String::new(); if rd.read_line(&mut l).unwrap_or(0) == 0 || l == "\r\n" || l == "\n" { break; } if let Some((k, v)) = l.split_once(':') { if k.trim().eq_ignore_ascii_case("content-length") { clen = v.trim().parse().unwrap_or(0); } } }
    if m == "GET" && t == "/" { send_http(&mut stream, "200 OK", "text/html; charset=utf-8", UPLOAD_HTML.as_bytes()); }
    else if m == "GET" && t == "/list" { let items: Vec<serde_json::Value> = scan_videos(&videos_dir).into_iter().map(|v| serde_json::json!({"name": v.name, "size": v.size_bytes})).collect(); send_http(&mut stream, "200 OK", "application/json", &serde_json::to_vec(&items).unwrap_or_default()); }
    else if m == "DELETE" && t.starts_with("/delete") { if let Some(s) = extract_query_param(t, "name").and_then(|n| sanitize_filename(&n)) { let _ = fs::remove_file(videos_dir.join(s)); let _ = tx.send(WorkerMsg::RefreshNeeded); send_http(&mut stream, "200 OK", "text/plain", b"ok"); } else { send_http(&mut stream, "400 Bad Request", "text/plain", b"bad"); } }
    else if m == "PUT" && t.starts_with("/upload") {
        let Some(safe) = extract_query_param(t, "name").and_then(|n| sanitize_filename(&n)) else { send_http(&mut stream, "400 Bad Request", "text/plain", b"bad type"); return; };
        let _ = fs::create_dir_all(&videos_dir); let (dst, tmp) = (videos_dir.join(&safe), videos_dir.join(format!("{}.part", safe)));
        let Ok(mut f) = fs::File::create(&tmp) else { send_http(&mut stream, "500 Internal Server Error", "text/plain", b"err"); return; };
        let (mut rem, mut buf) = (clen, vec![0u8; 65536]);
        while rem > 0 { let w = (rem as usize).min(buf.len()); match rd.read(&mut buf[..w]) { Ok(0) => break, Ok(n) => { if f.write_all(&buf[..n]).is_err() { let _ = fs::remove_file(&tmp); send_http(&mut stream, "500 Internal Server Error", "text/plain", b"full"); return; } rem -= n as u64; } Err(_) => { let _ = fs::remove_file(&tmp); send_http(&mut stream, "500 Internal Server Error", "text/plain", b"err"); return; } } }
        let _ = f.flush(); drop(f); let _ = fs::rename(&tmp, &dst); let _ = tx.send(WorkerMsg::RefreshNeeded); send_http(&mut stream, "200 OK", "text/plain", b"ok");
    } else { send_http(&mut stream, "404 Not Found", "text/plain", b"404"); }
}
struct LiveWallApp {
    app_dir: PathBuf, screen_w: u32, screen_h: u32, videos_dir: PathBuf, thumbs_dir: PathBuf, cache_dir: PathBuf, data_dir: PathBuf,
    state_path: PathBuf, settings_path: PathBuf, steam_user_path: PathBuf,
    videos: Vec<VideoItem>, selected_video: usize, local_sort: LocalSort, local_desc: bool, ws_local_sort: WsSortLocal, tab: Tab, meta_cache: HashMap<PathBuf, VideoMeta>,
    preview_path: Option<PathBuf>, preview_tex: Vec<TextureHandle>, preview_idx: usize, last_frame_at: Instant,
    auto_palette: ThemePalette, settings: AppSettings, show_guide: bool, busy: bool, status: String, active: ActiveState,
    confirm_delete: bool, confirm_reset: bool, upload_running: Arc<AtomicBool>, upload_ip: String, opt_running: Arc<AtomicBool>,
    steam_user: Option<String>, ws_query: String, ws_page: u32, ws_subpage: usize, ws_scroll_gen: u64, ws_loading: bool,
    ws_items: Vec<WorkshopItem>, ws_selected: usize, ws_detail_open: bool, ws_mode_subs: bool, ws_mode_free: bool, ws_show_filters: bool,
    ws_sort: String, ws_days: String, ws_kind: String, ws_res_filter: String, ws_max_mb: u64, ws_tags: HashSet<String>, ws_auto_shrink: bool, ws_age_everyone: bool, ws_age_questionable: bool, ws_age_mature: bool, ws_append: bool, ws_has_more: bool,
    ws_thumbs: HashMap<String, TextureHandle>, ws_thumb_started: HashSet<String>,
    dl_active: Option<WorkshopItem>, dl_queue: VecDeque<WorkshopItem>, dl_pct: f32, dl_stage: String,
    dl_history: Vec<DlHistoryItem>, dl_cancel: Arc<AtomicBool>,
    qr_active: bool, web_qr_mode: bool, qr_tex: Option<TextureHandle>, qr_child: Arc<Mutex<Option<Child>>>,
    tx: mpsc::Sender<WorkerMsg>, rx: mpsc::Receiver<WorkerMsg>, loading_preview: Arc<Mutex<Option<PathBuf>>>, live_gen: Arc<AtomicU64>, live_frame: Arc<Mutex<Option<(u64, ColorImage)>>>, live_child: Arc<Mutex<Option<Child>>>,
}

impl LiveWallApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app_dir_f = detect_app_dir();
        if let Ok(fb) = fs::read(app_dir_f.join("assets/fallback.ttf")) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("cjk".to_owned(), Arc::new(egui::FontData::from_owned(fb)));
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) { fam.push("cjk".to_owned()); }
            if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) { fam.push("cjk".to_owned()); }
            cc.egui_ctx.set_fonts(fonts);
        }
        let app_dir = detect_app_dir(); let (screen_w, screen_h) = detect_device_screen();
        let (videos_dir, thumbs_dir, cache_dir, data_dir) = (app_dir.join("videos"), app_dir.join("thumbs"), app_dir.join("cache"), app_dir.join("data"));
        let (state_path, settings_path, steam_user_path) = (data_dir.join("state.json"), data_dir.join("settings.json"), data_dir.join("steam_user.txt"));
        for d in [&videos_dir, &thumbs_dir, &cache_dir, &data_dir] { let _ = fs::create_dir_all(d); }
        let status = match ensure_livewall_base_theme(&app_dir, screen_w, screen_h, false) { Ok(_) => "Ready.".into(), Err(e) => format!("Theme error: {}", e) };
        let active: ActiveState = fs::read_to_string(&state_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let settings: AppSettings = fs::read_to_string(&settings_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let steam_user = fs::read_to_string(&steam_user_path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let videos = scan_videos(&videos_dir); let (tx, rx) = mpsc::channel();
        let mut app = Self {
            app_dir, screen_w, screen_h, videos_dir, thumbs_dir, cache_dir, data_dir, state_path, settings_path, steam_user_path,
            videos, selected_video: 0, local_sort: LocalSort::Newest, local_desc: true, ws_local_sort: WsSortLocal::Steam, tab: Tab::Wallpapers, meta_cache: HashMap::new(), preview_path: None, preview_tex: Vec::new(), preview_idx: 0, last_frame_at: Instant::now(),
            auto_palette: ThemePalette::neutral(), settings, show_guide: true, busy: false, status, active, confirm_delete: false, confirm_reset: false,
            upload_running: Arc::new(AtomicBool::new(false)), upload_ip: detect_local_ip(), opt_running: Arc::new(AtomicBool::new(false)), steam_user,
            ws_query: String::new(), ws_page: 1, ws_subpage: 0, ws_scroll_gen: 0, ws_loading: false, ws_items: Vec::new(), ws_selected: 0, ws_detail_open: false, ws_mode_subs: false, ws_mode_free: false, ws_show_filters: false,
            ws_sort: "trend".into(), ws_days: "7".into(), ws_kind: "Both".into(), ws_res_filter: String::new(), ws_max_mb: 0, ws_tags: HashSet::new(), ws_auto_shrink: true, ws_age_everyone: true, ws_age_questionable: false, ws_age_mature: false, ws_append: false, ws_has_more: true,
            ws_thumbs: HashMap::new(), ws_thumb_started: HashSet::new(),
            dl_active: None, dl_queue: VecDeque::new(), dl_pct: 0.0, dl_stage: String::new(), dl_history: Vec::new(), dl_cancel: Arc::new(AtomicBool::new(false)),
            qr_active: false, web_qr_mode: false, qr_tex: None, qr_child: Arc::new(Mutex::new(None)),
            tx, rx, loading_preview: Arc::new(Mutex::new(None)), live_gen: Arc::new(AtomicU64::new(0)), live_frame: Arc::new(Mutex::new(None)), live_child: Arc::new(Mutex::new(None)),
        };
        sync_grid_logos(&app.app_dir, app.settings.games_layout, app.screen_w, app.screen_h); app.sort_videos(); app.request_selected_preview(); app.start_auto_optimize(); app
    }
    fn current_crop(&self) -> f32 {
        self.videos.get(self.selected_video)
            .and_then(|v| self.settings.per_video_crop.get(&v.name).copied())
            .unwrap_or(0.5)
            .clamp(0.0, 1.0)
    }
    fn set_current_crop(&mut self, val: f32) {
        let v = val.clamp(0.0, 1.0);
        self.settings.crop_pos = v;
        if let Some(item) = self.videos.get(self.selected_video) {
            self.settings.per_video_crop.insert(item.name.clone(), v);
        }
        self.save_settings();
    }
    fn save_settings(&self) { if let Ok(j) = serde_json::to_string_pretty(&self.settings) { let _ = fs::write(&self.settings_path, j); } }
    fn effective_palette(&self) -> ThemePalette { ThemePalette::from_preset(self.settings.palette, self.auto_palette) }
    fn skin(&self) -> UiSkin { UiSkin::dark() }
    fn apply_skin_visuals(&self, ctx: &egui::Context, sk: UiSkin) {
        let mut v = egui::Visuals::dark();
        v.panel_fill = sk.bg; v.window_fill = sk.surface; v.override_text_color = Some(sk.ink);
        v.widgets.inactive.bg_fill = sk.surface; v.widgets.inactive.bg_stroke = Stroke::new(1.0, sk.rule);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, sk.ink); v.widgets.inactive.corner_radius = CornerRadius::same(4);
        v.widgets.hovered.bg_fill = sk.rule; v.widgets.hovered.bg_stroke = Stroke::new(1.0, sk.muted);
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, sk.ink); v.widgets.hovered.corner_radius = CornerRadius::same(4);
        v.widgets.active.bg_fill = sk.sel_bg; v.widgets.active.fg_stroke = Stroke::new(1.0, sk.sel_fg);
        v.widgets.active.corner_radius = CornerRadius::same(4);
        v.selection.bg_fill = sk.sel_bg; v.selection.stroke = Stroke::new(1.0, sk.sel_fg);
        ctx.set_visuals(v);
    }
    fn sort_videos(&mut self) {
        let cur = self.videos.get(self.selected_video).map(|v| v.name.clone());
        let desc = self.local_desc;
        match self.local_sort {
            LocalSort::Name => self.videos.sort_by(|a, b| if desc { b.name.to_lowercase().cmp(&a.name.to_lowercase()) } else { a.name.to_lowercase().cmp(&b.name.to_lowercase()) }),
            LocalSort::Newest => self.videos.sort_by(|a, b| if desc { b.modified_secs.cmp(&a.modified_secs) } else { a.modified_secs.cmp(&b.modified_secs) }),
            LocalSort::Size => self.videos.sort_by(|a, b| if desc { b.size_bytes.cmp(&a.size_bytes) } else { a.size_bytes.cmp(&b.size_bytes) }),
        }
        if let Some(n) = cur { self.selected_video = self.videos.iter().position(|v| v.name == n).unwrap_or(0); }
    }
    fn sort_ws_items(&mut self) {
        match self.ws_local_sort {
            WsSortLocal::Steam => {}
            WsSortLocal::Smallest => self.ws_items.sort_by(|a, b| a.size.cmp(&b.size)),
            WsSortLocal::Largest => self.ws_items.sort_by(|a, b| b.size.cmp(&a.size)),
            WsSortLocal::Name => self.ws_items.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
        }
    }
    fn start_auto_optimize(&mut self) {
        if self.opt_running.load(Ordering::SeqCst) || self.videos.is_empty() { return; }
        let items = self.videos.clone();
        let ff_bin = ffmpeg_bin(&self.app_dir); let (tw, th) = (self.screen_w, self.screen_h);
        let flag = Arc::clone(&self.opt_running);
        flag.store(true, Ordering::SeqCst);
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut changed = 0usize;
            for it in items {
                let ext = it.path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                let m = probe_video(&it.path);
                let ok_already = is_already_optimized(&ext, &m, tw, th);
                if ok_already || m.width == 0 { continue; }
                let stem = it.path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let parent = it.path.parent().unwrap_or_else(|| Path::new("."));
                let final_p = parent.join(format!("{}.mp4", stem));
                let tmp_p = parent.join(format!("{}.opt_tmp.mp4", stem));
                let _ = tx.send(WorkerMsg::OptProgress(format!("Auto-optimizing {}...", it.name.chars().take(20).collect::<String>())));
                let mut cmd = Command::new(&ff_bin);
                cmd.args(["-y", "-nostdin", "-loglevel", "error", "-threads", "4", "-i"]).arg(&it.path)
                   .args(["-threads", "4", "-vf", &aspect_scale_vf(m.width, m.height, tw, th), "-pix_fmt", "yuv420p", "-an"]);
                if m.fps > 31.0 { cmd.args(["-r", "30"]); }
                let ok = cmd.args(["-c:v", "libx264", "-preset", "superfast", "-crf", "16", "-profile:v", "high", "-level", "4.0", "-movflags", "+faststart"])
                    .arg(&tmp_p).status().map(|s| s.success()).unwrap_or(false);
                if ok && tmp_p.is_file() {
                    if final_p != it.path { let _ = fs::remove_file(&it.path); }
                    let _ = fs::rename(&tmp_p, &final_p);
                    changed += 1;
                } else {
                    let _ = fs::remove_file(&tmp_p);
                }
            }
            flag.store(false, Ordering::SeqCst);
            if changed > 0 {
                let _ = Command::new("sync").status();
                let _ = tx.send(WorkerMsg::OptDone { msg: format!("Optimized {} video(s) to 640x480.", changed) });
            }
        });
    }
    fn refresh_videos(&mut self) {
        let pv = self.videos.get(self.selected_video).map(|v| v.name.clone()); self.videos = scan_videos(&self.videos_dir);
        if let Some(n) = pv { self.selected_video = self.videos.iter().position(|v| v.name == n).unwrap_or(0); }
        self.sort_videos(); self.confirm_delete = false; self.request_selected_preview();
    }
    fn stop_live_preview(&mut self) {
        self.live_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(mut c) = self.live_child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        *self.live_frame.lock().unwrap() = None;
    }
    fn request_selected_preview(&mut self) {
        self.settings.crop_pos = self.current_crop();
        let Some(item) = self.videos.get(self.selected_video).cloned() else {
            self.stop_live_preview();
            self.preview_path = None;
            self.preview_tex.clear();
            return;
        };
        if self.preview_path.as_ref() == Some(&item.path) && self.live_child.lock().unwrap().is_some() {
            return;
        }
        self.stop_live_preview();
        self.preview_path = Some(item.path.clone());
        self.preview_tex.clear();
        self.preview_idx = 0;

        let my_gen = self.live_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let gen_ref = Arc::clone(&self.live_gen);
        let frame_box = Arc::clone(&self.live_frame);
        let child_box = Arc::clone(&self.live_child);
        let tx = self.tx.clone();
        let ff_bin = ffmpeg_bin(&self.app_dir);
        let cached_meta = self.meta_cache.get(&item.path).cloned();

        thread::spawn(move || {
            let meta = match cached_meta {
                Some(m) if m.width > 0 && m.height > 0 => m,
                _ => {
                    let m = probe_video(&item.path);
                    let _ = tx.send(WorkerMsg::MetaLoaded { path: item.path.clone(), meta: m.clone() });
                    m
                }
            };
            if gen_ref.load(Ordering::SeqCst) != my_gen { return; }

            // Sharp crisp live resolution (preserving full 16:9 / 9:16 aspect ratio for Crop pan!)
            let (pw, ph): (u32, u32) = if meta.width > 0 && meta.height > 0 {
                let ar = meta.width as f32 / meta.height as f32;
                if ar >= 1.0 {
                    let h = 240u32;
                    let w = (((h as f32 * ar).round() as u32) / 2 * 2).clamp(240, 480);
                    (w, h)
                } else {
                    let w = 240u32;
                    let h = (((w as f32 / ar).round() as u32) / 2 * 2).clamp(240, 426);
                    (w, h)
                }
            } else {
                (320, 240)
            };

            let vf = format!("scale={pw}:{ph}:flags=bicubic");
            let Ok(mut ch) = Command::new(&ff_bin)
                .args(["-nostdin", "-loglevel", "error", "-threads", "2", "-stream_loop", "-1", "-re", "-i"])
                .arg(&item.path)
                .args(["-vf", &vf, "-r", "15", "-an", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            else { return; };

            let Some(mut out) = ch.stdout.take() else { let _ = ch.kill(); return; };
            {
                let mut g = child_box.lock().unwrap();
                if gen_ref.load(Ordering::SeqCst) != my_gen { let _ = ch.kill(); let _ = ch.wait(); return; }
                *g = Some(ch);
            }

            let frame_bytes = (pw * ph * 4) as usize;
            let mut buf = vec![0u8; frame_bytes];
            let mut sent_pal = false;
            while gen_ref.load(Ordering::SeqCst) == my_gen {
                if out.read_exact(&mut buf).is_err() { break; }
                if gen_ref.load(Ordering::SeqCst) != my_gen { break; }
                let img = ColorImage::from_rgba_unmultiplied([pw as usize, ph as usize], &buf);
                if !sent_pal {
                    sent_pal = true;
                    let _ = tx.send(WorkerMsg::LiveAutoPal { epoch: my_gen, pal: compute_auto_palette(&img) });
                }
                *frame_box.lock().unwrap() = Some((my_gen, img));
            }
            if let Some(mut c) = child_box.lock().unwrap().take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        });
    }
    fn start_free_search(&mut self, page: u32, append: bool) {
        if self.ws_loading { return; }
        self.ws_loading = true; self.ws_mode_free = true; self.ws_mode_subs = false; self.ws_show_filters = false; self.ws_append = append; self.ws_page = page.max(1);
        if !append { self.ws_detail_open = false; self.ws_items.clear(); self.ws_scroll_gen = self.ws_scroll_gen.wrapping_add(1); }
        let (q, h, tx, pg) = (self.ws_query.trim().to_string(), self.app_dir.join("tools/workshop_helper.py"), self.tx.clone(), self.ws_page);
        self.status = if append { format!("Loading more free wallpapers (p{})...", pg) } else if q.is_empty() { "Loading free catalog...".into() } else { format!("Searching free \"{}\"...", q) };
        thread::spawn(move || {
            match Command::new("python3").arg(&h).args(["free_search", &q, &pg.to_string()]).output() {
                Ok(o) => {
                    if let Ok(items) = serde_json::from_str::<Vec<WorkshopItem>>(&String::from_utf8_lossy(&o.stdout)) {
                        let _ = tx.send(WorkerMsg::WsResults { ok: o.status.success() || !items.is_empty(), items, err: String::from_utf8_lossy(&o.stderr).trim().into(), page: pg, append });
                    } else { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: "Parse error".into(), page: pg, append }); }
                }
                Err(e) => { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: format!("{}", e), page: pg, append }); }
            }
        });
    }
    fn start_ws_search(&mut self, page: u32, append: bool) {
        if self.ws_loading { return; }
        self.ws_loading = true; self.ws_mode_free = false; self.ws_mode_subs = false; self.ws_append = append; self.ws_page = page.max(1);
        if !append { self.ws_detail_open = false; self.ws_items.clear(); self.ws_scroll_gen = self.ws_scroll_gen.wrapping_add(1); }
        let (q, h, dd, tx, pg) = (self.ws_query.trim().to_string(), self.app_dir.join("tools/workshop_helper.py"), self.data_dir.clone(), self.tx.clone(), self.ws_page);
        let (srt, dys, rf, mb, knd) = (self.ws_sort.clone(), self.ws_days.clone(), self.ws_res_filter.clone(), self.ws_max_mb.to_string(), self.ws_kind.clone());
        let mut req_tags: Vec<String> = self.ws_tags.iter().cloned().collect();
        let mut excl_tags: Vec<String> = Vec::new();
        if !self.ws_age_everyone { excl_tags.push("Everyone".into()); }
        if !self.ws_age_questionable { excl_tags.push("Questionable".into()); }
        if !self.ws_age_mature { excl_tags.push("Mature".into()); }
        // If user ONLY toggled Mature (+18), explicitly require Mature for laser-accurate results
        if self.ws_age_mature && !self.ws_age_everyone && !self.ws_age_questionable { req_tags.push("Mature".into()); }
        let tgs = req_tags.join(",");
        let exs = excl_tags.join(",");
        self.status = if append { format!("Loading more (page {})...", pg) } else if q.is_empty() { "Loading wallpapers...".into() } else { format!("Searching \"{}\"...", q) };
        thread::spawn(move || {
            match Command::new("python3").arg(&h).args(["search", &dd.to_string_lossy(), &q, &pg.to_string(), &srt, &dys, &rf, &mb, &tgs, &exs, &knd]).output() {
                Ok(o) => {
                    if let Ok(items) = serde_json::from_str::<Vec<WorkshopItem>>(&String::from_utf8_lossy(&o.stdout)) {
                        let _ = tx.send(WorkerMsg::WsResults { ok: o.status.success() || !items.is_empty(), items, err: String::from_utf8_lossy(&o.stderr).trim().into(), page: pg, append });
                    } else { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: "Parse error".into(), page: pg, append }); }
                }
                Err(e) => { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: format!("{}", e), page: pg, append }); }
            }
        });
    }
    fn start_ws_subs(&mut self, page: u32, append: bool) {
        if self.ws_loading { return; }
        self.ws_loading = true; self.ws_mode_free = false; self.ws_mode_subs = true; self.ws_append = append; self.ws_show_filters = false; self.ws_page = page.max(1);
        if !append { self.ws_detail_open = false; self.ws_items.clear(); self.ws_scroll_gen = self.ws_scroll_gen.wrapping_add(1); }
        let (h, dd, tx, pg) = (self.app_dir.join("tools/workshop_helper.py"), self.data_dir.clone(), self.tx.clone(), self.ws_page);
        self.status = if append { "Loading more subscriptions...".into() } else { "Loading your Steam subscriptions...".into() };
        thread::spawn(move || {
            match Command::new("python3").arg(&h).args(["subs", &dd.to_string_lossy(), &pg.to_string()]).output() {
                Ok(o) => {
                    let es = String::from_utf8_lossy(&o.stderr).to_string();
                    if es.contains("NEED_WEB_QR") || o.status.code() == Some(2) { let _ = tx.send(WorkerMsg::WebQrNeedLogin); return; }
                    if let Ok(items) = serde_json::from_str::<Vec<WorkshopItem>>(&String::from_utf8_lossy(&o.stdout)) {
                        let _ = tx.send(WorkerMsg::WsResults { ok: true, items, err: String::new(), page: pg, append });
                    } else { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: "Could not read subscriptions".into(), page: pg, append }); }
                }
                Err(e) => { let _ = tx.send(WorkerMsg::WsResults { ok: false, items: vec![], err: format!("{}", e), page: pg, append }); }
            }
        });
    }
    fn fetch_visible_ws_thumbs(&mut self, items: &[WorkshopItem]) {
        let (mut todo, mut cached) = (Vec::new(), Vec::new());
        for it in items {
            if it.thumb.is_empty() || self.ws_thumbs.contains_key(&it.id) || self.ws_thumb_started.contains(&it.id) { continue; }
            self.ws_thumb_started.insert(it.id.clone());
            let op = self.thumbs_dir.join(format!("ws_{}.jpg", it.id));
            if op.is_file() { cached.push((it.id.clone(), op)); } else { todo.push((it.id.clone(), it.thumb.clone(), op.to_string_lossy().to_string())); }
        }
        if !cached.is_empty() { let tx = self.tx.clone(); thread::spawn(move || { for (id, op) in cached { if let Some(im) = decode_image_file(&op) { let _ = tx.send(WorkerMsg::WsThumb { id, img: im }); } } }); }
        if !todo.is_empty() {
            let (h, td, tx) = (self.app_dir.join("tools/workshop_helper.py"), self.thumbs_dir.clone(), self.tx.clone());
            thread::spawn(move || {
                let pl = serde_json::to_string(&todo).unwrap_or_else(|_| "[]".into());
                let Ok(mut ch) = Command::new("python3").arg(&h).arg("batch").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return; };
                if let Some(mut si) = ch.stdin.take() { let _ = si.write_all(pl.as_bytes()); }
                if let Some(so) = ch.stdout.take() { for lr in BufReader::new(so).lines() { if let Ok(wid) = lr { let wid = wid.trim().to_string(); if !wid.is_empty() { if let Some(im) = decode_image_file(&td.join(format!("ws_{}.jpg", wid))) { let _ = tx.send(WorkerMsg::WsThumb { id: wid, img: im }); } } } } }
                let _ = ch.wait();
            });
        }
    }
    fn start_qr_login(&mut self) {
        let dd = self.app_dir.join("tools/DepotDownloader");
        if !dd.is_file() { self.status = "DepotDownloader missing.".into(); return; }
        self.cancel_qr_login();
        self.qr_active = true; self.web_qr_mode = false; self.qr_tex = None;
        self.status = "Connecting to Steam for QR code...".into();
        let helper_sync = self.app_dir.join("tools/workshop_helper.py");
        let (data_dir, tx, holder) = (self.data_dir.clone(), self.tx.clone(), Arc::clone(&self.qr_child));
        thread::spawn(move || {
            let Ok(mut ch) = Command::new(&dd)
                .env("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "1")
                .env("HOME", &data_dir).env("XDG_CONFIG_HOME", &data_dir).env("XDG_DATA_HOME", &data_dir)
                .args(["-qr", "-remember-password", "-app", "431960", "-pubfile", "973101892", "-manifest-only"])
                .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else {
                    let _ = tx.send(WorkerMsg::QrDone { ok: false, user: String::new(), msg: "Could not start Steam sign-in.".into() });
                    return;
                };
            let sout = ch.stdout.take();
            *holder.lock().unwrap() = Some(ch);
            let (mut qb, mut user, mut logged_ok) = (Vec::new(), String::new(), false);
            if let Some(out) = sout {
                for lr in BufReader::new(out).lines() {
                    let Ok(raw) = lr else { break; };
                    let line = strip_ansi(&raw);
                    let tr = line.trim_end_matches(|c| c == '\r' || c == '\n');
                    if tr.chars().any(|c| matches!(c, '\u{2588}' | '\u{2580}' | '\u{2584}')) {
                        qb.push(tr.to_string());
                    } else {
                        if qb.len() >= 15 {
                            if let Some(im) = qr_lines_to_image(&qb) { let _ = tx.send(WorkerMsg::QrImage(im)); }
                        }
                        qb.clear();
                        if line.contains("Got session token") || line.contains("Done") || line.contains("manifest") || line.contains("Downloading") {
                            logged_ok = true;
                        }
                        if let Some(i) = line.find("-username ") {
                            if let Some(u) = line[i+10..].split_whitespace().next() {
                                if !u.is_empty() && u != "<username>" { user = u.to_string(); logged_ok = true; }
                            }
                        }
                    }
                }
                if qb.len() >= 15 {
                    if let Some(im) = qr_lines_to_image(&qb) { let _ = tx.send(WorkerMsg::QrImage(im)); }
                }
            }
            let exit_ok = holder.lock().unwrap().take().and_then(|mut c| c.wait().ok()).map(|s| s.success()).unwrap_or(false);
            if exit_ok || logged_ok || !user.is_empty() {
                if let Ok(so) = Command::new("python3").arg(&helper_sync).args(["sync_cookie", &data_dir.to_string_lossy()]).output() {
                    let s_out = String::from_utf8_lossy(&so.stdout).trim().to_string();
                    if let Some(u) = s_out.strip_prefix("OK ") {
                        if !u.trim().is_empty() { user = u.trim().to_string(); }
                    }
                }
                if user.is_empty() {
                    if let Ok(su) = fs::read_to_string(data_dir.join("steam_user.txt")) {
                        let su = su.trim().to_string();
                        if !su.is_empty() { user = su; }
                    }
                }
            }
            if !user.is_empty() {
                let _ = tx.send(WorkerMsg::QrDone { ok: true, user: user.clone(), msg: format!("Signed in as {}.", user) });
            } else {
                let _ = tx.send(WorkerMsg::QrDone { ok: false, user: String::new(), msg: "Sign-in canceled.".into() });
            }
        });
    }
    fn start_web_qr_login(&mut self) {
        self.cancel_qr_login(); self.qr_active = true; self.web_qr_mode = true; self.qr_tex = None; self.status = "Preparing subscriptions sign-in...".into();
        let (h, dd, tx, holder) = (self.app_dir.join("tools/workshop_helper.py"), self.data_dir.clone(), self.tx.clone(), Arc::clone(&self.qr_child));
        thread::spawn(move || {
            let Ok(mut ch) = Command::new("python3").arg(&h).args(["webqr", &dd.to_string_lossy()]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { let _ = tx.send(WorkerMsg::QrDone { ok: false, user: String::new(), msg: "Sign-in error.".into() }); return; };
            let sout = ch.stdout.take(); *holder.lock().unwrap() = Some(ch); let (mut ok, mut msg) = (false, String::new());
            if let Some(out) = sout {
                for lr in BufReader::new(out).lines() {
                    let Ok(l) = lr else { break; };
                    if let Some(u) = l.strip_prefix("QR_URL ") { if let Some(im) = url_to_qr_image(u.trim()) { let _ = tx.send(WorkerMsg::QrImage(im)); } }
                    else if let Some(a) = l.strip_prefix("WEB_OK ") { ok = true; msg = format!("Subscriptions linked ({}).", a.trim()); }
                    else if let Some(e) = l.strip_prefix("WEB_ERR ") { msg = format!("Sign-in error: {}", e.trim()); }
                }
            }
            let _ = holder.lock().unwrap().take().and_then(|mut c| c.wait().ok());
            let _ = tx.send(WorkerMsg::QrDone { ok, user: String::new(), msg: if msg.is_empty() { "Sign-in canceled.".into() } else { msg } });
        });
    }
    fn cancel_qr_login(&mut self) { self.qr_active = false; self.web_qr_mode = false; self.qr_tex = None; if let Some(mut c) = self.qr_child.lock().unwrap().take() { let _ = c.kill(); } }
    fn logout_steam(&mut self) {
        self.steam_user = None; let _ = fs::remove_file(&self.steam_user_path);
        let _ = fs::remove_file(self.data_dir.join("steam_cookie.txt")); let _ = fs::remove_dir_all(self.data_dir.join("IsolatedStorage"));
        self.status = "Signed out of Steam.".into();
    }
    fn enqueue_ws_download(&mut self, item: WorkshopItem) {
        if !is_free_item(&item) && self.steam_user.is_none() { self.status = "Sign in to Steam first.".into(); self.start_qr_login(); return; }
        if self.dl_active.as_ref().map(|a| a.id == item.id).unwrap_or(false) || self.dl_queue.iter().any(|q| q.id == item.id) { self.status = "Already in download queue.".into(); return; }
        self.dl_queue.push_back(item.clone());
        if self.dl_active.is_none() { self.start_next_queued(); } else { self.status = format!("Added to queue ({} waiting).", self.dl_queue.len()); }
    }
    fn start_next_queued(&mut self) {
        if self.dl_active.is_some() { return; }
        let Some(item) = self.dl_queue.pop_front() else { return; };
        let is_free = is_free_item(&item);
        let user = self.steam_user.clone().unwrap_or_default();
        if !is_free && user.is_empty() { self.dl_queue.clear(); self.status = "Sign in to Steam first.".into(); return; }
        let (tw, th) = (self.screen_w, self.screen_h);
        let helper_py = self.app_dir.join("tools/workshop_helper.py");
        let dd = self.app_dir.join("tools/DepotDownloader"); if !dd.is_file() { self.status = "DepotDownloader missing.".into(); return; }
        let sc_tool = self.app_dir.join("tools/scene_extract.py");
        let sb_bin = self.app_dir.join("tools/scene-baker");
        let we_assets = self.app_dir.join("assets/we_assets");
        let ff_bin = ffmpeg_bin(&self.app_dir);

        self.dl_cancel.store(false, Ordering::SeqCst); self.dl_active = Some(item.clone()); self.dl_pct = 0.0;
        self.dl_stage = "[1/2] Connecting to Steam CDN...".into();
        self.status = format!("{} ({})", self.dl_stage, item.title.chars().take(22).collect::<String>());
        let (shrink, ddir, vdir, tx, cf) = (true, self.data_dir.clone(), self.videos_dir.clone(), self.tx.clone(), Arc::clone(&self.dl_cancel));

        thread::spawn(move || {
            let tmp = ddir.join(format!("ws_tmp/{}", item.id)); let _ = fs::remove_dir_all(&tmp); let _ = fs::create_dir_all(&tmp);
            let ok = if is_free {
                let raw_p = tmp.join("free.mp4");
                let _ = tx.send(WorkerMsg::WsDownloadProgress(0.05, "[1/2] Downloading from free catalog...".into()));
                let Ok(mut fch) = Command::new("python3").arg(&helper_py).args(["free_dl", &item.page_url, &raw_p.to_string_lossy()])
                    .stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
                        let _ = fs::remove_dir_all(&tmp); let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg: "Free download spawn error.".into(), file_name: String::new() }); return;
                    };
                if let Some(so) = fch.stdout.take() {
                    for l in BufReader::new(so).lines().flatten() {
                        if cf.load(Ordering::Relaxed) { let _ = fch.kill(); break; }
                        if let Some(ps) = l.strip_prefix("PCT ") {
                            let v = ps.trim().parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                            let _ = tx.send(WorkerMsg::WsDownloadProgress((v / 100.0) * 0.50, format!("[1/2] Downloading free video: {:.0}%", v)));
                        }
                    }
                }
                let canceled = cf.load(Ordering::Relaxed);
                let succ = if canceled { let _ = fch.kill(); false } else { fch.wait().map(|s| s.success()).unwrap_or(false) && raw_p.is_file() };
                if !succ {
                    let _ = fs::remove_dir_all(&tmp);
                    let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg: if canceled { "Canceled.".into() } else { "Free download failed.".into() }, file_name: String::new() }); return;
                }
                true
            } else {
                let Ok(mut ch) = Command::new(&dd).env("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "1").env("HOME", &ddir).env("XDG_CONFIG_HOME", &ddir).env("XDG_DATA_HOME", &ddir)
                    .args(["-app", "431960", "-pubfile", &item.id, "-username", &user, "-remember-password", "-dir"]).arg(&tmp).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else {
                    let _ = fs::remove_dir_all(&tmp); let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg: "Could not start download.".into(), file_name: String::new() }); return;
                };
            let (mut last_err, mut need_login) = (String::new(), false);
            if let Some(out) = ch.stdout.take() {
                for lr in BufReader::new(out).lines() {
                    if cf.load(Ordering::Relaxed) { let _ = ch.kill(); break; }
                    let Ok(raw) = lr else { break; }; let line = strip_ansi(&raw);
                    if line.contains("Enter account password") { need_login = true; let _ = ch.kill(); break; }
                    if let Some(ps) = extract_percent(&line) {
                        let v = ps.trim_end_matches('%').parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                        let p = (v / 100.0) * 0.50; // Stage 1 accounts for 0..50% of overall task
                        let _ = tx.send(WorkerMsg::WsDownloadProgress(p, format!("[1/2] Downloading from Steam: {:.0}%", v)));
                    } else if line.contains("AccessDenied") || line.contains("InvalidPassword") || line.contains("failed") || line.contains("Error") {
                        last_err = line.trim().chars().take(54).collect();
                    }
                }
            }
            let canceled = cf.load(Ordering::Relaxed);
            let ok = if need_login || canceled { let _ = ch.kill(); false } else { ch.wait().map(|s| s.success()).unwrap_or(false) };
                if !ok {
                    let _ = fs::remove_dir_all(&tmp);
                    let msg = if canceled { "Canceled.".into() } else if need_login { "Session expired. Sign in again.".into() } else if last_err.is_empty() { "Download failed.".into() } else { last_err };
                    let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg, file_name: String::new() }); return;
                }
                true
            };
            let _ = ok;

            // Stage 2A: Direct Video found -> Optimize with frame-accurate progress
            if let Some(vid) = find_largest_video(&tmp) {
                let stem = safe_title_stem(&item.title);
                if shrink {
                    let dst = format!("{}_{}.mp4", stem, item.id); let out_p = vdir.join(&dst);
                    let meta = probe_video(&vid);
                    let dur = if meta.duration > 0.5 { meta.duration } else { 10.0 };
                    let ok_opt = if is_already_optimized("mp4", &meta, tw, th) {
                        let _ = tx.send(WorkerMsg::WsDownloadProgress(0.95, "[2/2] Copying verified 640x480 video...".into()));
                        Command::new("ffmpeg").args(["-y", "-nostdin", "-loglevel", "error", "-i"]).arg(&vid).args(["-c:v", "copy", "-an", "-movflags", "+faststart"]).arg(&out_p).status().map(|s| s.success()).unwrap_or(false)
                    } else {
                        let mut fc = Command::new(&ff_bin);
                        fc.args(["-y", "-nostdin", "-loglevel", "error", "-threads", "4", "-i"]).arg(&vid)
                          .args(["-threads", "4", "-vf", &aspect_scale_vf(meta.width, meta.height, tw, th), "-pix_fmt", "yuv420p", "-an"]);
                        if meta.fps > 31.0 { fc.args(["-r", "30"]); }
                        fc.args(["-c:v", "libx264", "-preset", "superfast", "-crf", "16", "-profile:v", "high", "-level", "4.0", "-movflags", "+faststart", "-progress", "pipe:1"]).arg(&out_p)
                          .stdout(Stdio::piped()).stderr(Stdio::null());
                        if let Ok(mut proc) = fc.spawn() {
                            if let Some(so) = proc.stdout.take() {
                                for l in BufReader::new(so).lines().flatten() {
                                    if cf.load(Ordering::Relaxed) { let _ = proc.kill(); break; }
                                    if let Some(us_str) = l.strip_prefix("out_time_us=") {
                                        if let Ok(us) = us_str.trim().parse::<f64>() {
                                            let cur_s = us / 1_000_000.0;
                                            let ratio = (cur_s / dur).clamp(0.0, 1.0) as f32;
                                            let overall = 0.50 + ratio * 0.48;
                                            let _ = tx.send(WorkerMsg::WsDownloadProgress(overall, format!("[2/2] H.264 Encode: {:.0}% ({:.1}s / {:.1}s)", ratio * 100.0, cur_s, dur)));
                                        }
                                    }
                                }
                            }
                            proc.wait().map(|s| s.success()).unwrap_or(false)
                        } else { false }
                    };
                    if ok_opt && out_p.is_file() {
                        let sz = fs::metadata(&out_p).map(|m| human_size(m.len())).unwrap_or_default();
                        let _ = fs::remove_dir_all(&tmp); let _ = Command::new("sync").status();
                        let _ = tx.send(WorkerMsg::WsDownloadDone { ok: true, msg: format!("Saved ({}).", sz), file_name: dst }); return;
                    }
                }
                let ext = vid.extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_ascii_lowercase();
                let dst = format!("{}_{}.{}", stem, item.id, ext);
                if fs::copy(&vid, vdir.join(&dst)).is_ok() {
                    let _ = fs::remove_dir_all(&tmp); let _ = Command::new("sync").status();
                    let _ = tx.send(WorkerMsg::WsDownloadDone { ok: true, msg: "Saved original video.".into(), file_name: dst }); return;
                }
            }

            // Stage 2B: Scene project found -> GPU scene-baker with real-time frame progress
            if sb_bin.is_file() && (tmp.join("scene.pkg").is_file() || tmp.join("scene.json").is_file() || tmp.join("project.json").is_file()) {
                if !we_assets.join("shaders").is_dir() && !user.is_empty() {
                    let fl_p = ddir.join("we_assets_filelist.txt");
                    let _ = fs::write(&fl_p, "regex:^assets/(shaders|effects|materials|quickeffects|scripts|models|particles|presets|zcompat)/\n");
                    let we_tmp = ddir.join("we_assets_tmp");
                    let _ = fs::remove_dir_all(&we_tmp); let _ = fs::create_dir_all(&we_tmp);
                    let _ = tx.send(WorkerMsg::WsDownloadProgress(0.50, "[1.5/2] First-time Scene setup (one-time ~80 MB)...".into()));
                    if let Ok(mut wch) = Command::new(&dd).env("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "1").env("HOME", &ddir).env("XDG_CONFIG_HOME", &ddir).env("XDG_DATA_HOME", &ddir)
                        .args(["-app", "431960", "-depot", "431961", "-os", "windows", "-username", &user, "-remember-password", "-filelist"]).arg(&fl_p).arg("-dir").arg(&we_tmp)
                        .stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
                        if let Some(wo) = wch.stdout.take() {
                            for lr in BufReader::new(wo).lines().flatten() {
                                if cf.load(Ordering::Relaxed) { let _ = wch.kill(); break; }
                                if let Some(ps) = extract_percent(&strip_ansi(&lr)) {
                                    let v = ps.trim_end_matches('%').parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                                    let _ = tx.send(WorkerMsg::WsDownloadProgress(0.50 + v * 0.001, format!("[1.5/2] One-time Scene setup: {:.0}%", v)));
                                }
                            }
                        }
                        if !cf.load(Ordering::Relaxed) && wch.wait().map(|s| s.success()).unwrap_or(false) {
                            let src_a = we_tmp.join("assets");
                            if src_a.is_dir() {
                                let _ = fs::create_dir_all(&we_assets);
                                for sub in ["shaders","effects","materials","quickeffects","scripts","models","particles","presets","zcompat"] {
                                    let sp = src_a.join(sub);
                                    if sp.is_dir() { let _ = copy_dir_recursive(&sp, &we_assets.join(sub)); }
                                }
                            }
                        }
                    }
                    let _ = fs::remove_dir_all(&we_tmp);
                    let _ = fs::remove_file(&fl_p);
                }
                let stem = safe_title_stem(&item.title);
                let dst = format!("{}_{}.mp4", stem, item.id);
                let out_p = vdir.join(&dst);
                let mut sc_cmd = Command::new(&sb_bin);
                sc_cmd.arg(&tmp).arg(&out_p);
                if we_assets.is_dir() { sc_cmd.arg(&we_assets); } else { sc_cmd.arg(""); }
                let log_f = fs::File::create("/tmp/lw_baker.log").ok(); sc_cmd.arg("12").arg(tw.to_string()).arg(th.to_string()).stdout(Stdio::piped()).stderr(log_f.map(Stdio::from).unwrap_or_else(Stdio::null));
                if let Ok(mut sch) = sc_cmd.spawn() {
                    if let Some(sout) = sch.stdout.take() {
                        for lr in BufReader::new(sout).lines().flatten() {
                            if cf.load(Ordering::Relaxed) { let _ = sch.kill(); break; }
                            if let Some(detail) = lr.strip_prefix("STAGE ") {
                                if let Some(ps) = extract_percent(&detail) {
                                    let v = ps.trim_end_matches('%').parse::<f32>().unwrap_or(0.0).clamp(0.0, 100.0);
                                    let overall = 0.50 + (v / 100.0) * 0.48;
                                    let _ = tx.send(WorkerMsg::WsDownloadProgress(overall, detail.to_string()));
                                }
                            }
                        }
                    }
                    let canceled_sc = cf.load(Ordering::Relaxed);
                    let ok_sc = if canceled_sc { let _ = sch.kill(); false } else { sch.wait().map(|s| s.success()).unwrap_or(false) };
                    if ok_sc && out_p.is_file() {
                        let sz = fs::metadata(&out_p).map(|m| human_size(m.len())).unwrap_or_default();
                        let _ = fs::remove_dir_all(&tmp); let _ = Command::new("sync").status();
                        let _ = tx.send(WorkerMsg::WsDownloadDone { ok: true, msg: format!("Scene baked ({}).", sz), file_name: dst });
                        return;
                    }
                    let _ = fs::remove_file(&out_p);
                    if canceled_sc {
                        let _ = fs::remove_dir_all(&tmp);
                        let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg: "Canceled.".into(), file_name: String::new() });
                        return;
                    }
                }
            }

            // Stage 2C: Fallback scene_extract.py (embedded video/gif/tex)
            if sc_tool.is_file() {
                let _ = tx.send(WorkerMsg::WsDownloadProgress(0.85, "[2/2] Extracting media from scene.pkg...".into()));
                let stem = safe_title_stem(&item.title);
                let dst = format!("{}_{}.mp4", stem, item.id);
                let out_p = vdir.join(&dst);
                if let Ok(o) = Command::new("python3").arg(&sc_tool).arg(&tmp).arg(&out_p).arg(tw.to_string()).arg(th.to_string()).output() {
                    let line = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if o.status.success() && out_p.is_file() {
                        let sz = fs::metadata(&out_p).map(|m| human_size(m.len())).unwrap_or_default();
                        let _ = fs::remove_dir_all(&tmp); let _ = Command::new("sync").status();
                        let _ = tx.send(WorkerMsg::WsDownloadDone { ok: true, msg: format!("Extracted ({}).", sz), file_name: dst });
                        return;
                    }
                }
            }

            let _ = fs::remove_dir_all(&tmp);
            let _ = tx.send(WorkerMsg::WsDownloadDone { ok: false, msg: "No usable video or scene inside.".into(), file_name: String::new() });
        });
    }

    fn toggle_upload_server(&mut self) {
        if self.upload_running.load(Ordering::SeqCst) || self.opt_running.load(Ordering::SeqCst) { self.upload_running.store(false, Ordering::SeqCst); self.status = "Wi-Fi uploader stopped.".into(); return; }
        self.upload_ip = detect_local_ip(); let flag = Arc::clone(&self.upload_running); flag.store(true, Ordering::SeqCst);
        let (vd, tx) = (self.videos_dir.clone(), self.tx.clone());
        thread::spawn(move || {
            let Ok(l) = TcpListener::bind(("0.0.0.0", UPLOAD_PORT)) else { flag.store(false, Ordering::SeqCst); return; }; let _ = l.set_nonblocking(true);
            while flag.load(Ordering::SeqCst) { match l.accept() { Ok((st, _)) => { let (vd2, tx2) = (vd.clone(), tx.clone()); thread::spawn(move || handle_http_client(st, vd2, tx2)); } Err(_) => thread::sleep(Duration::from_millis(80)) } }
        });
        self.status = format!("Open http://{}:{} in your browser.", self.upload_ip, UPLOAD_PORT);
    }
    fn start_apply(&mut self) {
        if self.busy { return; } let Some(it) = self.videos.get(self.selected_video).cloned() else { return; };
        if !self.settings.target_bg && !self.settings.target_screensaver { self.status = "Pick background or screensaver.".into(); return; }
        self.save_settings(); self.busy = true; let pal = self.effective_palette(); self.status = format!("Applying {}...", it.name);
        let (s, ad, cd, tx, tw, th) = (self.settings.clone(), self.app_dir.clone(), self.cache_dir.clone(), self.tx.clone(), self.screen_w, self.screen_h);
        thread::spawn(move || encode_and_apply(it, s, pal, ad, cd, tw, th, tx));
    }
    fn reset_base_theme(&mut self) {
        let keep_dark = self.settings.ui_dark; self.settings = AppSettings::default(); self.settings.ui_dark = keep_dark; self.save_settings();
        let pal = self.effective_palette();
        self.status = match ensure_livewall_base_theme(&self.app_dir, self.screen_w, self.screen_h, true).and_then(|d| write_livewall_inis(&d, &self.settings, pal, self.screen_w, self.screen_h)) { Ok(()) => "LiveWall theme reset.".into(), Err(e) => format!("Reset error: {}", e) };
    }
    fn poll_messages(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::PreviewFirst { path, img, auto_pal } => if self.preview_path.as_ref() == Some(&path) { self.auto_palette = auto_pal; self.preview_tex = vec![ctx.load_texture("pv0", img, TextureOptions::LINEAR)]; self.preview_idx = 0; self.last_frame_at = Instant::now(); },
                WorkerMsg::PreviewAnim { path, frames } => if self.preview_path.as_ref() == Some(&path) { self.preview_tex = frames.into_iter().enumerate().map(|(i, im)| ctx.load_texture(format!("pva{}", i), im, TextureOptions::LINEAR)).collect(); self.preview_idx = 0; self.last_frame_at = Instant::now(); },
                WorkerMsg::MetaLoaded { path, meta } => { self.meta_cache.insert(path, meta); }
                WorkerMsg::ApplyProgress(s) => { self.status = s; }
                WorkerMsg::ApplyDone { ok, msg, video_name } => { self.busy = false; self.status = msg; if ok { self.active = ActiveState { video_name }; if let Ok(j) = serde_json::to_string_pretty(&self.active) { let _ = fs::write(&self.state_path, j); } } }
                WorkerMsg::WsResults { ok, items, err, page, append } => {
                    self.ws_loading = false; self.ws_page = page; self.ws_has_more = !items.is_empty();
                    if append {
                        let existing: HashSet<String> = self.ws_items.iter().map(|x| x.id.clone()).collect();
                        for it in items { if !existing.contains(&it.id) { self.ws_items.push(it); } }
                    } else {
                        self.ws_subpage = 0; self.ws_selected = 0; self.ws_items = items;
                    }
                    self.sort_ws_items();
                    self.status = if ok { format!("{} wallpapers loaded.", self.ws_items.len()) } else { err };
                }
                WorkerMsg::WsThumb { id, img } => { self.ws_thumbs.insert(id.clone(), ctx.load_texture(format!("wt{}", id), img, TextureOptions::LINEAR)); }
                WorkerMsg::QrImage(im) => { self.qr_tex = Some(ctx.load_texture("qr", im, TextureOptions::NEAREST)); self.status = "Scan the QR code with Steam Mobile.".into(); }
                WorkerMsg::QrDone { ok, user, msg } => { let web = self.web_qr_mode; self.qr_active = false; self.web_qr_mode = false; self.qr_tex = None; self.status = msg; if ok && !user.is_empty() { let _ = fs::write(&self.steam_user_path, &user); self.steam_user = Some(user); } if ok { if web || self.ws_mode_subs { self.start_ws_subs(1, false); } else { self.start_ws_search(1, false); } } }
                WorkerMsg::WebQrNeedLogin => { self.ws_loading = false; self.start_qr_login(); }
                WorkerMsg::WsDownloadProgress(p, s) => { self.dl_pct = p; self.dl_stage = s.clone(); self.status = s; }
                WorkerMsg::WsDownloadDone { ok, msg, file_name } => { if let Some(d) = self.dl_active.take() { self.dl_history.insert(0, DlHistoryItem { item: d, ok, info: msg.clone() }); self.dl_history.truncate(20); } self.dl_pct = 0.0; self.dl_stage.clear(); self.status = msg; if ok { self.refresh_videos(); if let Some(idx) = self.videos.iter().position(|v| v.name == file_name) { self.selected_video = idx; self.request_selected_preview(); } } self.start_next_queued(); }
                WorkerMsg::RefreshNeeded => { self.refresh_videos(); self.start_auto_optimize(); }
                WorkerMsg::OptProgress(s) => { if self.dl_active.is_none() && !self.busy { self.status = s; } }
                WorkerMsg::OptDone { msg } => { self.refresh_videos(); self.status = msg; }
                WorkerMsg::LiveAutoPal { epoch, pal } => { if epoch == self.live_gen.load(Ordering::SeqCst) { self.auto_palette = pal; } }
            }
        }
    }
}
fn pill_choice(ui: &mut egui::Ui, sk: UiSkin, active: bool, label: &str) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).size(12.5).color(if active { sk.sel_fg } else { sk.ink }))
        .fill(if active { sk.sel_bg } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0, if active { sk.sel_bg } else { sk.rule }))
        .corner_radius(CornerRadius::same(4));
    ui.add(btn).clicked()
}

fn primary_btn(ui: &mut egui::Ui, sk: UiSkin, w: f32, h: f32, label: &str, disabled: bool) -> bool {
    let btn = egui::Button::new(egui::RichText::new(label).size(13.5).strong().color(if disabled { sk.muted } else { sk.sel_fg }))
        .fill(if disabled { sk.surface } else { sk.sel_bg })
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(4));
    ui.add_enabled_ui(!disabled, |ui| ui.add_sized(Vec2::new(w, h), btn).clicked()).inner
}

impl LiveWallApp {
    fn switch_tab(&mut self, t: Tab) {
        if self.tab != t {
            self.ws_detail_open = false;
            self.ws_show_filters = false;
            if self.qr_active && t != Tab::Workshop { self.cancel_qr_login(); }
        }
        self.tab = t;
        if t == Tab::Free && (!self.ws_mode_free || self.ws_items.is_empty()) && !self.ws_loading {
            self.start_free_search(1, false);
        } else if t == Tab::Workshop {
            if self.steam_user.is_none() {
                if !self.qr_active { self.start_qr_login(); }
            } else if (self.ws_mode_free || self.ws_items.is_empty()) && !self.ws_loading {
                self.start_ws_search(1, false);
            }
        }
    }
    fn draw_mockup(&self, p: &egui::Painter, r: Rect, pal: ThemePalette) {
        let (sx, sy) = (r.width() / 640.0, r.height() / 480.0);
        let cr = CornerRadius::same((self.settings.corner_radius as f32 * sx).max(2.0) as u8);
        let ca = self.settings.card_alpha;
        let fa = if ca == 0 { 140 } else { ca.saturating_add(70).min(235) };
        let (bc, fc, bf) = (pal.base_c32(ca), pal.focus_c32(fa), pal.border_c32(if self.settings.border_width == 0 { 0 } else { 235 }));
        if self.settings.show_status_bar {
            let tc = Color32::from_rgba_unmultiplied(pal.text[0], pal.text[1], pal.text[2], 235);
            p.text(Pos2::new(r.min.x + 8.0, r.min.y + 5.0), egui::Align2::LEFT_TOP, "12:45", egui::FontId::proportional(10.5), tc);
            p.text(Pos2::new(r.max.x - 8.0, r.min.y + 5.0), egui::Align2::RIGHT_TOP, "87%", egui::FontId::proportional(10.5), tc);
        }
        let bw_px = self.settings.border_width as f32;
        let bx = |x: f32, y: f32, w: f32, h: f32, f: bool| {
            let br = Rect::from_min_size(Pos2::new(r.min.x + x * sx, r.min.y + y * sy), Vec2::new(w * sx, h * sy));
            if (f && fa > 0) || (!f && ca > 0) { p.rect_filled(br, cr, if f { fc } else { bc }); }
            if f && bw_px > 0.0 { p.rect_stroke(br, cr, Stroke::new(bw_px, bf), StrokeKind::Inside); }
        };
        let draw_pill = |y_bottom: f32| {
            if self.settings.label_style != LabelStyle::Off {
                let pw = self.settings.label_style.width() as f32;
                let ph = self.settings.font_scale.pill_h() as f32;
                let pr = Rect::from_min_size(Pos2::new(r.min.x + (320.0 - pw * 0.5) * sx, r.min.y + (y_bottom - ph) * sy), Vec2::new(pw * sx, ph * sy));
                p.rect_filled(pr, cr, pal.base_c32(190));
                if bw_px > 0.0 { p.rect_stroke(pr, cr, Stroke::new(1.0, pal.border_c32(120)), StrokeKind::Inside); }
                p.text(pr.center(), egui::Align2::CENTER_CENTER, "Applications", egui::FontId::proportional((self.settings.font_scale.panel_sz() as f32 * sy).max(8.0)), Color32::from_rgba_unmultiplied(pal.text[0], pal.text[1], pal.text[2], 255));
            }
        };
        match self.settings.home_layout {
            HomeLayout::BottomDock => {
                let dy = if self.settings.show_footer { 362.0 } else { 398.0 };
                for i in 0..8 { bx(16.0 + i as f32 * 76.0 + 5.0, dy, 66.0, 62.0, i == 0); }
                draw_pill(dy - 10.0);
            }
            HomeLayout::Compact4x2 => {
                for i in 0..8 { bx(60.0 + (i % 4) as f32 * 130.0 + 9.0, 104.0 + (i / 4) as f32 * 124.0 + 9.0, 112.0, 104.0, i == 0); }
                draw_pill(424.0);
            }
            HomeLayout::SideRail => {
                for i in 0..5 { bx(14.0, 50.0 + i as f32 * 74.0, 64.0, 64.0, i == 0); }
                draw_pill(428.0);
            }
            HomeLayout::MinimalList => { for i in 0..7 { bx(16.0, 66.0 + i as f32 * 48.0, 260.0, 36.0, i == 0); } }
        }
    }

    fn draw_ui(&mut self, ctx: &egui::Context, root: &mut egui::Ui) {
        let sk = self.skin();
        self.apply_skin_visuals(ctx, sk);
        self.poll_messages(ctx);

        let mut want_tab: Option<Tab> = None;
        if !ctx.egui_wants_keyboard_input() {
            ctx.input(|i| {
                let order = [Tab::Wallpapers, Tab::Appearance, Tab::Free, Tab::Workshop, Tab::Downloads];
                let cur_i = order.iter().position(|&x| x == self.tab).unwrap_or(0);
                if i.key_pressed(egui::Key::PageUp) {
                    want_tab = Some(order[(cur_i + order.len() - 1) % order.len()]);
                } else if i.key_pressed(egui::Key::PageDown) {
                    want_tab = Some(order[(cur_i + 1) % order.len()]);
                }
                if i.key_pressed(egui::Key::Escape) {
                    if self.qr_active { self.cancel_qr_login(); }
                    else if self.ws_detail_open { self.ws_detail_open = false; }
                    else if self.ws_show_filters { self.ws_show_filters = false; }
                    else if self.tab != Tab::Wallpapers { self.tab = Tab::Wallpapers; }
                }
                if self.tab == Tab::Wallpapers {
                if i.key_pressed(egui::Key::ArrowUp) && self.selected_video > 0 { self.selected_video -= 1; self.confirm_delete = false; self.request_selected_preview(); }
                if i.key_pressed(egui::Key::ArrowDown) && self.selected_video + 1 < self.videos.len() { self.selected_video += 1; self.confirm_delete = false; self.request_selected_preview(); }
                }
            });
        }
        if let Some(nt) = want_tab.take() { self.switch_tab(nt); }
        if self.ws_loading || self.dl_active.is_some() || self.qr_active || self.busy || self.upload_running.load(Ordering::SeqCst) || self.opt_running.load(Ordering::SeqCst) {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        // Live 15fps real video preview management (active ONLY on Wallpapers tab & when not busy)
        if self.tab == Tab::Wallpapers && !self.busy && !self.videos.is_empty() {
            if self.live_child.lock().unwrap().is_none() {
                self.request_selected_preview();
            }
            let cur_g = self.live_gen.load(Ordering::SeqCst);
            let latest = self.live_frame.lock().unwrap().take();
            if let Some((g, img)) = latest {
                if g == cur_g {
                    if let Some(tex) = self.preview_tex.first_mut() {
                        if tex.size() == img.size {
                            tex.set(img, TextureOptions::LINEAR);
                        } else {
                            *tex = ctx.load_texture("live_pv", img, TextureOptions::LINEAR);
                        }
                    } else {
                        self.preview_tex = vec![ctx.load_texture("live_pv", img, TextureOptions::LINEAR)];
                    }
                    self.preview_idx = 0;
                }
            }
            ctx.request_repaint_after(Duration::from_millis(55));
        } else if self.live_child.lock().unwrap().is_some() {
            self.stop_live_preview();
        }

        let full = root.max_rect();
        let (x0, y0, sw, sh) = (full.min.x, full.min.y, full.width().max(320.0), full.height().max(240.0));
        let p = root.painter();
        p.rect_filled(full, CornerRadius::ZERO, sk.bg);

        let (hh, fh) = (44.0, 28.0);
        p.line_segment([Pos2::new(x0, y0 + hh), Pos2::new(x0 + sw, y0 + hh)], Stroke::new(1.0, sk.rule));
        let mut h_ui = root.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(x0 + 14.0, y0), Vec2::new(sw - 28.0, hh))));
        h_ui.horizontal_centered(|ui| {
            let q_cnt = self.dl_queue.len() + if self.dl_active.is_some() { 1 } else { 0 };
            let dl_lbl = if q_cnt > 0 { format!("Downloads ({})", q_cnt) } else { "Downloads".into() };
            let order = [Tab::Wallpapers, Tab::Appearance, Tab::Free, Tab::Workshop, Tab::Downloads];
            let cur_i = order.iter().position(|&x| x == self.tab).unwrap_or(0);
            if ui.add(egui::Button::new(egui::RichText::new("L").size(10.5).strong().color(sk.muted)).fill(sk.surface).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(3)).min_size(Vec2::new(20.0, 20.0))).clicked() {
                want_tab = Some(order[(cur_i + order.len() - 1) % order.len()]);
            }
            ui.add_space(3.0);
            for (t, lbl) in [(Tab::Wallpapers, "Wallpapers"), (Tab::Appearance, "Appearance"), (Tab::Free, "Free"), (Tab::Workshop, "Wallpaper Engine"), (Tab::Downloads, &dl_lbl)] {
                let on = self.tab == t;
                let resp = ui.add(egui::Button::new(egui::RichText::new(lbl).size(12.5).strong().color(if on { sk.ink } else { sk.muted })).fill(Color32::TRANSPARENT).stroke(Stroke::NONE));
                if on { let b = resp.rect; ui.painter().line_segment([Pos2::new(b.min.x + 2.0, y0 + hh - 1.5), Pos2::new(b.max.x - 2.0, y0 + hh - 1.5)], Stroke::new(2.5, sk.ink)); }
                if resp.clicked() { want_tab = Some(t); }
                ui.add_space(1.0);
            }
            ui.add_space(2.0);
            if ui.add(egui::Button::new(egui::RichText::new("R").size(10.5).strong().color(sk.muted)).fill(sk.surface).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(3)).min_size(Vec2::new(20.0, 20.0))).clicked() {
                want_tab = Some(order[(cur_i + 1) % order.len()]);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let up = self.upload_running.load(Ordering::SeqCst);
                let w_btn = egui::Button::new(egui::RichText::new(if up { "Wi-Fi on" } else { "Wi-Fi" }).size(12.0).color(if up { sk.sel_fg } else { sk.muted }))
                    .fill(if up { sk.sel_bg } else { sk.surface })
                    .stroke(Stroke::new(1.0, if up { sk.sel_bg } else { sk.rule }))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(52.0, 24.0));
                if ui.add(w_btn).clicked() { self.toggle_upload_server(); }
            });
        });
        if let Some(nt) = want_tab { self.switch_tab(nt); }
        let by = y0 + hh; let bh = sh - hh - fh;
        let body = Rect::from_min_size(Pos2::new(x0, by), Vec2::new(sw, bh));
        let pal = self.effective_palette();

        match self.tab {
            Tab::Wallpapers => {
                let split_x = x0 + (sw * 0.39).clamp(210.0, 260.0);
                root.painter().line_segment([Pos2::new(split_x, by), Pos2::new(split_x, by + bh)], Stroke::new(1.0, sk.rule));
                let lr = Rect::from_min_max(Pos2::new(x0 + 12.0, by + 10.0), Pos2::new(split_x - 10.0, by + bh - 10.0));
                let mut l_ui = root.new_child(egui::UiBuilder::new().max_rect(lr));
                l_ui.horizontal(|ui| {
                    for (st, lbl) in [(LocalSort::Newest, "Date"), (LocalSort::Size, "Size"), (LocalSort::Name, "Name")] {
                        let on = self.local_sort == st;
                        let arrow = if on { if self.local_desc { " v" } else { " ^" } } else { "" };
                        if pill_choice(ui, sk, on, &format!("{}{}", lbl, arrow)) {
                            if on { self.local_desc = !self.local_desc; } else { self.local_sort = st; self.local_desc = st != LocalSort::Name; }
                            self.sort_videos();
                        }
                    }
                });
                l_ui.add_space(6.0);
                egui::ScrollArea::vertical().id_salt("lib_sc").max_height(lr.height() - 64.0).show(&mut l_ui, |ui| {
                    if self.videos.is_empty() { ui.add_space(16.0); ui.label(egui::RichText::new("No wallpapers yet.\nDownload from Workshop\nor send via Wi-Fi.").size(13.0).color(sk.muted)); }
                    for i in 0..self.videos.len() {
                        let v = &self.videos[i]; let sel = i == self.selected_video; let is_act = self.active.video_name == v.name;
                        let (rr, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), egui::Sense::click());
                        if sel { ui.painter().rect_filled(rr, CornerRadius::same(4), sk.sel_bg); }
                        else if resp.hovered() { ui.painter().rect_filled(rr, CornerRadius::same(4), sk.surface); }
                        let mc = (lr.width() / 9.2) as usize;
                        let _nm: String = if v.name.chars().count() > mc { format!("{}...", v.name.chars().take(mc.saturating_sub(3)).collect::<String>()) } else { v.name.clone() };
                        let fg = if sel { sk.sel_fg } else { sk.ink };
                        let sg = if sel { sk.sel_fg.linear_multiply(0.75) } else { sk.muted };
                        ui.painter().with_clip_rect(rr.shrink2(Vec2::new(6.0, 0.0))).text(Pos2::new(rr.min.x + 10.0, rr.min.y + 15.0), egui::Align2::LEFT_CENTER, &v.name, egui::FontId::proportional(13.0), fg);
                        let sub = if is_act { format!("{} · Active", human_size(v.size_bytes)) } else { human_size(v.size_bytes) };
                        ui.painter().text(Pos2::new(rr.min.x + 10.0, rr.min.y + 32.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(11.5), sg);
                        if resp.clicked() { self.selected_video = i; self.confirm_delete = false; self.request_selected_preview(); }
                        ui.add_space(2.0);
                    }
                });
                if !self.videos.is_empty() {
                    let dt = if self.confirm_delete { "Tap again to delete" } else { "Delete selected" };
                    let d_btn = egui::Button::new(egui::RichText::new(dt).size(12.0).color(if self.confirm_delete { sk.warn } else { sk.muted }))
                        .fill(sk.surface)
                        .stroke(Stroke::new(1.0, if self.confirm_delete { sk.warn } else { sk.rule }))
                        .corner_radius(CornerRadius::same(4));
                    if l_ui.add_sized(Vec2::new(lr.width(), 28.0), d_btn).clicked() {
                        if self.confirm_delete { if let Some(it) = self.videos.get(self.selected_video).cloned() { let _ = fs::remove_file(&it.path); self.settings.per_video_crop.remove(&it.name); self.save_settings(); self.status = format!("Deleted {}.", it.name); self.refresh_videos(); } self.confirm_delete = false; }
                        else { self.confirm_delete = true; }
                    }
                }
                let rr = Rect::from_min_max(Pos2::new(split_x + 16.0, by + 12.0), Pos2::new(x0 + sw - 16.0, by + bh - 12.0));
                let mut r_ui = root.new_child(egui::UiBuilder::new().max_rect(rr));
                let pvw = rr.width().min(336.0); let pvh = (pvw * 0.75).min(rr.height() - 126.0); let pvw = pvh * 4.0 / 3.0;
                r_ui.vertical_centered(|ui| {
                    let (pr, pr_resp) = ui.allocate_exact_size(Vec2::new(pvw, pvh), egui::Sense::drag());
                    if pr_resp.dragged() && self.settings.fit == FitMode::Cover {
                        let d = pr_resp.drag_delta();
                        let shift = if d.x.abs() >= d.y.abs() { -d.x / pvw.max(1.0) } else { -d.y / pvh.max(1.0) };
                        let nv = (self.settings.crop_pos + shift * 1.4).clamp(0.0, 1.0); self.set_current_crop(nv);
                    }
                    ui.painter().rect_filled(pr, CornerRadius::same(4), sk.surface);
                    if let Some(tex) = self.preview_tex.get(self.preview_idx) {
                        let ts = tex.size_vec2(); let (mut uv, mut dr) = (Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), pr);
                        let (tar, sar) = (pvw / pvh, ts.x / ts.y.max(1.0));
                        match self.settings.fit {
                            FitMode::Cover => {
                                let pos = self.settings.crop_pos.clamp(0.0, 1.0);
                                if sar > tar { let wf = tar / sar; let u0 = (1.0 - wf) * pos; uv = Rect::from_min_max(Pos2::new(u0, 0.0), Pos2::new(u0 + wf, 1.0)); }
                                else { let hf = sar / tar; let v0 = (1.0 - hf) * pos; uv = Rect::from_min_max(Pos2::new(0.0, v0), Pos2::new(1.0, v0 + hf)); }
                            },
                            FitMode::Fit => if sar > tar { let nh = pvw / sar; dr = Rect::from_min_size(Pos2::new(pr.min.x, pr.min.y + (pvh - nh) * 0.5), Vec2::new(pvw, nh)); } else { let nw = pvh * sar; dr = Rect::from_min_size(Pos2::new(pr.min.x + (pvw - nw) * 0.5, pr.min.y), Vec2::new(nw, pvh)); },
                            FitMode::Stretch => {}
                        }
                        let bv = (self.settings.brightness.clamp(0.4, 1.2) * 255.0).min(255.0) as u8;
                        ui.painter().image(tex.id(), dr, uv, Color32::from_rgb(bv, bv, bv));
                    } else { ui.painter().text(pr.center(), egui::Align2::CENTER_CENTER, if self.videos.is_empty() { "No video" } else { "Loading..." }, egui::FontId::proportional(13.5), sk.muted); }
                    if self.settings.shade != ShadeLevel::Off { ui.painter().rect_filled(Rect::from_min_max(Pos2::new(pr.min.x, pr.max.y - pvh * (52.0 / 480.0)), pr.max), CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, (self.settings.shade.alpha() * 255.0) as u8)); }
                    if self.show_guide { self.draw_mockup(ui.painter(), pr, pal); }
                    ui.painter().rect_stroke(pr, CornerRadius::same(4), Stroke::new(1.0, sk.rule), StrokeKind::Inside);
                });
                r_ui.add_space(10.0);
                r_ui.horizontal(|ui| {
                    if let Some(it) = self.videos.get(self.selected_video) {
                        let txt = if let Some(m) = self.meta_cache.get(&it.path) { format!("{} x {} · {:.0} fps · {:.1}s", m.width, m.height, m.fps, m.duration) } else { human_size(it.size_bytes) };
                        ui.label(egui::RichText::new(txt).size(12.5).color(sk.muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.checkbox(&mut self.show_guide, egui::RichText::new("Dock preview").size(12.0).color(sk.muted)); });
                });
                if self.settings.fit == FitMode::Cover {
                    r_ui.add_space(4.0);
                    let (tw, th) = (self.screen_w, self.screen_h);
                    let (is_wide, is_tall) = self.videos.get(self.selected_video)
                        .and_then(|v| self.meta_cache.get(&v.path))
                        .map(|m| (m.width * th > m.height * tw + 16, m.height * tw > m.width * th + 16))
                        .unwrap_or((false, false));
                    if is_wide || is_tall {
                        let (lbl, min_l, max_l) = if is_wide { ("Crop X:", "Left", "Right") } else { ("Crop Y:", "Top", "Bottom") };
                        r_ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(lbl).size(12.0).color(sk.muted));
                            if pill_choice(ui, sk, self.settings.crop_pos <= 0.02, min_l) { self.set_current_crop(0.0); }
                            if pill_choice(ui, sk, false, "<") { let nv = (self.settings.crop_pos - 0.10).clamp(0.0, 1.0); self.set_current_crop(nv); }
                            let sp = ((self.settings.crop_pos - 0.5) * 200.0).round() as i32; let cp_lbl = if sp == 0 { "0%".into() } else if sp > 0 { format!("+{}%", sp) } else { format!("{}%", sp) };
                            if pill_choice(ui, sk, (self.settings.crop_pos - 0.5).abs() <= 0.02, &cp_lbl) { self.set_current_crop(0.5); }
                            if pill_choice(ui, sk, false, ">") { let nv = (self.settings.crop_pos + 0.10).clamp(0.0, 1.0); self.set_current_crop(nv); }
                            if pill_choice(ui, sk, self.settings.crop_pos >= 0.98, max_l) { self.set_current_crop(1.0); }
                        });
                    } else {
                        r_ui.label(egui::RichText::new(format!("{}x{} native (fits screen)", self.screen_w, self.screen_h)).size(11.5).color(sk.dim));
                    }
                }
                r_ui.add_space(6.0);
                let aw = r_ui.available_width();
                if primary_btn(&mut r_ui, sk, aw, 40.0, if self.busy { "Applying..." } else { "Apply wallpaper" }, self.busy || self.videos.is_empty()) { self.start_apply(); }
            }

            Tab::Appearance => {
                let ar = body.shrink2(Vec2::new(16.0, 10.0));
                let mut a_ui = root.new_child(egui::UiBuilder::new().max_rect(ar));
                egui::ScrollArea::vertical()
                    .id_salt("app_sc")
                    .auto_shrink([false, false])
                    .max_height(ar.height() - 50.0)
                    .show(&mut a_ui, |ui| {
                        let max_w = (ui.available_width() - 14.0).max(240.0);
                        ui.set_max_width(max_w);
                        let row_rule = |ui: &mut egui::Ui| {
                            ui.add_space(5.0);
                            let y = ui.cursor().min.y;
                            ui.painter().line_segment([Pos2::new(ar.min.x, y), Pos2::new(ar.min.x + max_w, y)], Stroke::new(1.0, sk.rule));
                            ui.add_space(5.0);
                        };
                        let lbl = |ui: &mut egui::Ui, s: &str| {
                            ui.add_sized(Vec2::new(112.0, 24.0), egui::Label::new(egui::RichText::new(s).size(13.0).color(sk.ink)));
                        };
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Device screen"); ui.label(egui::RichText::new(format!("{} x {}", self.screen_w, self.screen_h)).size(13.0).color(sk.muted)); });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Home layout"); for hl in HomeLayout::ALL { if pill_choice(ui, sk, self.settings.home_layout == *hl, hl.label()) { self.settings.home_layout = *hl; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Games layout"); for gl in GamesLayout::ALL { if pill_choice(ui, sk, self.settings.games_layout == *gl, gl.label()) { self.settings.games_layout = *gl; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Label bar"); for ls in LabelStyle::ALL { if pill_choice(ui, sk, self.settings.label_style == *ls, ls.label()) { self.settings.label_style = *ls; } } ui.add_space(6.0); for fs in FontScale::ALL { if pill_choice(ui, sk, self.settings.font_scale == *fs, fs.label()) { self.settings.font_scale = *fs; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Theme tone"); for pr in PalettePreset::ALL { if pill_choice(ui, sk, self.settings.palette == *pr, pr.label()) { self.settings.palette = *pr; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Glass opacity"); for (l, a) in [("None", 0u8), ("Clear", 55u8), ("Soft", 105u8), ("Frosted", 155u8), ("Solid", 215u8)] { if pill_choice(ui, sk, self.settings.card_alpha == a, l) { self.settings.card_alpha = a; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Border & corner"); for (l, b) in [("No bdr", 0u8), ("1px", 1u8), ("2px", 2u8)] { if pill_choice(ui, sk, self.settings.border_width == b, l) { self.settings.border_width = b; } } ui.add_space(6.0); for (l, rd) in [("Sharp", 2u8), ("Soft", 10u8), ("Round", 18u8)] { if pill_choice(ui, sk, self.settings.corner_radius == rd, l) { self.settings.corner_radius = rd; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Icons & bars"); for it in IconTint::ALL { if pill_choice(ui, sk, self.settings.icon_tint == *it, it.label()) { self.settings.icon_tint = *it; } } ui.add_space(6.0); ui.checkbox(&mut self.settings.show_status_bar, egui::RichText::new("Clock").size(12.5)); ui.checkbox(&mut self.settings.show_footer, egui::RichText::new("Footer").size(12.5)); });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Video fit"); for fm in [FitMode::Cover, FitMode::Fit, FitMode::Stretch] { if pill_choice(ui, sk, self.settings.fit == fm, fm.label()) { self.settings.fit = fm; } } ui.add_space(6.0); for (l, b) in [("70%", 0.70), ("85%", 0.85), ("100%", 1.0)] { if pill_choice(ui, sk, (self.settings.brightness - b).abs() < 0.04, l) { self.settings.brightness = b; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Bottom shade"); for sh in [ShadeLevel::Off, ShadeLevel::Subtle, ShadeLevel::Medium, ShadeLevel::Strong] { if pill_choice(ui, sk, self.settings.shade == sh, sh.label()) { self.settings.shade = sh; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Speed & trim"); for (l, v) in [("0.5x", 0.5), ("1x", 1.0), ("1.5x", 1.5)] { if pill_choice(ui, sk, (self.settings.speed - v).abs() < 0.05, l) { self.settings.speed = v; } } ui.add_space(6.0); if pill_choice(ui, sk, false, "-") { self.settings.start_sec = self.settings.start_sec.saturating_sub(2); } ui.label(egui::RichText::new(format!("{}s", self.settings.start_sec)).size(12.5)); if pill_choice(ui, sk, false, "+") { self.settings.start_sec = self.settings.start_sec.saturating_add(2); } for (l, ln) in [("Full", 0), ("10s", 10), ("20s", 20)] { if pill_choice(ui, sk, self.settings.length_sec == ln, l) { self.settings.length_sec = ln; } } });
                        row_rule(ui);
                        ui.horizontal_wrapped(|ui| { lbl(ui, "Also update"); ui.checkbox(&mut self.settings.target_screensaver, egui::RichText::new("Screensaver").size(12.5)); ui.checkbox(&mut self.settings.show_grid_text, egui::RichText::new("Show grid labels").size(12.5)); });
                    });
                a_ui.add_space(8.0);
                a_ui.horizontal(|ui| {
                    if primary_btn(ui, sk, (ar.width() - 120.0).max(200.0), 38.0, if self.busy { "Applying..." } else { "Apply changes" }, self.busy || self.videos.is_empty()) { self.start_apply(); }
                    ui.add_space(8.0);
                    let rt = if self.confirm_reset { "Confirm?" } else { "Reset theme" };
                    if ui.add_sized(Vec2::new(108.0, 38.0), egui::Button::new(egui::RichText::new(rt).size(12.5).color(if self.confirm_reset { sk.warn } else { sk.muted })).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(4))).clicked() {
                        if self.confirm_reset { self.reset_base_theme(); self.confirm_reset = false; } else { self.confirm_reset = true; }
                    }
                });
            }
            Tab::Free | Tab::Workshop => {
                let pad_x = 14.0; let row_y = by + 8.0; let bar_w = sw - pad_x * 2.0;
                let mut t_ui = root.new_child(egui::UiBuilder::new().max_rect(Rect::from_min_size(Pos2::new(x0 + pad_x, row_y), Vec2::new(bar_w, 32.0))));
                if self.tab == Tab::Free {
                    t_ui.horizontal_centered(|ui| {
                        let te_w = (ui.available_width() - 250.0).max(110.0);
                        let te = ui.add(egui::TextEdit::singleline(&mut self.ws_query).hint_text("Search free wallpapers (Y)...").desired_width(te_w));
                        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if pill_choice(ui, sk, false, "Search") || enter { self.ws_detail_open = false; self.start_free_search(1, false); }
                        ui.add_space(4.0);
                        for (q, lbl) in [("", "Top"), ("anime", "Anime"), ("nature", "Nature"), ("space", "Space")] {
                            if pill_choice(ui, sk, self.ws_query == q, lbl) {
                                self.ws_query = q.into(); self.ws_detail_open = false; self.start_free_search(1, false);
                            }
                        }
                    });
                } else if self.steam_user.is_none() {
                    t_ui.horizontal_centered(|ui| {
                        ui.label(egui::RichText::new("Wallpaper Engine · Steam Sign-In").size(13.5).strong().color(sk.ink));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.qr_active {
                                if pill_choice(ui, sk, true, "Cancel") { self.cancel_qr_login(); }
                            } else {
                                if pill_choice(ui, sk, false, "Sign in with QR") { self.start_qr_login(); }
                            }
                        });
                    });
                } else {
                    t_ui.horizontal_centered(|ui| {
                        if pill_choice(ui, sk, !self.ws_mode_subs && !self.ws_show_filters, "Browse") { self.ws_show_filters = false; self.ws_detail_open = false; self.start_ws_search(1, false); }
                        if pill_choice(ui, sk, self.ws_mode_subs && !self.ws_show_filters, "Subscribed") { self.ws_show_filters = false; self.ws_detail_open = false; self.start_ws_subs(1, false); }
                        ui.add_space(6.0);
                        let te_w = (ui.available_width() - 210.0).max(80.0);
                        let te = ui.add(egui::TextEdit::singleline(&mut self.ws_query).hint_text("Search Steam (Y)...").desired_width(te_w));
                        let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if pill_choice(ui, sk, false, "Search") || enter { self.ws_show_filters = false; self.ws_detail_open = false; self.start_ws_search(1, false); }
                        let fc = self.ws_tags.len() + if self.ws_res_filter.is_empty() { 0 } else { 1 } + if self.ws_max_mb > 0 { 1 } else { 0 } + if self.ws_age_mature { 1 } else { 0 } + if self.ws_age_questionable { 1 } else { 0 } + if !self.ws_age_everyone { 1 } else { 0 } + if self.ws_kind != "Both" { 1 } else { 0 };
                        let fl = if fc > 0 { format!("Filters ({})", fc) } else { "Filters".into() };
                        if pill_choice(ui, sk, self.ws_show_filters || fc > 0, &fl) { self.ws_show_filters = !self.ws_show_filters; self.ws_detail_open = false; }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.qr_active { if pill_choice(ui, sk, true, "Cancel") { self.cancel_qr_login(); } }
                            else if let Some(u) = self.steam_user.clone() { if ui.add(egui::Button::new(egui::RichText::new(u.chars().take(10).collect::<String>()).size(12.0).color(sk.muted)).fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).clicked() { self.logout_steam(); } }
                            else if pill_choice(ui, sk, false, "Sign in") { self.start_qr_login(); }
                        });
                    });
                }
                let content_y = row_y + 40.0;
                root.painter().line_segment([Pos2::new(x0, content_y - 4.0), Pos2::new(x0 + sw, content_y - 4.0)], Stroke::new(1.0, sk.rule));

                if self.tab == Tab::Workshop && self.steam_user.is_none() && !self.qr_active {
                    let msg_r = Rect::from_min_max(Pos2::new(x0 + 20.0, content_y + 20.0), Pos2::new(x0 + sw - 20.0, by + bh - 20.0));
                    let mut m_ui = root.new_child(egui::UiBuilder::new().max_rect(msg_r));
                    m_ui.vertical_centered(|ui| {
                        ui.add_space(60.0);
                        ui.label(egui::RichText::new("Sign in with your Steam account to browse, view subscriptions, and download.").size(14.5).color(sk.ink));
                        ui.add_space(16.0);
                        if primary_btn(ui, sk, 220.0, 42.0, "Sign in with Steam QR", false) { self.start_qr_login(); }
                    });
                } else if self.tab == Tab::Workshop && self.qr_active {
                    let qr_area = Rect::from_min_max(Pos2::new(x0 + 14.0, content_y + 6.0), Pos2::new(x0 + sw - 14.0, by + bh - 8.0));
                    let mut q_ui = root.new_child(egui::UiBuilder::new().max_rect(qr_area));
                    q_ui.vertical_centered(|ui| {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(if self.web_qr_mode { "Sign in with Steam" } else { "Scan with Steam Mobile App to browse, view subscriptions, and download." }).size(15.5).strong().color(sk.ink));
                        ui.add_space(10.0);
                        if let Some(qt) = &self.qr_tex {
                            let qsz = (qr_area.height() - 90.0).clamp(170.0, 235.0);
                            let (qr_r, _) = ui.allocate_exact_size(Vec2::new(qsz, qsz), egui::Sense::hover());
                            ui.painter().rect_filled(qr_r.expand(10.0), CornerRadius::same(6), Color32::WHITE);
                            ui.painter().image(qt.id(), qr_r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                        } else { ui.add_space(50.0); ui.label(egui::RichText::new("Waiting for Steam QR code...").size(14.0).color(sk.muted)); }
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new("Scan with the Steam Mobile App to unlock Browse, Subscriptions, and Downloads.").size(12.5).color(sk.muted));
                    });
                } else if self.ws_detail_open {
                    if let Some(it) = self.ws_items.get(self.ws_selected).cloned() {
                        let dr = Rect::from_min_max(Pos2::new(x0 + 16.0, content_y + 12.0), Pos2::new(x0 + sw - 16.0, by + bh - 12.0));
                        let iw = (dr.width() * 0.49).clamp(220.0, 300.0); let ih = iw * 0.75;
                        let ir = Rect::from_min_size(Pos2::new(dr.min.x, dr.min.y + 4.0), Vec2::new(iw, ih));
                        root.painter().rect_filled(ir, CornerRadius::same(4), sk.surface);
                        if let Some(tex) = self.ws_thumbs.get(&it.id) { root.painter().image(tex.id(), ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE); }
                        else { root.painter().text(ir.center(), egui::Align2::CENTER_CENTER, "Loading...", egui::FontId::proportional(13.0), sk.muted); }
                        root.painter().rect_stroke(ir, CornerRadius::same(4), Stroke::new(1.0, sk.rule), StrokeKind::Inside);

                        let info_r = Rect::from_min_max(Pos2::new(ir.max.x + 18.0, dr.min.y + 4.0), dr.max);
                        let mut d_ui = root.new_child(egui::UiBuilder::new().max_rect(info_r));
                        d_ui.add(egui::Label::new(egui::RichText::new(&it.title).size(15.5).strong().color(sk.ink)).wrap());
                        d_ui.add_space(10.0);
                        d_ui.label(egui::RichText::new(format!("Size: {}", if it.size > 0 { human_size(it.size) } else { "Unknown".into() })).size(13.5).color(sk.ink));
                        if !it.res.is_empty() { d_ui.label(egui::RichText::new(format!("Original: {}", it.res)).size(13.0).color(sk.muted)); }
                        d_ui.add_space(10.0);
                        if is_scene_item(&it) { d_ui.label(egui::RichText::new("Scene wallpaper — will be rendered on device").size(12.0).color(Color32::from_rgb(232, 152, 68))); d_ui.add_space(6.0); }
                        d_ui.add_space(6.0);
                        let is_dl = self.dl_active.as_ref().map(|a| a.id == it.id).unwrap_or(false);
                        let q_pos = self.dl_queue.iter().position(|q| q.id == it.id);
                        let alr = self.videos.iter().any(|v| v.name.contains(&it.id));
                        let bt = if is_dl { format!("Downloading {:.0}%", self.dl_pct * 100.0) } else if let Some(qp) = q_pos { format!("Queued (#{})", qp + 1) } else if self.dl_active.is_some() { "Add to queue".into() } else if alr { if is_scene_item(&it) { "Re-download & render".into() } else { "Download again".into() } } else if is_scene_item(&it) { "Download & render".into() } else { "Download".into() };
                        if primary_btn(&mut d_ui, sk, info_r.width(), 40.0, &bt, is_dl) { self.enqueue_ws_download(it); }
                        d_ui.add_space(8.0);
                        if d_ui.add_sized(Vec2::new(info_r.width(), 34.0), egui::Button::new(egui::RichText::new("Back to results").size(13.0).color(sk.ink)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(4))).clicked() { self.ws_detail_open = false; }
                    }
                } else if self.tab == Tab::Workshop && self.ws_show_filters {
                    let fr = Rect::from_min_max(Pos2::new(x0 + 18.0, content_y + 8.0), Pos2::new(x0 + sw - 18.0, by + bh - 10.0));
                    let mut f_ui = root.new_child(egui::UiBuilder::new().max_rect(fr));
                    egui::ScrollArea::vertical().id_salt("flt_sc").max_height(fr.height() - 48.0).show(&mut f_ui, |ui| {
                        let rr = |ui: &mut egui::Ui| { ui.add_space(5.0); let y = ui.cursor().min.y; ui.painter().line_segment([Pos2::new(fr.min.x, y), Pos2::new(fr.max.x, y)], Stroke::new(1.0, sk.rule)); ui.add_space(5.0); };
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Type:").size(13.0).color(sk.muted));
                            for (k, l) in [("Both", "Video + Scene"), ("Video", "Video only"), ("Scene", "Scene only")] {
                                if pill_choice(ui, sk, self.ws_kind == k, l) { self.ws_kind = k.into(); }
                            }
                        });
                        rr(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Age:").size(13.0).color(sk.muted));
                            if pill_choice(ui, sk, self.ws_age_everyone, "Everyone") { self.ws_age_everyone = !self.ws_age_everyone; }
                            if pill_choice(ui, sk, self.ws_age_questionable, "Questionable") { self.ws_age_questionable = !self.ws_age_questionable; }
                            if pill_choice(ui, sk, self.ws_age_mature, "Mature (18+)") { self.ws_age_mature = !self.ws_age_mature; }
                        });
                        if self.ws_age_mature || self.ws_age_questionable {
                            ui.label(egui::RichText::new("Tip: Link Steam via Subscribed once so 18+ items allowed by your account appear.").size(11.0).color(sk.muted));
                        }
                        rr(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Sort:").size(13.0).color(sk.muted));
                            for (k, d, l) in [("trend", "1", "Today"), ("trend", "7", "Week"), ("trend", "30", "Month"), ("toprated", "0", "Top rated"), ("mostsubscribed", "0", "Popular"), ("mostrecent", "0", "Newest")] {
                                let on = self.ws_sort == k && (k != "trend" || self.ws_days == d);
                                if pill_choice(ui, sk, on, l) { self.ws_sort = k.into(); self.ws_days = d.into(); }
                            }
                        });
                        rr(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Resolution:").size(13.0).color(sk.muted));
                            for (k, l) in [("", "Any"), ("1920 x 1080", "1080p"), ("2560 x 1440", "1440p"), ("3840 x 2160", "4K"), ("1280 x 720", "720p"), ("Mobile", "Mobile"), ("Ultrawide", "Ultrawide"), ("Dual Monitor", "Dual"), ("Other resolution", "4:3")] {
                                if pill_choice(ui, sk, self.ws_res_filter == k, l) { self.ws_res_filter = k.into(); }
                            }
                        });
                        rr(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("Max size:").size(13.0).color(sk.muted));
                            for (mb, l) in [(0u64, "Any"), (25, "25 MB"), (50, "50 MB"), (100, "100 MB"), (200, "200 MB")] {
                                if pill_choice(ui, sk, self.ws_max_mb == mb, l) { self.ws_max_mb = mb; }
                            }
                        });
                        rr(ui);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new("List order:").size(13.0).color(sk.muted));
                            for (ws_s, l) in [(WsSortLocal::Steam, "Default"), (WsSortLocal::Smallest, "Smallest MB"), (WsSortLocal::Largest, "Largest MB"), (WsSortLocal::Name, "Name A-Z")] {
                                if pill_choice(ui, sk, self.ws_local_sort == ws_s, l) { self.ws_local_sort = ws_s; self.sort_ws_items(); }
                            }
                        });
                        rr(ui);
                        ui.label(egui::RichText::new("Categories:").size(13.0).color(sk.muted));
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            for tg in ["Abstract", "Animal", "Anime", "CGI", "Cartoon", "Cyberpunk", "Fantasy", "Game", "Girls", "Guys", "Landscape", "MMD", "Medieval", "Memes", "Music", "Nature", "Pixel Art", "Relaxing", "Retro", "Sci-Fi", "Sports", "Technology", "Television", "Vehicle", "Unspecified"] {
                                let on = self.ws_tags.contains(tg);
                                if pill_choice(ui, sk, on, tg) { if on { self.ws_tags.remove(tg); } else { self.ws_tags.insert(tg.into()); } }
                            }
                        });
                    });
                    f_ui.add_space(6.0);
                    f_ui.horizontal(|ui| {
                        let fw = (fr.width() - 108.0).max(180.0);
                        if primary_btn(ui, sk, fw, 36.0, "Show results", false) { self.ws_show_filters = false; self.start_ws_search(1, false); }
                        ui.add_space(6.0);
                        if ui.add_sized(Vec2::new(96.0, 36.0), egui::Button::new(egui::RichText::new("Reset").size(13.0).color(sk.muted)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(4))).clicked() {
                            self.ws_sort = "trend".into(); self.ws_days = "7".into(); self.ws_kind = "Both".into(); self.ws_res_filter.clear(); self.ws_max_mb = 0; self.ws_tags.clear();
                            self.ws_age_everyone = true; self.ws_age_questionable = false; self.ws_age_mature = false;
                        }
                    });
                } else {
                    let g_rect = Rect::from_min_max(Pos2::new(x0 + 14.0, content_y + 6.0), Pos2::new(x0 + sw - 14.0, by + bh - 6.0));
                    if self.ws_loading && self.ws_items.is_empty() {
                        root.painter().text(g_rect.center(), egui::Align2::CENTER_CENTER, if self.ws_mode_subs { "Loading your subscriptions..." } else { "Loading wallpapers..." }, egui::FontId::proportional(14.5), sk.muted);
                    } else if self.ws_items.is_empty() {
                        root.painter().text(g_rect.center(), egui::Align2::CENTER_CENTER, if self.ws_mode_subs { "No subscribed Video wallpapers found." } else { "No results found." }, egui::FontId::proportional(14.5), sk.muted);
                    } else {
                        let gx = 10.0; let gy = 14.0;
                        let inner_w = g_rect.width() - 10.0; // leave space for slim scrollbar
                        let cw = ((inner_w - gx * 2.0) / 3.0).floor();
                        let img_h = (cw * 0.62).floor();
                        let ch = img_h + 38.0;
                        let total_items = self.ws_items.len();
                        let rows = (total_items + 2) / 3;
                        let mut visible_to_fetch: Vec<WorkshopItem> = Vec::new();
                        let mut load_more = false;
                        let mut open_idx: Option<usize> = None;

                        let mut g_ui = root.new_child(egui::UiBuilder::new().max_rect(g_rect));
                        let sc_out = egui::ScrollArea::vertical().id_salt(("ws_inf_sc", self.ws_scroll_gen)).auto_shrink([false, false]).max_height(g_rect.height()).show(&mut g_ui, |ui| {
                            for r_i in 0..rows {
                                let (row_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, ch), egui::Sense::hover());
                                if ui.is_rect_visible(row_rect) {
                                    for c_i in 0..3 {
                                        let idx = r_i * 3 + c_i;
                                        if idx >= total_items { break; }
                                        let it = &self.ws_items[idx];
                                        let cr = Rect::from_min_size(Pos2::new(row_rect.min.x + c_i as f32 * (cw + gx), row_rect.min.y), Vec2::new(cw, ch));
                                        let resp = ui.interact(cr, egui::Id::new(("wsi", idx)), egui::Sense::click());
                                        let ir = Rect::from_min_size(cr.min, Vec2::new(cw, img_h));
                                        ui.painter().rect_filled(ir, CornerRadius::same(4), sk.surface);
                                        if let Some(tex) = self.ws_thumbs.get(&it.id) {
                                            ui.painter().image(tex.id(), ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                                        } else {
                                            ui.painter().text(ir.center(), egui::Align2::CENTER_CENTER, "...", egui::FontId::proportional(14.0), sk.muted);
                                            visible_to_fetch.push(it.clone());
                                        }
                                        ui.painter().rect_stroke(ir, CornerRadius::same(4), Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { sk.ink } else { sk.rule }), StrokeKind::Inside);
                                        let title_clip = Rect::from_min_max(Pos2::new(cr.min.x, ir.max.y), Pos2::new(cr.max.x - 2.0, ir.max.y + 19.0));
                                        ui.painter().with_clip_rect(title_clip).text(Pos2::new(cr.min.x + 1.0, ir.max.y + 10.0), egui::Align2::LEFT_CENTER, &it.title, egui::FontId::proportional(12.5), sk.ink);
                                        let is_dl = self.dl_active.as_ref().map(|a| a.id == it.id).unwrap_or(false);
                                        let qp = self.dl_queue.iter().position(|q| q.id == it.id);
                                        let is_sc = is_scene_item(it);
                                        let is_18 = it.res.contains("18+");
                                        let meta = if is_dl { format!("DL {:.0}%", self.dl_pct * 100.0) }
                                            else if let Some(q) = qp { format!("Queue #{}", q + 1) }
                                            else if it.size > 0 && is_18 { format!("{} · 18+", human_size(it.size)) }
                                            else if it.size > 0 { human_size(it.size) }
                                            else if is_18 { "18+".into() }
                                            else { String::new() };
                                        let meta_right = if is_sc { cr.max.x - 44.0 } else { cr.max.x - 2.0 };
                                        let meta_clip = Rect::from_min_max(Pos2::new(cr.min.x, ir.max.y + 18.0), Pos2::new(meta_right.max(cr.min.x + 20.0), cr.max.y));
                                        ui.painter().with_clip_rect(meta_clip).text(Pos2::new(cr.min.x + 1.0, ir.max.y + 26.0), egui::Align2::LEFT_CENTER, &meta, egui::FontId::proportional(11.0), if is_dl { sk.ink } else { sk.muted });
                                        if is_sc {
                                            ui.painter().text(Pos2::new(cr.max.x - 2.0, ir.max.y + 26.0), egui::Align2::RIGHT_CENTER, "Scene", egui::FontId::proportional(11.0), Color32::from_rgb(232, 152, 68));
                                        }
                                        if resp.clicked() { open_idx = Some(idx); }
                                    }
                                }
                                ui.add_space(gy);
                            }
                            if self.ws_has_more {
                                ui.add_space(4.0);
                                let lbl = if self.ws_loading { "Loading more..." } else { "Load more wallpapers" };
                                if primary_btn(ui, sk, inner_w, 34.0, lbl, self.ws_loading) { load_more = true; }
                                ui.add_space(8.0);
                            }
                        });

                        // Auto-load next page smoothly when scrolled to the very bottom
                        let max_scroll = (sc_out.content_size.y - sc_out.inner_rect.height()).max(0.0);
                        if self.ws_has_more && !self.ws_loading && max_scroll > 40.0 && sc_out.state.offset.y >= max_scroll - 24.0 {
                            load_more = true;
                        }
                        if !visible_to_fetch.is_empty() {
                            self.fetch_visible_ws_thumbs(&visible_to_fetch);
                        }
                        if let Some(idx) = open_idx { self.ws_selected = idx; self.ws_detail_open = true; }
                        if load_more {
                            let next_p = self.ws_page + 1;
                            if self.ws_mode_free { self.start_free_search(next_p, true); } else if self.ws_mode_subs { self.start_ws_subs(next_p, true); } else { self.start_ws_search(next_p, true); }
                        }
                    }
                }
            }
            Tab::Downloads => {
                let dr = body.shrink2(Vec2::new(20.0, 14.0));
                let mut d_ui = root.new_child(egui::UiBuilder::new().max_rect(dr));
                if let Some(act) = self.dl_active.clone() {
                    d_ui.horizontal(|ui| {
                        if is_scene_item(&act) { ui.label(egui::RichText::new("Scene").size(12.0).strong().color(Color32::from_rgb(232, 152, 68))); }
                        ui.add(egui::Label::new(egui::RichText::new(&act.title).size(14.5).strong().color(sk.ink)).truncate());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.add(egui::Button::new(egui::RichText::new("Cancel").size(12.5).color(sk.warn)).fill(Color32::TRANSPARENT).stroke(Stroke::new(1.0, sk.rule)).corner_radius(CornerRadius::same(4))).clicked() { self.dl_cancel.store(true, Ordering::SeqCst); }
                        });
                    });
                    d_ui.label(egui::RichText::new(&self.dl_stage).size(12.5).color(sk.muted)); d_ui.add_space(6.0);
                    let (pb, _) = d_ui.allocate_exact_size(Vec2::new(dr.width(), 6.0), egui::Sense::hover());
                    d_ui.painter().rect_filled(pb, CornerRadius::same(3), sk.surface);
                    d_ui.painter().rect_filled(Rect::from_min_size(pb.min, Vec2::new(pb.width() * self.dl_pct.clamp(0.02, 1.0), pb.height())), CornerRadius::same(3), sk.ink);
                } else { d_ui.label(egui::RichText::new("No active download.").size(14.0).color(sk.muted)); }
                d_ui.add_space(12.0); let mid_y = d_ui.cursor().min.y;
                root.painter().line_segment([Pos2::new(dr.min.x, mid_y), Pos2::new(dr.max.x, mid_y)], Stroke::new(1.0, sk.rule)); d_ui.add_space(10.0);
                let hw = (dr.width() - 24.0) * 0.5; let rem_h = (dr.max.y - d_ui.cursor().min.y - 8.0).max(100.0);
                let (mut rm_i, mut retry_it): (Option<usize>, Option<WorkshopItem>) = (None, None);
                d_ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(hw);
                        ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("Waiting ({})", self.dl_queue.len())).size(13.5).strong().color(sk.ink)); if !self.dl_queue.is_empty() && ui.small_button("Clear").clicked() { self.dl_queue.clear(); } });
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().id_salt("wq").max_height(rem_h - 28.0).show(ui, |ui| {
                            if self.dl_queue.is_empty() { ui.label(egui::RichText::new("Queue is empty.").size(12.5).color(sk.muted)); }
                            for (i, q) in self.dl_queue.iter().enumerate() {
                                ui.horizontal(|ui| { let _td: String = if q.title.chars().count() > 22 { format!("{}...", q.title.chars().take(20).collect::<String>()) } else { q.title.clone() }; if is_scene_item(q) { ui.label(egui::RichText::new("Scene").size(11.0).color(Color32::from_rgb(232, 152, 68))); } ui.add(egui::Label::new(egui::RichText::new(format!("{}. {}", i + 1, q.title)).size(12.5).color(sk.ink)).truncate()); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.small_button("Remove").clicked() { rm_i = Some(i); } }); });
                            }
                        });
                    });
                    ui.add_space(24.0);
                    ui.vertical(|ui| {
                        ui.set_width(hw);
                        ui.horizontal(|ui| { ui.label(egui::RichText::new(format!("Recent ({})", self.dl_history.len())).size(13.5).strong().color(sk.ink)); if !self.dl_history.is_empty() && ui.small_button("Clear").clicked() { self.dl_history.clear(); } });
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().id_salt("wh").max_height(rem_h - 28.0).show(ui, |ui| {
                            if self.dl_history.is_empty() { ui.label(egui::RichText::new("Nothing yet.").size(12.5).color(sk.muted)); }
                            for h in &self.dl_history {
                                ui.horizontal(|ui| { let _td: String = if h.item.title.chars().count() > 18 { format!("{}...", h.item.title.chars().take(16).collect::<String>()) } else { h.item.title.clone() }; if is_scene_item(&h.item) { ui.label(egui::RichText::new("Scene").size(11.0).color(Color32::from_rgb(232, 152, 68))); } ui.add(egui::Label::new(egui::RichText::new(&h.item.title).size(12.5).color(if h.ok { sk.ink } else { sk.warn })).truncate()); if !h.ok { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.small_button("Retry").clicked() { retry_it = Some(h.item.clone()); } }); } });
                                ui.label(egui::RichText::new(&h.info).size(11.5).color(sk.muted)); ui.add_space(4.0);
                            }
                        });
                    });
                });
                if let Some(i) = rm_i { self.dl_queue.remove(i); }
                if let Some(it) = retry_it { self.enqueue_ws_download(it); }
            }
        }

        let fy = y0 + sh - fh;
        root.painter().line_segment([Pos2::new(x0, fy), Pos2::new(x0 + sw, fy)], Stroke::new(1.0, sk.rule));
        if self.dl_active.is_some() { root.painter().rect_filled(Rect::from_min_size(Pos2::new(x0, fy - 2.0), Vec2::new(sw * self.dl_pct.clamp(0.02, 1.0), 2.0)), CornerRadius::ZERO, sk.ink); }
        root.painter().text(Pos2::new(x0 + 14.0, fy + fh * 0.5), egui::Align2::LEFT_CENTER, &self.status, egui::FontId::proportional(12.0), sk.ink);
        root.painter().text(Pos2::new(x0 + sw - 14.0, fy + fh * 0.5), egui::Align2::RIGHT_CENTER, "Start+Select to exit", egui::FontId::proportional(11.5), sk.muted);
    }
}

impl Drop for LiveWallApp {
    fn drop(&mut self) { self.stop_live_preview(); self.cancel_qr_login(); }
}

impl eframe::App for LiveWallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) { let ctx = ui.ctx().clone(); self.draw_ui(&ctx, ui); }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("LiveWall").with_inner_size([640.0, 480.0]), ..Default::default() };
    eframe::run_native("LiveWall", options, Box::new(|cc| Ok(Box::new(LiveWallApp::new(cc)))))
}
