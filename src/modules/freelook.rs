//! Free look: hold a key to swing the camera around without turning your
//! character. The rotation lives entirely in the renderer; the look you send
//! to the server (and your aim) stays exactly where it was.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;

use super::registry::{self, Id};
use super::store;
use crate::gui::keybinds::Bound;

static YAW_BITS: AtomicU32 = AtomicU32::new(0);
static PITCH_BITS: AtomicU32 = AtomicU32::new(0);
static DIRTY: AtomicBool = AtomicBool::new(false);

fn held(keys: &ButtonInput<KeyCode>, buttons: &ButtonInput<MouseButton>) -> bool {
    let s = store();
    if !s.enabled(Id::FreeLook) {
        return false;
    }
    match s.key(registry::free_look::KEY) {
        Bound::Key(k) => keys.pressed(k),
        Bound::Mouse(m) => buttons.pressed(m),
        Bound::Unbound => false,
    }
}

/// Called from the renderer's mouse-look system with the already-scaled turn
/// delta. Returns true when the delta drives the free camera instead of the
/// player's look.
pub fn consume(
    dx: f32,
    dy: f32,
    keys: &ButtonInput<KeyCode>,
    buttons: &ButtonInput<MouseButton>,
    free_cam: bool,
) -> bool {
    if free_cam {
        return false;
    }
    let on = held(keys, buttons);
    if !on {
        if DIRTY.swap(false, Relaxed) {
            YAW_BITS.store(0, Relaxed);
            PITCH_BITS.store(0, Relaxed);
        }
        return false;
    }
    DIRTY.store(true, Relaxed);
    let yaw = f32::from_bits(YAW_BITS.load(Relaxed)) + dx;
    let wrapped = if yaw > 180.0 {
        yaw - 360.0
    } else if yaw < -180.0 {
        yaw + 360.0
    } else {
        yaw
    };
    YAW_BITS.store(wrapped.to_bits(), Relaxed);
    let pitch = (f32::from_bits(PITCH_BITS.load(Relaxed)) + dy).clamp(-89.0, 89.0);
    PITCH_BITS.store(pitch.to_bits(), Relaxed);
    true
}

/// Camera-only rotation offset in degrees, applied on top of the player look.
pub fn offset() -> (f32, f32) {
    (
        f32::from_bits(YAW_BITS.load(Relaxed)),
        f32::from_bits(PITCH_BITS.load(Relaxed)),
    )
}
