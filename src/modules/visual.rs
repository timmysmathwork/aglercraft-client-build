//! Client-side visual modules: damage tint, hit overlay strength, the time
//! override and the tab list customizer. Everything here only changes how
//! the world is drawn on this client; nothing is sent to the server.

use super::registry::{self, Id, options};
use super::store;
use super::Value;
use crate::gui::painter::Painter;
use crate::lang::Key;

#[cfg(feature = "click_gui")]
pub(super) fn color(slot: usize) -> u32 {
    match store().value(slot) {
        Some(Value::Color(c)) => c,
        _ => 0xF2_F2_F2_FF,
    }
}

#[cfg(not(feature = "click_gui"))]
pub(super) fn color(_slot: usize) -> u32 {
    0xF2_F2_F2_FF
}

/// RRGGBBAA storage format -> AARRGGBB draw format.
pub(super) fn argb(c: u32) -> u32 {
    ((c & 0xFF) << 24) | (c >> 8)
}

options! {
    /// Time of day the sky is drawn with.
    pub enum DayTime {
        Day = "Day",
        Noon = "Noon",
        Sunset = "Sunset",
        Night = "Night",
        Midnight = "Midnight",
    }
}

// ===== damage tint =====

static UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn now_millis() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as f64)
        .unwrap_or(0.0)
}

pub fn note_damage() {
    let s = store();
    let dur = s.num(registry::damage_tint::DURATION).clamp(0.05, 5.0);
    UNTIL.store(
        (now_millis() + dur as f64 * 1000.0) as u64,
        std::sync::atomic::Ordering::Relaxed,
    );
}

pub fn draw_damage_tint(p: &mut Painter, vw: f32, vh: f32) {
    let s = store();
    if !s.enabled(Id::DamageTint) {
        return;
    }
    let dur = s.num(registry::damage_tint::DURATION).clamp(0.05, 5.0);
    let left = UNTIL.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0
        - now_millis() / 1000.0;
    if left <= 0.0 {
        return;
    }
    let a = ((left / dur as f64).clamp(0.0, 1.0)) as f32;
    let c = color(registry::damage_tint::COLOR.0 as usize);
    let alpha = ((c & 0xFF) as f32 * a) as u32;
    p.fill(0.0, 0.0, vw, vh, (alpha << 24) | (c >> 8));
}

// ===== hit overlay strength =====

pub fn hit_strength(alpha: f32) -> f32 {
    let s = store();
    if !s.enabled(Id::HitColor) {
        return alpha;
    }
    (alpha * s.num(registry::hit_color::STRENGTH)).clamp(0.0, 1.0)
}

// ===== time changer (client-side sky only) =====

pub fn game_time_override(current: u64) -> u64 {
    let s = store();
    if !s.enabled(Id::TimeChanger) {
        return current;
    }
    let ticks = match s.choice(registry::time_changer::TIME) {
        DayTime::Day => 1_000,
        DayTime::Noon => 6_000,
        DayTime::Sunset => 12_200,
        DayTime::Night => 13_600,
        DayTime::Midnight => 18_000,
    };
    (current / 24_000) * 24_000 + ticks
}

// ===== tab list customizer =====

pub fn ping_numbers() -> bool {
    let s = store();
    s.enabled(Id::TabListCustomizer) && s.flag(registry::tab_list_customizer::PING_NUMBERS)
}

pub fn ping_icons() -> bool {
    let s = store();
    !s.enabled(Id::TabListCustomizer) || s.flag(registry::tab_list_customizer::ICONS)
}
