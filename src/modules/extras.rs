//! Utility and performance modules: toggle sprint, chat timestamps, Auto GG,
//! waypoints, inventory HUD, item counter, item durability, memory HUD,
//! dynamic FPS and entity culling. All of these are informational or
//! client-side only; nothing automates gameplay.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use super::registry::{self, Id, options};
use crate::gui::keybinds::Bound;

options! {
    /// Menu backdrop style.
    pub enum MenuBackground {
        Panorama = "Panorama",
        Dirt = "Dirt",
    }
}
use super::store;
use crate::gui::Snapshot;
use crate::gui::painter::Painter;
use crate::lang::Key;
use crate::session::SharedMutex;
use crate::text::{LINE_HEIGHT, Span};

const ACCENT: u32 = 0x4F_A3_F2;
const WHITE: u32 = 0xF2_F2_F2;
const DIM: u32 = 0x9A_9A_9A;
const GOOD: u32 = 0x5F_D0_8A;
const MID: u32 = 0xE0_B0_40;
const BAD: u32 = 0xE0_5A_5A;
const BACK: u32 = 0x90_00_00_00;
const PAD: f32 = 3.0;

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn panel_text(p: &mut Painter, w: f32, rows: &[(String, u32)], background: bool) {
    let mut widest = 0.0_f32;
    for (text, _) in rows {
        widest = widest.max(p.atlas.font.width_str(text));
    }
    if background {
        p.fill(
            0.0,
            0.0,
            w.max(widest + PAD * 2.0),
            PAD * 2.0 + rows.len() as f32 * LINE_HEIGHT,
            BACK,
        );
    }
    let mut y = PAD;
    for (text, rgb) in rows {
        p.text_plain(text, PAD, y, *rgb, true);
        y += LINE_HEIGHT;
    }
}

// ===== toggle sprint =====

pub fn toggle_sprint_on() -> bool {
    store().enabled(Id::ToggleSprint)
}

// ===== dynamic FPS =====

pub fn dynamic_fps_afk(idle: Duration) -> bool {
    let s = store();
    s.enabled(Id::DynamicFps) && idle.as_secs_f32() >= s.num(registry::dynamic_fps::AFK_AFTER)
}

// ===== entity culling =====

/// `dist_sq` is the squared distance from the camera to an entity.
pub fn entity_in_range(dist_sq: f32) -> bool {
    let s = store();
    if !s.enabled(Id::EntityCulling) {
        return true;
    }
    let max = s.num(registry::entity_culling::DISTANCE);
    dist_sq <= max * max
}

// ===== chat timestamps =====

pub fn timestamp(spans: Vec<Span>) -> Vec<Span> {
    let s = store();
    if !s.enabled(Id::ChatTimestamps) {
        return spans;
    }
    let offset = s.num(registry::chat_timestamps::OFFSET) as i64;
    let secs = now_millis() as i64 / 1000 + offset * 3600;
    let h = secs.div_euclid(3600).rem_euclid(24);
    let m = secs.div_euclid(60).rem_euclid(60);
    let mut out = Vec::with_capacity(spans.len() + 1);
    out.push(Span::colored(format!("[{h:02}:{m:02}] "), 0xA0_A0_A0));
    out.extend(spans);
    out
}

// ===== Auto GG =====

static GG_DUE: AtomicU64 = AtomicU64::new(0);

pub fn note_death_gg() {
    let s = store();
    if !s.enabled(Id::AutoGG) || !s.flag(registry::auto_gg::ON_DEATH) {
        return;
    }
    if s.text(registry::auto_gg::MESSAGE).trim().is_empty() {
        return;
    }
    GG_DUE.store(now_millis(), Relaxed);
}

/// Runs every play tick while in a world.
pub fn auto_gg_tick(bot: &azalea::Client) {
    let due = GG_DUE.load(Relaxed);
    if due == 0 {
        return;
    }
    let s = store();
    if !s.enabled(Id::AutoGG) {
        GG_DUE.store(0, Relaxed);
        return;
    }
    let delay = (s.num(registry::auto_gg::DELAY).clamp(0.0, 10_000.0) * 1000.0) as u64;
    if now_millis().saturating_sub(due) >= delay {
        let msg = s.text(registry::auto_gg::MESSAGE).trim().to_string();
        GG_DUE.store(0, Relaxed);
        if !msg.is_empty() {
            bot.chat(&msg);
        }
    }
}

