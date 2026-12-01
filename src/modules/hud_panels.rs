#![cfg_attr(not(feature = "click_gui"), allow(unused_imports))]

use bevy::math::Vec2;

use super::registry::Id;
use super::store;
use crate::gui::Snapshot;
use crate::gui::hud_layout::{Anchor, ElementId, Hud, ModPanel};
use crate::gui::painter::Painter;
use crate::lang::Key;

pub struct Panel {
    pub module: Id,
    pub def: ModPanel,
    pub label: Key,
    pub draw: fn(&mut Painter, &Snapshot),
}

#[cfg(feature = "click_gui")]
const PANELS: &[Panel] = &[
    Panel {
        module: Id::ExtraHud,
        def: ModPanel {
            key: "mod:builtin.extra_hud/armor",
            label: "",
            w: 82.0,
            h: 34.0,
            anchor: Anchor::Bottom,
            offset: Vec2::new(-168.0, 0.0),
        },
        label: Key::of("modmsg.hud_panel.armor"),
        draw: super::extra_hud::draw_armor,
    },
    Panel {
        module: Id::CpsCounter,
        def: ModPanel { key: "mod:builtin.combat_hud/cps", label: "", w: 56.0, h: 13.0, anchor: Anchor::TopRight, offset: Vec2::new(-2.0, 26.0) },
        label: Key::of("modmsg.hud_panel.cps"),
        draw: super::combat_hud::draw_cps,
    },
    Panel {
        module: Id::ComboCounter,
        def: ModPanel { key: "mod:builtin.combat_hud/combo", label: "", w: 66.0, h: 13.0, anchor: Anchor::TopRight, offset: Vec2::new(-2.0, 44.0) },
        label: Key::of("modmsg.hud_panel.combo"),
        draw: super::combat_hud::draw_combo,
    },
    Panel {
        module: Id::HealthDisplay,
        def: ModPanel { key: "mod:builtin.combat_hud/health", label: "", w: 104.0, h: 13.0, anchor: Anchor::TopLeft, offset: Vec2::new(2.0, 26.0) },
        label: Key::of("modmsg.hud_panel.health"),
        draw: super::combat_hud::draw_health,
    },
    Panel {
        module: Id::KillCounter,
        def: ModPanel { key: "mod:builtin.combat_hud/kills", label: "", w: 82.0, h: 26.0, anchor: Anchor::TopLeft, offset: Vec2::new(2.0, 44.0) },
        label: Key::of("modmsg.hud_panel.kills"),
        draw: super::combat_hud::draw_kills,
    },
    Panel {
        module: Id::PingDisplay,
        def: ModPanel { key: "mod:builtin.combat_hud/ping", label: "", w: 78.0, h: 13.0, anchor: Anchor::TopLeft, offset: Vec2::new(2.0, 76.0) },
        label: Key::of("modmsg.hud_panel.ping"),
        draw: super::combat_hud::draw_ping,
    },
    Panel {
        module: Id::PingGraph,
        def: ModPanel { key: "mod:builtin.combat_hud/ping_graph", label: "", w: 92.0, h: 30.0, anchor: Anchor::TopLeft, offset: Vec2::new(2.0, 94.0) },
        label: Key::of("modmsg.hud_panel.ping_graph"),
        draw: super::combat_hud::draw_ping_graph,
    },
    Panel {
        module: Id::ReachDisplay,
        def: ModPanel { key: "mod:builtin.combat_hud/reach", label: "", w: 88.0, h: 13.0, anchor: Anchor::Bottom, offset: Vec2::new(60.0, -44.0) },
        label: Key::of("modmsg.hud_panel.reach"),
        draw: super::combat_hud::draw_reach,
    },
    Panel {
        module: Id::TargetHud,
        def: ModPanel { key: "mod:builtin.combat_hud/target", label: "", w: 114.0, h: 39.0, anchor: Anchor::Top, offset: Vec2::new(0.0, 2.0) },
        label: Key::of("modmsg.hud_panel.target"),
        draw: super::combat_hud::draw_target,
    },
    Panel {
        module: Id::Keystrokes,
        def: ModPanel { key: "mod:builtin.combat_hud/keystrokes", label: "", w: 60.0, h: 64.0, anchor: Anchor::BottomRight, offset: Vec2::new(-2.0, -64.0) },
        label: Key::of("modmsg.hud_panel.keystrokes"),
        draw: super::combat_hud::draw_keystrokes,
    },
    Panel {
        module: Id::Waypoints,
        def: ModPanel { key: "mod:builtin.extras/waypoints", label: "", w: 150.0, h: 90.0, anchor: Anchor::TopRight, offset: Vec2::new(-2.0, 62.0) },
        label: Key::of("modmsg.hud_panel.waypoints"),
        draw: super::extras::draw_waypoints,
    },
    Panel {
        module: Id::InventoryHud,
        def: ModPanel { key: "mod:builtin.extras/inventory", label: "", w: 170.0, h: 80.0, anchor: Anchor::BottomLeft, offset: Vec2::new(2.0, -84.0) },
        label: Key::of("modmsg.hud_panel.inventory"),
        draw: super::extras::draw_inventory_hud,
    },
    Panel {
        module: Id::ItemCounter,
        def: ModPanel { key: "mod:builtin.extras/item_counter", label: "", w: 120.0, h: 13.0, anchor: Anchor::BottomRight, offset: Vec2::new(-2.0, -18.0) },
        label: Key::of("modmsg.hud_panel.item_counter"),
        draw: super::extras::draw_item_counter,
    },
    Panel {
        module: Id::ItemDurability,
        def: ModPanel { key: "mod:builtin.extras/durability", label: "", w: 96.0, h: 26.0, anchor: Anchor::Bottom, offset: Vec2::new(60.0, -60.0) },
        label: Key::of("modmsg.hud_panel.durability"),
        draw: super::extras::draw_item_durability,
    },
    Panel {
        module: Id::Minimap,
        def: ModPanel { key: "mod:builtin.minimap/map", label: "", w: 128.0, h: 128.0, anchor: Anchor::TopLeft, offset: Vec2::new(2.0, 2.0) },
        label: Key::of("modmsg.hud_panel.minimap"),
        draw: super::minimap::draw_minimap,
    },
];
#[cfg(not(feature = "click_gui"))]
const PANELS: &[Panel] = &[];

