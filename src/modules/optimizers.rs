//! Performance modules for the two heavy spots in crystal PvP: end-crystal
//! rendering (beams and entities) and the smoke charged respawn anchors give
//! off. Both only change what this client draws or emits; the server keeps
//! full control of the underlying entities and blocks.

use azalea_registry::builtin::EntityKind;

use super::registry::{self, Id, options};
use super::store;

options! {
    /// How much smoke a charged anchor spawns.
    pub enum AnchorParticles {
        All = "All",
        Reduced = "Reduced",
        None = "None",
    }
}

// ===== crystal optimizer =====

/// Whether the beam a crystal aims at its target block is drawn. `dist_sq` is
/// the squared distance from the camera to the crystal.
pub fn crystal_beam_drawn(dist_sq: f32) -> bool {
    let s = store();
    if !s.enabled(Id::CrystalOptimizer) {
        return true;
    }
    if !s.flag(registry::crystal_optimizer::BEAMS) {
        return false;
    }
    let max = s.num(registry::crystal_optimizer::BEAM_RANGE).clamp(16.0, 256.0);
    dist_sq <= max * max
}

/// Whether an end-crystal entity is drawn at all. `dist_sq` is the squared
/// distance from the camera to the crystal. Non-crystals always pass.
pub fn crystal_entity_drawn(kind: EntityKind, dist_sq: f32) -> bool {
    if kind != EntityKind::EndCrystal {
        return true;
    }
    let s = store();
    if !s.enabled(Id::CrystalOptimizer) {
        return true;
    }
    let max = s.num(registry::crystal_optimizer::RANGE).clamp(32.0, 256.0);
    dist_sq <= max * max
}

// ===== anchor optimizer =====

/// What the animate tick should do with one charged anchor this tick.
#[derive(Clone, Copy)]
pub struct AnchorPlan {
    /// Emit the reverse-portal smoke particle only when a 1-in-`rate` roll
    /// succeeds. 1 is every tick, the vanilla rate; 0 is never.
    pub rate: u32,
    /// Whether the ambient hum may play.
    pub sound: bool,
}

impl AnchorPlan {
    const VANILLA: AnchorPlan = AnchorPlan {
        rate: 1,
        sound: true,
    };
}

/// `cell` is the anchor's block cell; `eye` is where the camera is. When the
/// module is off, or the anchor is inside the range you picked, the plan keeps
/// the vanilla rate (or applies your particle setting inside the range).
pub fn anchor_plan(cell: [i32; 3], eye: &[f64; 3]) -> AnchorPlan {
    let s = store();
    if !s.enabled(Id::AnchorOptimizer) {
        return AnchorPlan::VANILLA;
    }
    let max = s.num(registry::anchor_optimizer::RANGE).clamp(8.0, 64.0);
    let dx = f64::from(cell[0]) + 0.5 - eye[0];
    let dy = f64::from(cell[1]) + 0.5 - eye[1];
    let dz = f64::from(cell[2]) + 0.5 - eye[2];
    if dx * dx + dy * dy + dz * dz > f64::from(max) * f64::from(max) {
        return AnchorPlan {
            rate: 0,
            sound: false,
        };
    }
    let rate = match s.choice(registry::anchor_optimizer::PARTICLES) {
        AnchorParticles::All => 1,
        AnchorParticles::Reduced => 4,
        AnchorParticles::None => 0,
    };
    AnchorPlan {
        rate,
        sound: s.flag(registry::anchor_optimizer::SOUND),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_plan_is_vanilla_until_the_module_runs() {
        // The store starts at defaults; without the module on, every anchor
        // keeps the vanilla plan, whatever cell or eye it sits at.
        let far = [i32::MAX - 8, 64, 0];
        let eye = [0.0, 64.0, 0.0];
        let plan = anchor_plan(far, &eye);
        assert_eq!(plan.rate, 1);
        assert!(plan.sound);
    }
}