// ===== waypoints =====

#[derive(Clone)]
pub struct Waypoint {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

static WAYPOINTS: parking_lot::Mutex<Vec<Waypoint>> = parking_lot::Mutex::new(Vec::new());
static LOADED: AtomicBool = AtomicBool::new(false);

fn ensure_loaded() {
    if !LOADED.swap(true, Relaxed) {
        if let Some(text) = crate::platform::storage::WAYPOINTS.load()
            && let Ok(serde_json::Value::Array(rows)) = serde_json::from_str(&text)
        {
            let mut list = WAYPOINTS.lock();
            for row in rows {
                let (Some(name), Some(x), Some(y), Some(z)) = (
                    row.get("name").and_then(|v| v.as_str()).map(str::to_string),
                    row.get("x").and_then(|v| v.as_f64()),
                    row.get("y").and_then(|v| v.as_f64()),
                    row.get("z").and_then(|v| v.as_f64()),
                ) else {
                    continue;
                };
                list.push(Waypoint { name, x, y, z });
            }
        }
    }
}

fn persist() {
    let list = WAYPOINTS.lock();
    let rows: Vec<serde_json::Value> = list
        .iter()
        .map(|w| serde_json::json!({"name": w.name, "x": w.x, "y": w.y, "z": w.z}))
        .collect();
    crate::platform::storage::WAYPOINTS.store(&serde_json::Value::Array(rows).to_string());
}

pub fn waypoint_add(shared: &SharedMutex, name: &str) -> Result<String, String> {
    ensure_loaded();
    let pos = {
        let s = shared.lock().unwrap();
        s.session.player_pos
    };
    let mut list = WAYPOINTS.lock();
    if list.iter().any(|w| w.name.eq_ignore_ascii_case(name)) {
        return Err(format!("a waypoint named {name} already exists"));
    }
    list.push(Waypoint {
        name: name.to_string(),
        x: pos[0],
        y: pos[1],
        z: pos[2],
    });
    drop(list);
    persist();
    Ok(format!(
        "waypoint {name} saved at {:.0} {:.0} {:.0}",
        pos[0], pos[1], pos[2]
    ))
}

pub fn waypoint_remove(name: &str) -> Result<String, String> {
    ensure_loaded();
    let mut list = WAYPOINTS.lock();
    let before = list.len();
    list.retain(|w| !w.name.eq_ignore_ascii_case(name));
    let removed = before - list.len();
    drop(list);
    persist();
    if removed == 0 {
        Err(format!("no waypoint named {name}"))
    } else {
        Ok(format!("removed {removed} waypoint(s)"))
    }
}

pub fn waypoint_clear() -> String {
    ensure_loaded();
    let mut list = WAYPOINTS.lock();
    let n = list.len();
    list.clear();
    drop(list);
    persist();
    format!("cleared {n} waypoint(s)")
}

pub fn waypoint_list() -> Vec<String> {
    ensure_loaded();
    WAYPOINTS
        .lock()
        .iter()
        .map(|w| format!("{}: {:.0} {:.0} {:.0}", w.name, w.x, w.y, w.z))
        .collect()
}

pub fn draw_waypoints(p: &mut Painter, snap: &Snapshot) {
    ensure_loaded();
    let s = store();
    let range = s.num(registry::waypoints::RANGE);
    let max = s.num(registry::waypoints::MAX_SHOWN) as usize;
    let pos = snap.feet_pos;
    let list = WAYPOINTS.lock();
    let mut near: Vec<(f32, String)> = list
        .iter()
        .map(|w| {
            let d = (w.x - pos[0]).powi(2) + (w.y - pos[1]).powi(2) + (w.z - pos[2]).powi(2);
            (d.sqrt() as f32, w.name.clone())
        })
        .filter(|(d, _)| *d <= range)
        .collect();
    drop(list);
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows = Vec::new();
    if near.is_empty() {
        rows.push(("No waypoints nearby".to_string(), DIM));
    }
    for (d, name) in near.into_iter().take(max) {
        rows.push((format!("{name}: {d:.0}m"), ACCENT));
    }
    panel_text(p, 150.0, &rows, true);
}

// ===== inventory HUD / item counter / item durability =====

fn held<'a>(snap: &'a Snapshot) -> Option<&'a crate::session::SlotStack> {
    snap.hotbar.get(snap.selected as usize)
}

