//! Legitimate informational HUD modules: CPS counter, combo counter, health
//! display, hit indicator, kill counter, ping display and graph, reach
//! display, target HUD and keystrokes. Everything here only reads state the
//! client already has; nothing assists aiming or automates gameplay.

use std::time::{Duration, Instant};

use super::registry::{self, Id};
use super::store;
use crate::gui::Snapshot;
use crate::gui::hud_layout::Anchor;
use crate::gui::painter::Painter;
use crate::text::LINE_HEIGHT;

const ACCENT: u32 = 0x4F_A3_F2;
const WHITE: u32 = 0xF2_F2_F2;
const DIM: u32 = 0x9A_9A_9A;
const GOOD: u32 = 0x5F_D0_8A;
const MID: u32 = 0xE0_B0_40;
const BAD: u32 = 0xE0_5A_5A;
const BACK: u32 = 0x90_00_00_00;
const PAD: f32 = 3.0;

// ===== click tracking (CPS) =====

const CLICK_WINDOW: Duration = Duration::from_secs(1);

static CLICKS: [parking_lot::Mutex<Vec<Instant>>; 2] = [
    parking_lot::Mutex::new(Vec::new()),
    parking_lot::Mutex::new(Vec::new()),
];

/// `kind` 0 = attack (left), 1 = use (right).
pub fn track_click(kind: usize) {
    if let Some(mut v) = CLICKS[kind].try_lock() {
        let now = Instant::now();
        v.retain(|t| now.duration_since(*t) <= CLICK_WINDOW);
        v.push(now);
        if v.len() > 64 {
            v.remove(0);
        }
    }
}

fn cps(kind: usize) -> usize {
    CLICKS[kind].lock().len()
}

// ===== attack / combat tracking =====

struct Attack {
    entity: u64,
    distance: f32,
    at: Instant,
}

static LAST_ATTACK: parking_lot::Mutex<Option<Attack>> = parking_lot::Mutex::new(None);
static COMBO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static LAST_COMBO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static KILLS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static DEATHS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static FLASH_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

const COMBO_WINDOW: Duration = Duration::from_millis(1600);
const FLASH_SECS: f32 = 0.4;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u64)
        .unwrap_or(0)
}

