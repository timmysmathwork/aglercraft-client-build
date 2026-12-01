use azalea::Client;

use super::sneak;
use crate::session::{SharedMutex, SharedState};

pub fn shapes_look() -> bool {
    false
}

pub fn drives_look() -> bool {
    false
}

pub fn look_delta(
    _s: &SharedState,
    _yaw: f32,
    _pitch: f32,
    _dt: f32,
    hand: (f32, f32),
) -> (f32, f32) {
    hand
}

pub fn shapes_movement() -> bool {
    sneak::enabled()
}

pub fn move_flags(s: &SharedState, keys: u8) -> u8 {
    let mut flags = keys;
    if sneak::enabled() {
        flags |= sneak::flags(s.session.flying);
    }
    flags
}

pub fn auto_jump(option: bool) -> bool {
    option
}

pub fn script_flags(base: u8) -> u8 {
    #[cfg(lua_mods)]
    return (base | super::script::moves()) & !super::script::releases();
    #[cfg(not(lua_mods))]
    base
}

pub fn sent_look(
    _bot: &Client,
    _shared: &SharedMutex,
    yaw: f32,
    pitch: f32,
    flags: u8,
) -> (f32, f32, u8) {
    (yaw, pitch, flags)
}
