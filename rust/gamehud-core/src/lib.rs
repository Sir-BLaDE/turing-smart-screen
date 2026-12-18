use ab_glyph::{Font, FontArc, PxScale, ScaleFont};
use image::{imageops, Rgba, RgbaImage};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
pub struct Theme {
    pub display: Option<DisplayCfg>,
    pub static_images: Option<BTreeMap<String, StaticImage>>,
    #[serde(rename = "STATS")]
    pub stats: Option<Stats>,
}

#[derive(Debug, Deserialize)]
pub struct DisplayCfg {
    #[serde(rename = "DISPLAY_ORIENTATION")]
    pub orientation: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct StaticImage {
    #[serde(rename = "PATH")]
    pub path: String,
    #[serde(rename = "X")]
    pub x: i32,
    #[serde(rename = "Y")]
    pub y: i32,
    #[serde(rename = "WIDTH")]
    pub width: u32,
    #[serde(rename = "HEIGHT")]
    pub height: u32,
}

#[derive(Debug, Deserialize, Default)]
pub struct Stats {
    #[serde(rename = "CPU")]
    pub cpu: Option<CpuStats>,
    #[serde(rename = "GPU")]
    pub gpu: Option<GpuStats>,
    #[serde(rename = "DATE")]
    pub date: Option<DateStats>,
    #[serde(rename = "CUSTOM")]
    pub custom: Option<BTreeMap<String, serde_yaml::Value>>,
}

#[derive(Debug, Deserialize, Default)]
pub struct CpuStats {
    #[serde(rename = "PERCENTAGE")]
    pub percentage: Option<Metric>,
    #[serde(rename = "TEMPERATURE")]
    pub temperature: Option<Metric>,
}
#[derive(Debug, Deserialize, Default)]
pub struct GpuStats {
    #[serde(rename = "PERCENTAGE")]
    pub percentage: Option<Metric>,
    #[serde(rename = "TEMPERATURE")]
    pub temperature: Option<Metric>,
}
#[derive(Debug, Deserialize, Default)]
pub struct DateStats {
    #[serde(rename = "HOUR")]
    pub hour: Option<Metric>,
}
#[derive(Debug, Deserialize, Default)]
pub struct Metric {
    #[serde(rename = "TEXT")]
    pub text: Option<TextCfg>,
    #[serde(rename = "GRAPH")]
    pub graph: Option<GraphCfg>,
}
#[derive(Debug, Deserialize, Default, Clone)]
pub struct TextCfg {
    #[serde(rename = "SHOW")]
    pub show: Option<bool>,
    #[serde(rename = "X")]
    pub x: i32,
    #[serde(rename = "Y")]
    pub y: i32,
    #[serde(rename = "FONT")]
    pub font: Option<String>,
    #[serde(rename = "FONT_SIZE")]
    pub font_size: Option<f32>,
    #[serde(rename = "FONT_COLOR")]
    pub font_color: Option<Color>,
    #[serde(rename = "BACKGROUND_IMAGE")]
    pub background_image: Option<String>,
    #[serde(rename = "WIDTH")]
    pub width: Option<u32>,
    #[serde(rename = "HEIGHT")]
    pub height: Option<u32>,
    #[serde(rename = "ANCHOR")]
    pub anchor: Option<String>,
    #[serde(rename = "FORMAT")]
    pub format: Option<String>,
    #[serde(rename = "SHOW_UNIT")]
    pub show_unit: Option<bool>,
    #[serde(rename = "ALIGN")]
    pub align: Option<String>,
}
#[derive(Debug, Deserialize, Default, Clone)]
pub struct GraphCfg {
    #[serde(rename = "SHOW")] pub show: Option<bool>,
    #[serde(rename = "X")] pub x: i32,
    #[serde(rename = "Y")] pub y: i32,
    #[serde(rename = "WIDTH")] pub width: u32,
    #[serde(rename = "HEIGHT")] pub height: u32,
    #[serde(rename = "MIN_VALUE")] pub min_value: Option<f32>,
    #[serde(rename = "MAX_VALUE")] pub max_value: Option<f32>,
    #[serde(rename = "BAR_COLOR")] pub bar_color: Option<Color>,
    #[serde(rename = "BACKGROUND_IMAGE")] pub background_image: Option<String>,
}
#[derive(Debug, Deserialize, Default, Clone)]
pub struct CustomStat {
    #[serde(rename = "TEXT")]
    pub text: Option<TextCfg>,
    #[serde(rename = "INTERVAL")]
    pub interval: Option<serde_yaml::Value>,
    #[serde(flatten)]
    pub _extra: BTreeMap<String, serde_yaml::Value>,
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum Color { Seq(Vec<u8>), Str(String) }
impl Color {
    pub fn rgba(&self) -> Rgba<u8> {
        match self {
            Color::Seq(v) if v.len() >= 3 => Rgba([v[0], v[1], v[2], 255]),
            Color::Str(s) => {
                let parts: Vec<u8> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect();
                if parts.len() >= 3 { Rgba([parts[0], parts[1], parts[2], 255]) } else { Rgba([255,255,255,255]) }
            }
            _ => Rgba([255,255,255,255]),
        }
    }
}

pub struct RenderContext {
    pub theme_dir: PathBuf,
    pub res_dir: PathBuf,
}

pub fn demo_values() -> BTreeMap<String, String> {
    // Values aligned to sensors_gamehud.py demo rows (DEMO mode).
    let mut m = BTreeMap::new();
    // Stub/static sensor defaults used by demo mode
    m.insert("CPU.PERCENTAGE".into(), "50%".into());
    m.insert("CPU.TEMPERATURE".into(), "67°C".into());
    m.insert("GPU.PERCENTAGE".into(), "50%".into());
    m.insert("GPU.TEMPERATURE".into(), "67°C".into());
    m.insert("DATE.HOUR".into(), chrono::Local::now().format("%H:%M:%S").to_string());

    // From _DEMO_ROWS / GameHUD demo formatting
    m.insert("HudCpuClock".into(), "4850 MHz".into());
    m.insert("HudCpuFan".into(), "N/D".into());   // matches Python demo
    m.insert("HudCpuVolt".into(), "N/D".into());  // matches Python demo
    m.insert("HudGpuClock".into(), "1950 MHz".into());
    m.insert("HudGpuFan".into(), "1450 RPM".into());
    m.insert("HudGpuMemClock".into(), " 9000 MHz".into());
    m.insert("HudVram".into(), "12.0/24.0 GB  50%".into());

    // POWER rows (HudVolt1-5) formatted like _Volt.as_string() in demo
    m.insert("HudVolt1".into(), format!("{:<8}{:>9}", "+12V", "12.048 V"));
    m.insert("HudVolt2".into(), format!("{:<8}{:>9}", "+5V", "5.027 V"));
    m.insert("HudVolt3".into(), format!("{:<8}{:>9}", "VSoC", "1.187 V"));
    m.insert("HudVolt4".into(), format!("{:<8}{:>9}", "CPU PWR", "87.4 W"));
    m.insert("HudVolt5".into(), format!("{:<8}{:>9}", "GPU PWR", "143.6 W"));
    m.insert("HudVolt6".into(), " ".into());

    // Core rows unknown in this minimal renderer; leave empty to avoid wrong glyphs.
    m.insert("HudCoreRow0".into(), "▆ ▃ ▇ ▁ ▄ ▄ ▆ ▇ ▆ ▃ ▆ ▇ ▆ ▄ ▃ ▆".into());
    m.insert("HudCoreRow1".into(), "".into());
    m.insert("HudCoreRow2".into(), "".into());
    m
}

pub fn render_demo(theme_dir: &Path, res_dir: &Path) -> Result<RgbaImage, String> {
    let yaml = fs::read_to_string(theme_dir.join("theme.yaml")).map_err(|e| format!("theme.yaml: {e}"))?;
    let theme: Theme = serde_yaml::from_str(&yaml).map_err(|e| format!("parse theme.yaml: {e}"))?;
    let mut canvas = RgbaImage::from_pixel(1280, 800, Rgba([0,0,0,255]));

    if let Some(images) = &theme.static_images {
        for (_k, img) in images {
            let p = theme_dir.join(&img.path);
            if let Ok(bytes) = fs::read(&p) {
                if let Ok(dynimg) = image::load_from_memory(&bytes) {
                    let resized = dynimg.resize_exact(img.width, img.height, imageops::FilterType::Triangle).to_rgba8();
                    imageops::overlay(&mut canvas, &resized, img.x as i64, img.y as i64);
                }
            }
        }
    }

    let values = demo_values();
    let ctx = RenderContext { theme_dir: theme_dir.to_path_buf(), res_dir: res_dir.to_path_buf() };

    if let Some(stats) = &theme.stats {
        if let Some(cpu) = &stats.cpu {
            draw_metric(&mut canvas, &ctx, cpu.percentage.as_ref(), values.get("CPU.PERCENTAGE").map(|s|s.as_str()).unwrap_or(""));
            draw_metric(&mut canvas, &ctx, cpu.temperature.as_ref(), values.get("CPU.TEMPERATURE").map(|s|s.as_str()).unwrap_or(""));
        }
        if let Some(gpu) = &stats.gpu {
            draw_metric(&mut canvas, &ctx, gpu.percentage.as_ref(), values.get("GPU.PERCENTAGE").map(|s|s.as_str()).unwrap_or(""));
            draw_metric(&mut canvas, &ctx, gpu.temperature.as_ref(), values.get("GPU.TEMPERATURE").map(|s|s.as_str()).unwrap_or(""));
        }
        if let Some(date) = &stats.date {
            draw_metric(&mut canvas, &ctx, date.hour.as_ref(), values.get("DATE.HOUR").map(|s|s.as_str()).unwrap_or(""));
        }
        if let Some(custom) = &stats.custom {
            for (name, stat) in custom {
                let v = values.get(name).cloned().unwrap_or_default();
                if let Some(text_val) = stat.get("TEXT") {
                    if let Ok(text) = serde_yaml::from_value::<TextCfg>(text_val.clone()) {
                        draw_text(&mut canvas, &ctx, &text, &v);
                    }
                }
                // draw custom graphs (HudVolt*, etc.) using demo ratios
                if let Some(graph_val) = stat.get("GRAPH") {
                    if let Ok(graph) = serde_yaml::from_value::<GraphCfg>(graph_val.clone()) {
                        let ratio = demo_graph_ratio(name, &values);
                        draw_graph(&mut canvas, &ctx, &graph, ratio);
                    }
                }
            }
        }
    }

    // Simple demo graphs (static fill) if configured
    if let Some(stats) = &theme.stats {
        if let Some(gpu) = &stats.gpu { if let Some(p) = &gpu.percentage { if let Some(g) = &p.graph { draw_graph(&mut canvas, &ctx, g, 0.50); } } }
        if let Some(cpu) = &stats.cpu { if let Some(p) = &cpu.percentage { if let Some(g) = &p.graph { draw_graph(&mut canvas, &ctx, g, 0.50); } } }
    }

    Ok(canvas)
}

fn draw_metric(canvas: &mut RgbaImage, ctx: &RenderContext, metric: Option<&Metric>, value: &str) {
    if let Some(m) = metric {
        if let Some(t) = &m.text { draw_text(canvas, ctx, t, value); }
    }
}

fn demo_graph_ratio(name: &str, _values: &BTreeMap<String, String>) -> f32 {
    match name {
        "HudVolt1" => 0.67, // 12V-ish
        "HudVolt2" => 0.55, // 5V-ish
        "HudVolt3" => 0.20, // 1.2V
        "HudVolt4" => 0.35, // CPU power normalized demo
        "HudVolt5" => 0.55, // GPU power normalized demo
        _ => 0.0,
    }
}

fn draw_graph(canvas: &mut RgbaImage, ctx: &RenderContext, g: &GraphCfg, ratio: f32) {
    if !g.show.unwrap_or(false) { return; }
    if let Some(bg) = &g.background_image {
        // restore bg area
        let p = ctx.theme_dir.join(bg);
        if let Ok(bytes) = fs::read(&p) {
            if let Ok(dynimg) = image::load_from_memory(&bytes) {
                let rgba = dynimg.to_rgba8();
                let w = g.width.min(rgba.width().saturating_sub(g.x.max(0) as u32));
                let h = g.height.min(rgba.height().saturating_sub(g.y.max(0) as u32));
                let patch = imageops::crop_imm(&rgba, g.x.max(0) as u32, g.y.max(0) as u32, w, h).to_image();
                imageops::overlay(canvas, &patch, g.x as i64, g.y as i64);
            }
        }
    }
    let max = g.max_value.unwrap_or(100.0);
    let min = g.min_value.unwrap_or(0.0);
    let r = ((ratio*max - min) / (max-min).max(1.0)).clamp(0.0, 1.0);
    let fill = ((g.width as f32) * r) as u32;
    let color = g.bar_color.clone().unwrap_or(Color::Seq(vec![0,229,255])).rgba();
    for y in g.y.max(0)..(g.y.max(0) + g.height as i32).min(canvas.height() as i32) {
        for x in g.x.max(0)..(g.x.max(0) + fill as i32).min(canvas.width() as i32) {
            canvas.put_pixel(x as u32, y as u32, color);
        }
    }
}

fn draw_text(canvas: &mut RgbaImage, ctx: &RenderContext, t: &TextCfg, value: &str) {
    if !t.show.unwrap_or(false) || value.is_empty() { return; }

    // Restore background area if specified (matches Python behavior for text redraw).
    if let Some(bg) = &t.background_image {
        if let (Some(w), Some(h)) = (t.width, t.height) {
            let p = ctx.theme_dir.join(bg);
            if let Ok(bytes) = fs::read(&p) {
                if let Ok(dynimg) = image::load_from_memory(&bytes) {
                    let rgba = dynimg.to_rgba8();
                    let x0 = t.x.max(0) as u32;
                    let y0 = t.y.max(0) as u32;
                    let bw = w.min(rgba.width().saturating_sub(x0));
                    let bh = h.min(rgba.height().saturating_sub(y0));
                    if bw > 0 && bh > 0 {
                        let patch = imageops::crop_imm(&rgba, x0, y0, bw, bh).to_image();
                        imageops::overlay(canvas, &patch, x0 as i64, y0 as i64);
                    }
                }
            }
        }
    }

    let font_name = t.font.clone().unwrap_or_else(|| "roboto-mono/RobotoMono-Regular.ttf".into());
    let font_path = ctx.res_dir.join("fonts").join(font_name);
    let font_bytes = fs::read(&font_path).or_else(|_| fs::read(ctx.res_dir.join("fonts").join("roboto/Roboto-Regular.ttf"))).unwrap_or_default();
    if font_bytes.is_empty() { return; }
    let font = match FontArc::try_from_vec(font_bytes) { Ok(f) => f, Err(_) => return };
    let size = t.font_size.unwrap_or(20.0);
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let color = t.font_color.clone().unwrap_or(Color::Seq(vec![255,255,255])).rgba();

    let mut w = 0.0f32;
    let mut prev: Option<ab_glyph::GlyphId> = None;
    for ch in value.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev { w += scaled.kern(p, id); }
        w += scaled.h_advance(id);
        prev = Some(id);
    }
    let ascent = scaled.ascent();
    let mut x = t.x as f32;
    let mut y = t.y as f32;
    let anchor = t.anchor.clone().unwrap_or_else(|| "lt".into());
    // basic anchor handling
    if anchor.starts_with('m') { x -= w / 2.0; } else if anchor.starts_with('r') { x -= w; }
    // lt/lm/lb/la variants: treat second char
    let a: Vec<char> = anchor.chars().collect();
    let v = a.get(1).copied().unwrap_or('t');
    match v {
        't' => { /* y is top */ }
        'm' => { y -= size / 2.0; }
        's' | 'b' => { y -= size; }
        'a' => { y -= ascent; } // baseline-ish approximation
        _ => {}
    }

    let mut caret = x;
    prev = None;
    for ch in value.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev { caret += scaled.kern(p, id); }
        let glyph = id.with_scale_and_position(scale, ab_glyph::point(caret, y + ascent));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, v| {
                let px = gx as i32 + bb.min.x as i32;
                let py = gy as i32 + bb.min.y as i32;
                if px >= 0 && py >= 0 && (px as u32) < canvas.width() && (py as u32) < canvas.height() {
                    let bg = canvas.get_pixel(px as u32, py as u32);
                    let alpha = v;
                    let inv = 1.0 - alpha;
                    let blended = Rgba([
                        (color[0] as f32 * alpha + bg[0] as f32 * inv) as u8,
                        (color[1] as f32 * alpha + bg[1] as f32 * inv) as u8,
                        (color[2] as f32 * alpha + bg[2] as f32 * inv) as u8,
                        255,
                    ]);
                    canvas.put_pixel(px as u32, py as u32, blended);
                }
            });
        }
        caret += scaled.h_advance(id);
        prev = Some(id);
    }
}