fn short_name(item: &str) -> &str {
    item.rsplit(':').next().unwrap_or(item)
}

pub fn draw_inventory_hud(p: &mut Painter, snap: &Snapshot) {
    let s = store();
    let scale = s.num(registry::inventory_hud::SCALE).clamp(0.5, 2.0);
    let background = s.flag(registry::inventory_hud::BACKGROUND);
    let slot = 18.0_f32;
    let w = slot * 9.0 + PAD * 2.0;
    let h = (slot * 3.0 + slot + 8.0 + PAD * 2.0) * scale;
    if background {
        p.fill(0.0, 0.0, w, h, BACK);
    }
    p.scaled(scale, 0.0, 0.0, |p| {
        let mut y = PAD;
        for row in 0..3 {
            for col in 0..9 {
                let i = row * 9 + col;
                if let Some(stack) = snap.menu_slots.get(i) {
                    crate::gui::slots::draw_stack(p, stack, PAD + col as f32 * slot, y);
                }
            }
            y += slot;
        }
        for col in 0..9 {
            if let Some(stack) = snap.hotbar.get(col) {
                crate::gui::slots::draw_stack(p, stack, PAD + col as f32 * slot, y + 2.0);
            }
        }
    });
}

pub fn draw_item_counter(p: &mut Painter, snap: &Snapshot) {
    let rows = match held(snap) {
        Some(h) if !h.item.is_empty() => {
            let mut total = 0_i32;
            for stack in snap.hotbar.iter().chain(snap.menu_slots.iter()) {
                if stack.item == h.item {
                    total += stack.count as i32;
                }
            }
            vec![(format!("{}: {total}", short_name(h.item)), WHITE)]
        }
        _ => vec![("Hold an item to count it".to_string(), DIM)],
    };
    panel_text(
        p,
        120.0,
        &rows,
        store().flag(registry::item_counter::BACKGROUND),
    );
}

pub fn draw_item_durability(p: &mut Painter, snap: &Snapshot) {
    let s = store();
    let background = s.flag(registry::item_durability::BACKGROUND);
    let rows = match held(snap) {
        Some(h) if h.max_damage > 0 && !h.unbreakable => {
            let left = h.max_damage - h.damage;
            let share = left as f32 / h.max_damage as f32;
            let rgb = if share > 0.5 {
                GOOD
            } else if share > 0.2 {
                MID
            } else {
                BAD
            };
            vec![(
                format!("{}/{}", left, h.max_damage),
                rgb,
            )]
        }
        Some(h) if h.unbreakable => vec![("Unbreakable".to_string(), DIM)],
        _ => vec![("No held tool".to_string(), DIM)],
    };
    panel_text(p, 96.0, &rows, background);
    if let Some(h) = held(snap)
        && h.max_damage > 0
        && !h.unbreakable
    {
        let share = ((h.max_damage - h.damage) as f32 / h.max_damage as f32).clamp(0.0, 1.0);
        let y = PAD + rows.len() as f32 * LINE_HEIGHT + 2.0;
        p.fill(PAD, y, 90.0, 3.0, 0xFF40_4040);
        p.fill(PAD, y, (90.0 * share).max(1.0), 3.0, 0xFF00_0000 | ACCENT);
    }
}

// ===== memory usage =====

pub fn memory_hud_on() -> bool {
    store().enabled(Id::MemoryUsage)
}


// ===== chunk optimizer =====

/// Scales the per-frame section mesh upload budget.
pub fn chunk_budget(verts: usize, sections: usize) -> (usize, usize) {
    let s = store();
    if !s.enabled(Id::ChunkOptimizer) {
        return (verts, sections);
    }
    let f = s.num(registry::chunk_optimizer::BUDGET).clamp(0.1, 1.0);
    (
        (verts as f32 * f).max(1.0) as usize,
        (sections as f32 * f).max(1.0) as usize,
    )
}

