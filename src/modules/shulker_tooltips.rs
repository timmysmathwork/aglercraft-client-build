//! Shulker Tooltips: a dedicated module for previewing shulker boxes on
//! hover. When it is on it takes over shulker boxes entirely (Better Tooltips'
//! Containers setting keeps applying to every other container item); when it
//! is off, shulker boxes fall back to Better Tooltips as before.

use super::registry::{self, Id, options};
use super::store;

options! {
    /// How a shulker box's contents are shown.
    pub enum ShulkerStyle {
        Grid = "Grid",
        List = "List",
        Both = "Both",
    }
}

/// The snapshot of this module's settings the tooltip builder needs. `None`
/// while the module is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opts {
    pub style: ShulkerStyle,
    pub counts: bool,
    pub max_rows: usize,
}

pub fn opts() -> Option<Opts> {
    let s = store();
    if !s.enabled(Id::ShulkerTooltips) {
        return None;
    }
    Some(Opts {
        style: s.choice(registry::shulker_tooltips::STYLE),
        counts: s.flag(registry::shulker_tooltips::SHOW_COUNT),
        max_rows: s.num(registry::shulker_tooltips::MAX_ROWS).clamp(4.0, 16.0) as usize,
    })
}

/// Whether this item id is a shulker box of any dye.
pub fn is_shulker(item: &str) -> bool {
    item == "shulker_box" || item.ends_with("_shulker_box")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_shulker_ids_match() {
        assert!(is_shulker("shulker_box"));
        assert!(is_shulker("red_shulker_box"));
        assert!(!is_shulker("chest"));
        assert!(!is_shulker("shulker_box_shell"));
    }

    #[test]
    fn opts_are_none_until_the_module_runs() {
        assert!(opts().is_none());
    }
}
