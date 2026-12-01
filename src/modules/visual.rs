//! Client-side visual modules: custom crosshair, damage tint, hit overlay
//! strength, time and weather overrides, boss bar and tab list customizers
//! and particle density. Everything here only changes how the world is
//! drawn on this client; nothing is sent to the server.

use super::registry::{self, Id, Options, options};
use super::store;
use super::Value;
use crate::gui::Snapshot;
use crate::gui::painter::Painter;
use crate::lang::Key;
use crate::util::particles::ParticleStatus;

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
    /// Shape of the custom crosshair.
    pub enum CrossStyle {
        Cross = "Cross",
        Dot = "Dot",
        Circle = "Circle",
    }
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

options! {
    /// Client-side weather the world is drawn with.
    pub enum WeatherMode {
        Clear = "Clear",
        Rain = "Rain",
        Thunder = "Thunder",
    }
}

impl Options for ParticleStatus {
    const NAMES: &'static [&'static str] = &["All", "Decreased", "Minimal"];
    const KEYS: &'static [Key] = &[Key::NONE; 3];
    fn from_index(i: u8) -> Self {
        match i {
            1 => ParticleStatus::Decreased,
            2 => ParticleStatus::Minimal,
            _ => ParticleStatus::All,
        }
    }
}

// ===== custom crosshair =====

pub fn draw_crosshair(p: &mut Painter, vw: f32, vh: f32, snap: &Snapshot) -> bool {
    let s = store();
    if !s.enabled(Id::CustomCrosshair) {
        return false;
    }
    let style = s.choice(registry::custom_crosshair::STYLE);
    let size = s.num(registry::custom_crosshair::SIZE);
    let thick = s.num(registry::custom_crosshair::THICKNESS);
    let mut gap = s.num(registry::custom_crosshair::GAP);
    let outline = s.flag(registry::custom_crosshair::OUTLINE);
    let argb = argb(color(registry::custom_crosshair::COLOR.0 as usize));
    let edge = 0x90_00_00_00;
    if s.flag(registry::custom_crosshair::DYNAMIC) {
        gap += (1.0 - snap.attack_strength.clamp(0.0, 1.0)) * 4.0;
    }

    let cx = (vw / 2.0).floor();
    let cy = (vh / 2.0).floor();
    let t = thick.max(1.0);

    let mut bar = |p: &mut Painter, x: f32, y: f32, w: f32, h: f32| {
        if outline {
            p.fill(x - 1.0, y - 1.0, w + 2.0, h + 2.0, edge);
        }
        p.fill(x, y, w, h, argb);
    };

    match style {
        CrossStyle::Cross => {
            let half = t / 2.0;
            bar(p, cx - gap - size, cy - half, size, t);
            bar(p, cx + gap, cy - half, size, t);
            bar(p, cx - half, cy - gap - size, t, size);
            bar(p, cx - half, cy + gap, t, size);
        }
        CrossStyle::Dot => {
            bar(p, cx - size / 2.0, cy - size / 2.0, size, size);
        }
        CrossStyle::Circle => {
            let r = gap + size / 2.0;
            let steps = 28;
            for i in 0..steps {
                let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                let x = cx + a.cos() * r - t / 2.0;
                let y = cy + a.sin() * r - t / 2.0;
                bar(p, x, y, t, t);
            }
        }
    }
    true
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

// ===== weather changer (client-side sky and ambience only) =====

pub fn weather_rain(base: f32) -> f32 {
    let s = store();
    if !s.enabled(Id::WeatherChanger) {
        return base;
    }
    match s.choice(registry::weather_changer::WEATHER) {
        WeatherMode::Clear => 0.0,
        WeatherMode::Rain | WeatherMode::Thunder => 1.0,
    }
}

pub fn weather_thunder(base: f32) -> f32 {
    let s = store();
    if !s.enabled(Id::WeatherChanger) {
        return base;
    }
    match s.choice(registry::weather_changer::WEATHER) {
        WeatherMode::Thunder => 1.0,
        _ => 0.0,
    }
}

// ===== boss bar customizer =====

pub fn boss_bar_scale() -> f32 {
    let s = store();
    if !s.enabled(Id::BossBarCustomizer) {
        return 1.0;
    }
    s.num(registry::boss_bar_customizer::SCALE).clamp(0.5, 2.0)
}

pub fn boss_bar_title() -> bool {
    let s = store();
    !s.enabled(Id::BossBarCustomizer) || s.flag(registry::boss_bar_customizer::TITLE)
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

// ===== custom particles =====

pub fn particle_status(base: ParticleStatus) -> ParticleStatus {
    let s = store();
    if !s.enabled(Id::CustomParticles) {
        return base;
    }
    s.choice(registry::custom_particles::STATUS)
}