// ===== FPS optimizer (adaptive render scale) =====

static EMA_MS: AtomicU64 = AtomicU64::new(0);

pub fn fps_adaptive_scale(scale: f32, frame_ms: f32) -> f32 {
    let s = store();
    if !s.enabled(Id::FpsOptimizer) || frame_ms <= 0.0 {
        return scale;
    }
    let target = s.num(registry::fps_optimizer::TARGET_FPS).clamp(15.0, 240.0);
    let min = s.num(registry::fps_optimizer::MIN_SCALE).clamp(0.25, 1.0);
    let mut ema = f32::from_bits(EMA_MS.load(Relaxed) as u32);
    ema = if ema <= 0.0 { frame_ms } else { ema + (frame_ms - ema) * 0.1 };
    EMA_MS.store(ema.to_bits() as u64, Relaxed);
    let target_ms = 1000.0 / target;
    if ema > target_ms * 1.15 {
        (scale * 0.95).max(min)
    } else if ema < target_ms * 0.85 {
        (scale * 1.03).min(1.0)
    } else {
        scale
    }
}

// ===== hud editor / mod menu keys =====

fn key_just(keys: &bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>, buttons: &bevy::input::ButtonInput<bevy::input::mouse::MouseButton>, bound: Bound) -> bool {
    match bound {
        Bound::Key(k) => keys.just_pressed(k),
        Bound::Mouse(m) => buttons.just_pressed(m),
        Bound::Unbound => false,
    }
}

pub fn hud_editor_just(
    keys: &bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>,
    buttons: &bevy::input::ButtonInput<bevy::input::mouse::MouseButton>,
) -> bool {
    let s = store();
    s.enabled(Id::HudEditor) && key_just(keys, buttons, s.key(registry::hud_editor::KEY))
}

pub fn mod_menu_just(
    keys: &bevy::input::ButtonInput<bevy::input::keyboard::KeyCode>,
    buttons: &bevy::input::ButtonInput<bevy::input::mouse::MouseButton>,
) -> bool {
    let s = store();
    s.enabled(Id::ModMenu) && key_just(keys, buttons, s.key(registry::mod_menu::KEY))
}

// ===== screenshots =====

pub fn open_screenshot_folder() {
    let dir = crate::platform::screenshot::dir();
    let _ = std::thread::Builder::new()
        .name("open-screenshots".into())
        .spawn(move || {
            crate::platform::url::open_folder(&dir);
        });
}

// ===== main menu =====

pub fn menu_dirt() -> bool {
    let s = store();
    s.enabled(Id::MainMenu)
        && s.choice(registry::main_menu::BACKGROUND) == MenuBackground::Dirt
}

// ===== custom chat =====

/// `alpha` is the vanilla background alpha byte; the module scales it.
pub fn chat_bg(alpha: u32) -> u32 {
    let s = store();
    if !s.enabled(Id::CustomChat) {
        return alpha << 24;
    }
    let a = (alpha as f32 * s.num(registry::custom_chat::OPACITY).clamp(0.0, 1.0)) as u32;
    a << 24
}


// ===== HUD element gates =====

pub fn coordinates_on() -> bool {
    store().enabled(Id::CoordinatesHud)
}

pub fn coords_precision() -> f32 {
    let s = store();
    if s.enabled(Id::CoordinatesHud) {
        s.num(registry::coordinates_hud::PRECISION)
    } else {
        2.0
    }
}

pub fn direction_on() -> bool {
    store().enabled(Id::DirectionHud)
}

pub fn fps_counter_on() -> bool {
    store().enabled(Id::FpsCounter)
}

pub fn potion_on() -> bool {
    store().enabled(Id::PotionHud)
}

// ===== sky customizer =====

/// Keeps the sky drawn clear while it rains; rain and its sound stay.
pub fn sky_rain(rain: f32) -> f32 {
    let s = store();
    if s.enabled(Id::SkyCustomizer) && s.flag(registry::sky_customizer::CLEAR_SKY) {
        0.0
    } else {
        rain
    }
}
