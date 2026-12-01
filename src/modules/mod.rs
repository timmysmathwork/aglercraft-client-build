#![cfg_attr(not(feature = "click_gui"), allow(dead_code))]

mod edge;
pub(crate) use edge::{Edge, MS_PER_TICK, Phase, delay_ticks, roll};

pub mod better_tooltips;
pub mod blocks;
pub mod chat_math;
pub mod chat_translator;
pub mod combat_hud;
pub mod commands;
pub mod coord_logger;
pub mod extra_hud;
pub mod extras;
pub mod freecam;
pub mod freelook;
pub mod fullbright;
pub mod gamemode_notifier;
pub mod hooks;
pub mod hud_panels;
pub mod list;
pub mod minimap;
pub mod nametags;
pub mod new_chunks;
pub mod no_render;
pub(crate) mod outline;
pub(crate) mod nearby;
#[cfg(feature = "click_gui")]
pub mod persist;
pub mod place;
pub mod registry;
#[cfg(lua_mods)]
pub mod script;
pub mod sent;
pub mod sneak;
pub mod special;
mod turn;
pub mod visual;
#[cfg(feature = "click_gui")]
mod store;
#[cfg(not(feature = "click_gui"))]
#[path = "store_stub.rs"]
mod store;
mod value;
pub mod zoom;

pub use store::{Store, flush_changed, save, store};
pub use value::Value;

pub(crate) fn hands_off(st: &crate::session::SharedState) -> bool {
    !st.in_world
        || st.screen_open
        || st.session.dead
        || st.session.gamemode == crate::session::Gamemode::Spectator
}

#[cfg_attr(not(feature = "click_gui"), allow(dead_code))]
pub fn builtin_button(ix: registry::ModuleIx, key: &'static str, _now: f32) -> ButtonAction {
    if ix == registry::ModuleIx::from(registry::Id::ScreenshotManager) && key == "open_folder" {
        crate::modules::extras::open_screenshot_folder();
    }
    ButtonAction::None
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonAction {
    None,
    Close,
}

#[cfg_attr(not(feature = "click_gui"), allow(dead_code))]
pub fn builtin_button_text(
    _ix: registry::ModuleIx,
    _key: &'static str,
    text: &'static str,
    _now: f32,
) -> &'static str {
    text
}