pub struct TextPanel<'p, 'a> {
    p: &'p mut Painter<'a>,
    w: f32,
    y: f32,
}

impl<'p, 'a> TextPanel<'p, 'a> {
    pub const PAD: f32 = 4.0;
    const BACKGROUND: u32 = 0x9000_0000;
    const BAR_H: f32 = 3.0;
    const BAR_GAP: f32 = 2.0;
    const BAR_BACK: u32 = 0xFF40_4040;

    pub const fn height(lines: usize, bars: usize) -> f32 {
        Self::PAD * 2.0
            + crate::text::LINE_HEIGHT * lines as f32
            + (Self::BAR_H + Self::BAR_GAP * 2.0) * bars as f32
    }

    pub fn new(p: &'p mut Painter<'a>, w: f32) -> Self {
        TextPanel { p, w, y: Self::PAD }
    }

    fn row(&mut self, h: f32) {
        let top = if self.y == Self::PAD { 0.0 } else { self.y };
        self.p
            .fill(0.0, top, self.w, self.y + h - top, Self::BACKGROUND);
    }

    pub fn text(&mut self, text: &str, rgb: u32) {
        self.row(crate::text::LINE_HEIGHT);
        let inner = self.w - Self::PAD * 2.0;
        let font = &self.p.atlas.font;
        let shown = if font.width_str(text) <= inner {
            std::borrow::Cow::Borrowed(text)
        } else {
            let mut cut = String::new();
            for c in text.chars() {
                cut.push(c);
                if font.width_str(&cut) + font.width_str("...") > inner {
                    cut.pop();
                    break;
                }
            }
            std::borrow::Cow::Owned(cut + "...")
        };
        self.p.text_plain(&shown, Self::PAD, self.y, rgb, true);
        self.y += crate::text::LINE_HEIGHT;
    }

    pub fn bar(&mut self, share: f32, rgb: u32) {
        self.row(Self::BAR_H + Self::BAR_GAP * 2.0);
        let inner = self.w - Self::PAD * 2.0;
        let y = self.y + Self::BAR_GAP;
        self.p
            .fill(Self::PAD, y, inner, Self::BAR_H, Self::BAR_BACK);
        let share = share.clamp(0.0, 1.0);
        if share > 0.0 {
            self.p.fill(
                Self::PAD,
                y,
                (inner * share).max(1.0),
                Self::BAR_H,
                0xFF00_0000 | rgb,
            );
        }
        self.y = y + Self::BAR_H + Self::BAR_GAP;
    }
}

impl Drop for TextPanel<'_, '_> {
    fn drop(&mut self) {
        if self.y > Self::PAD {
            self.p
                .fill(0.0, self.y, self.w, Self::PAD, Self::BACKGROUND);
        }
    }
}

pub const COUNT: usize = PANELS.len();
const _: () = assert!(COUNT <= crate::gui::hud_layout::MOD_PANELS);

pub fn def(i: usize) -> Option<ModPanel> {
    PANELS.get(i).map(|p| ModPanel {
        label: p.label.get(),
        ..p.def
    })
}

pub fn draw(p: &mut Painter, vw: f32, vh: f32, snap: &Snapshot, hud: &mut Hud) {
    let s = store();
    for (i, panel) in PANELS.iter().enumerate() {
        if s.enabled(panel.module) {
            hud.draw(p, vw, vh, ElementId::mod_panel_slot(i), |p| {
                (panel.draw)(p, snap)
            });
        }
    }
}