/// Called from the play app right before a swing lands on an entity.
pub fn note_attack(bot: &azalea::Client, entity: bevy::ecs::entity::Entity) {
    let distance = attack_distance(bot, entity);
    let bits = entity.to_bits();
    {
        let mut last = LAST_ATTACK.lock();
        *last = Some(Attack {
            entity: bits,
            distance,
            at: Instant::now(),
        });
    }
    COMBO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    LAST_COMBO.store(now_secs(), std::sync::atomic::Ordering::Relaxed);
    FLASH_UNTIL.store(
        (now_secs() as f64 * 1000.0 + (FLASH_SECS * 1000.0) as f64) as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn attack_distance(bot: &azalea::Client, entity: bevy::ecs::entity::Entity) -> f32 {
    let Ok(eye) = bot.eye_position() else {
        return 0.0;
    };
    let Ok(pos) = bot.entity_component::<azalea::entity::Position>(entity) else {
        return 0.0;
    };
    let d = azalea_core::position::Vec3::from(&*pos) - eye;
    (d.x * d.x + d.y * d.y + d.z * d.z).sqrt() as f32
}

/// Runs every play tick: resolves kills from the last attack and decays the combo.
pub fn tick(bot: &azalea::Client) {
    let mut clear = false;
    let kill = {
        let mut last = LAST_ATTACK.lock();
        match last.as_ref() {
            Some(a) if a.at.elapsed() < Duration::from_secs(5) => {
                let entity = bevy::ecs::entity::Entity::from_bits(a.entity);
                let health = bot
                    .entity_component::<azalea::entity::metadata::Health>(entity)
                    .map(|h| h.0)
                    .unwrap_or(-1.0);
                if health <= 0.0 {
                    clear = true;
                    health > -1.0
                } else {
                    false
                }
            }
            _ => false,
        }
    };
    if kill {
        KILLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        LAST_ATTACK.lock().take();
    } else if clear {
        LAST_ATTACK.lock().take();
    }
    let decayed = LAST_ATTACK
        .lock()
        .as_ref()
        .is_none_or(|a| a.at.elapsed() > COMBO_WINDOW);
    if decayed && COMBO.load(std::sync::atomic::Ordering::Relaxed) > 0 {
        COMBO.store(0, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Called when the local player dies.
pub fn note_death() {
    DEATHS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    COMBO.store(0, std::sync::atomic::Ordering::Relaxed);
}

/// Called when the local player takes damage; resets the combo.
pub fn note_damaged() {
    COMBO.store(0, std::sync::atomic::Ordering::Relaxed);
}

fn last_reach() -> Option<(f32, f32)> {
    let last = LAST_ATTACK.lock();
    last.as_ref().map(|a| (a.distance, a.at.elapsed().as_secs_f32()))
}

// ===== ping history (graph) =====

static PING_HISTORY: parking_lot::Mutex<Vec<i32>> = parking_lot::Mutex::new(Vec::new());
static PING_LAST_SAMPLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn sample_ping(snap: &Snapshot) -> Option<i32> {
    snap.tab_list
        .rows
        .iter()
        .find(|r| r.uuid == snap.own_uuid && !r.spectator)
        .map(|r| r.latency.max(0))
}

fn push_sample(snap: &Snapshot) {
    let now = now_secs();
    let last = PING_LAST_SAMPLE.load(std::sync::atomic::Ordering::Relaxed);
    if now == last {
        return;
    }
    PING_LAST_SAMPLE.store(now, std::sync::atomic::Ordering::Relaxed);
    let mut hist = PING_HISTORY.lock();
    if let Some(p) = sample_ping(snap) {
        hist.push(p);
        let max = store().num(registry::ping_graph::SAMPLES) as usize;
        while hist.len() > max {
            hist.remove(0);
        }
    }
}

// ===== drawing helpers =====

fn panel_text(p: &mut Painter, w: f32, rows: &[(String, u32)], background: bool) {
    let mut y = PAD;
    let mut widest = 0.0_f32;
    for (text, _) in rows {
        widest = widest.max(p.atlas.font.width_str(text));
    }
    if background {
        p.fill(0.0, 0.0, w.max(widest + PAD * 2.0), PAD * 2.0 + rows.len() as f32 * LINE_HEIGHT, BACK);
    }
    for (text, rgb) in rows {
        p.text_plain(text, PAD, y, *rgb, true);
        y += LINE_HEIGHT;
    }
}

fn health_color(share: f32) -> u32 {
    if share > 0.6 {
        GOOD
    } else if share > 0.3 {
        MID
    } else {
        BAD
    }
}

// ===== panels =====

pub fn draw_cps(p: &mut Painter, snap: &Snapshot) {
    let _ = snap;
    let left = store().flag(registry::cps_counter::SHOW_LEFT);
    let right = store().flag(registry::cps_counter::SHOW_RIGHT);
    let mut rows = Vec::new();
    if left && right {
        rows.push((format!("CPS: {} | {}", cps(0), cps(1)), WHITE));
    } else if left {
        rows.push((format!("CPS: {}", cps(0)), WHITE));
    } else if right {
        rows.push((format!("CPS: {}", cps(1)), WHITE));
    } else {
        rows.push(("CPS".to_string(), DIM));
    }
    panel_text(p, 52.0, &rows, store().flag(registry::cps_counter::BACKGROUND));
}

pub fn draw_combo(p: &mut Painter, _snap: &Snapshot) {
    let n = COMBO.load(std::sync::atomic::Ordering::Relaxed);
    let rows = if n > 1 {
        vec![(format!("Combo: {n}"), ACCENT)]
    } else {
        vec![("Combo: 0".to_string(), DIM)]
    };
    panel_text(p, 64.0, &rows, store().flag(registry::combo_counter::BACKGROUND));
}

pub fn draw_health(p: &mut Painter, snap: &Snapshot) {
    let max = if snap.hardcore { 20.0 } else { 20.0 };
    let mut rows = vec![(
        format!("Health: {:.1}/{:.0}", snap.health, max),
        health_color((snap.health / max).clamp(0.0, 1.0)),
    )];
    if store().flag(registry::health_display::ABSORPTION) && snap.health > max {
        rows.push((format!("Absorption: {:.1}", snap.health - max), MID));
    }
    panel_text(p, 96.0, &rows, store().flag(registry::health_display::BACKGROUND));
}

pub fn draw_kills(p: &mut Painter, _snap: &Snapshot) {
    let kills = KILLS.load(std::sync::atomic::Ordering::Relaxed);
    let mut rows = vec![(format!("Kills: {kills}"), WHITE)];
    if store().flag(registry::kill_counter::DEATHS) {
        let deaths = DEATHS.load(std::sync::atomic::Ordering::Relaxed);
        rows.push((format!("Deaths: {deaths}"), DIM));
        if deaths > 0 {
            rows.push((format!("K/D: {:.2}", kills as f32 / deaths as f32), ACCENT));
        }
    }
    panel_text(p, 76.0, &rows, store().flag(registry::kill_counter::BACKGROUND));
}

pub fn draw_reach(p: &mut Painter, _snap: &Snapshot) {
    let decimals = store().num(registry::reach_display::DECIMALS) as usize;
    let rows = match last_reach() {
        Some((d, age)) if age < 2.0 => vec![(
            format!("Reach: {d:.decimals$}"),
            if d > 3.0 { WHITE } else { GOOD },
        )],
        _ => vec![("Reach".to_string(), DIM)],
    };
    panel_text(p, 84.0, &rows, store().flag(registry::reach_display::BACKGROUND));
}

pub fn draw_target(p: &mut Painter, snap: &Snapshot) {
    let mut rows = Vec::new();
    match &snap.target_info {
        Some(t) => {
            rows.push((t.name.clone(), WHITE));
            if store().flag(registry::target_hud::SHOW_HEALTH) {
                let share = if t.max_health > 0.0 {
                    (t.health / t.max_health).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                rows.push((
                    format!("Health: {:.1}/{:.1}", t.health, t.max_health),
                    health_color(share),
                ));
            }
            if store().flag(registry::target_hud::SHOW_DISTANCE) {
                rows.push((format!("{:.1} blocks", t.distance), DIM));
            }
        }
        None => rows.push(("No target".to_string(), DIM)),
    }
    panel_text(p, 110.0, &rows, store().flag(registry::target_hud::BACKGROUND));
}

pub fn draw_ping(p: &mut Painter, snap: &Snapshot) {
    let rows = match sample_ping(snap) {
        Some(ms) => vec![(format!("Ping: {ms} ms"), ping_color(ms))],
        None => vec![("Ping: n/a".to_string(), DIM)],
    };
    panel_text(p, 76.0, &rows, store().flag(registry::ping_display::BACKGROUND));
}

fn ping_color(ms: i32) -> u32 {
    match ms {
        0..=100 => GOOD,
        101..=250 => MID,
        _ => BAD,
    }
}

pub fn draw_ping_graph(p: &mut Painter, snap: &Snapshot) {
    push_sample(snap);
    let hist = PING_HISTORY.lock();
    let samples = store().num(registry::ping_graph::SAMPLES) as usize;
    let w = 92.0;
    let h = 26.0;
    let background = store().flag(registry::ping_graph::BACKGROUND);
    if background {
        p.fill(0.0, 0.0, w, h, BACK);
    }
    let mut peak = 1_i32;
    for v in hist.iter() {
        peak = peak.max(*v);
    }
    let n = samples.max(1);
    let col_w = (w - PAD * 2.0) / n as f32;
    let base = h - PAD - LINE_HEIGHT;
    let chart_h = base - PAD;
    let mut col = 0_u32;
    for v in hist.iter().rev().take(n) {
        let x = w - PAD - (col as f32 + 1.0) * col_w;
        let share = (*v as f32 / peak as f32).clamp(0.05, 1.0);
        let bar_h = (chart_h * share).max(1.0);
        p.fill(x, base - bar_h, (col_w - 1.0).max(1.0), bar_h, ping_color(*v));
        col += 1;
    }
    if let Some(last) = hist.last() {
        p.text_plain(&format!("{last} ms"), PAD, h - LINE_HEIGHT - 1.0, ping_color(*last), true);
    }
}

fn key_box(
    p: &mut Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    pressed: bool,
    background: bool,
) {
    let fill = if pressed {
        0xF000_0000 | ACCENT
    } else if background {
        BACK
    } else {
        0x6000_0000
    };
    p.fill(x, y, w, h, fill);
    let tw = p.atlas.font.width_str(label);
    p.text_plain(
        label,
        x + (w - tw) / 2.0,
        y + (h - LINE_HEIGHT) / 2.0 + 1.0,
        if pressed { WHITE } else { DIM },
        true,
    );
}

pub fn draw_keystrokes(p: &mut Painter, snap: &Snapshot) {
    let flags = snap.move_flags;
    use crate::session::{MOVE_BACK, MOVE_FORWARD, MOVE_JUMP, MOVE_LEFT, MOVE_RIGHT};
    let show_mouse = store().flag(registry::keystrokes::SHOW_MOUSE);
    let background = store().flag(registry::keystrokes::BACKGROUND);
    let k = 17.0_f32;
    let gap = 2.0;
    let total_w = k * 3.0 + gap * 2.0;
    let mut y = 0.0;
    key_box(p, gap + k + gap, y, k, k, "W", flags & MOVE_FORWARD != 0, background);
    y += k + gap;
    key_box(p, gap, y, k, k, "A", flags & MOVE_LEFT != 0, background);
    key_box(p, gap + k + gap, y, k, k, "S", flags & MOVE_BACK != 0, background);
    key_box(p, gap + (k + gap) * 2.0, y, k, k, "D", flags & MOVE_RIGHT != 0, background);
    y += k + gap;
    if flags & crate::session::MOVE_SPRINT != 0 {
        key_box(p, gap, y, total_w, 11.0, "SPRINT", true, background);
        y += 11.0 + gap;
    }
    if flags & MOVE_JUMP != 0 || store().flag(registry::keystrokes::SHOW_JUMP) {
        key_box(p, gap, y, total_w, 11.0, "JUMP", flags & MOVE_JUMP != 0, background);
        y += 11.0 + gap;
    }
    if show_mouse {
        key_box(p, gap, y, total_w / 2.0 - gap / 2.0, 11.0, "LMB", cps(0) > 0 && recent_click(0), background);
        key_box(p, gap + total_w / 2.0 + gap / 2.0, y, total_w / 2.0 - gap / 2.0, 11.0, "RMB", cps(1) > 0 && recent_click(1), background);
    }
}

fn recent_click(kind: usize) -> bool {
    CLICKS[kind]
        .lock()
        .last()
        .is_some_and(|t| t.elapsed() < Duration::from_millis(120))
}

// ===== hit indicator (screen center, not a panel) =====

pub fn hit_flash() -> f32 {
    if !store().enabled(Id::HitIndicator) {
        return 0.0;
    }
    let until = FLASH_UNTIL.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0;
    let now = now_secs() as f64;
    let left = until - now;
    if left <= 0.0 {
        return 0.0;
    }
    (left / FLASH_SECS as f64).clamp(0.0, 1.0) as f32
}

pub fn draw_hit_indicator(p: &mut Painter, vw: f32, vh: f32) {
    let a = hit_flash();
    if a <= 0.01 {
        return;
    }
    let argb = ((a * 216.0) as u32) << 24 | ACCENT;
    let size = store().num(registry::hit_indicator::SIZE);
    let gap = store().num(registry::hit_indicator::GAP);
    let t = 1.5;
    let cx = vw / 2.0;
    let cy = vh / 2.0;
    for (sx, sy) in [(-1.0_f32, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let x = cx + sx * gap;
        let y = cy + sy * gap;
        p.fill(
            x + if sx < 0.0 { 0.0 } else { -size },
            y,
            size,
            t,
            argb,
        );
        p.fill(
            x,
            y + if sy < 0.0 { 0.0 } else { -size },
            t,
            size,
            argb,
        );
    }
}
