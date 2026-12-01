//! The desktop pages: the module list with its search and filter chips, the
//! keybind list, the profile manager and the about page. Settings and the mod
//! store keep their renderers; these pages are laid out inside the window's
//! main area, past the sidebar.

use super::{ClickGuiState, Filter, Page, Ui, Window, row_pill, search_field, text_y, theme};
use crate::gui::painter::Painter;
use crate::modules::registry::{Category, ModuleDef};
use crate::modules::store;
use crate::modules::profiles;
use crate::text::contains_ci;

const LIST_PAD: f32 = 6.0;
const NAME_W: f32 = 112.0;
const COL_GAP: f32 = 6.0;
const SETTINGS_BTN_PAD: f32 = 6.0;
const BADGE_H: f32 = 11.0;
const RED: u32 = 0xFF_55_55;

fn cat_tag(cat: Category) -> &'static str {
    match cat {
        Category::PvpHud => "HUD",
        Category::Visual => "VIS",
        Category::Utility => "UTL",
        Category::Performance => "PRF",
        Category::Interface => "INT",
    }
}

fn width_of(p: &Painter, text: &str) -> f32 {
    p.atlas.font.width_str(text)
}

impl ClickGuiState {
    /// The module table: search box, filter chips, then the rows with their
    /// descriptions, category badges, Settings buttons and toggle pills.
    pub(super) fn page_modules(&mut self, p: &mut Painter, ui: &Ui, active: bool) {
        let look = self.look;
        let (mx, my, mw, mh) = self.main;
        let inner = mw - 2.0 * LIST_PAD;

        // Search box.
        let sh = if cfg!(feature = "module_panel") {
            22.0
        } else {
            17.0
        };
        let sy = my + 6.0;
        let search_w = inner * 0.72;
        let hovering_search = active && ui.hovering(mx + LIST_PAD, sy, search_w, sh);
        if hovering_search && ui.input.left_click && !self.keys_searching() {
            self.field.focused = true;
        }
        p.rounded_rect(mx + LIST_PAD, sy, search_w, sh, 5.0, look.chip());
        theme::icon(
            p,
            theme::Icon::Search,
            mx + LIST_PAD + 6.0,
            sy + (sh - 8.0) * 0.5,
            look.text_dim(),
        );
        self.arm_search(ui, mx + LIST_PAD + 18.0, sy + 3.0, search_w - 24.0, sh - 6.0);
        self.sync_pointer(ui, active && self.field.focused);
        search_field(
            p,
            look,
            Some(&self.mouse_input),
            &mut self.field,
            mx + LIST_PAD + 18.0,
            sy + 3.0,
            search_w - 24.0,
            sh - 6.0,
            crate::lang::tr!("clickgui.panel.search_hint"),
        );

        // Filter chips.
        let cy = sy + sh + 5.0;
        let mut chips: Vec<(Filter, &str)> = vec![
            (Filter::All, crate::lang::tr!("clickgui.filter.all")),
            (Filter::Enabled, crate::lang::tr!("clickgui.filter.enabled")),
        ];
        for cat in Category::ALL {
            chips.push((Filter::Category(cat), cat.label()));
        }
        let mut cx = mx + LIST_PAD;
        for (f, label) in chips {
            let tw = width_of(p, label) + 2.0 * 8.0;
            let on = self.filter == f;
            let over = active && ui.hovering(cx, cy, tw, CHIP_H_pub());
            let bg = if on {
                look.accent()
            } else if over {
                look.row_hover()
            } else {
                look.chip()
            };
            p.rounded_rect(cx, cy, tw, CHIP_H_pub(), 4.0, bg);
            p.text_plain(
                label,
                cx + 8.0,
                text_y(cy, CHIP_H_pub()),
                if on { theme::TEXT_ON } else { look.text() },
                look.shadow,
            );
            if over && ui.input.left_click {
                self.filter = f;
            }
            cx += tw + 4.0;
        }

        // The list itself.
        let top = cy + CHIP_H_pub() + 4.0;
        let view_h = (my + mh - 4.0 - top).max(0.0);
        let query = self.field.text.clone();
        let mut visible: Vec<&'static ModuleDef> = Vec::new();
        for m in Category::ALL.iter().flat_map(|c| c.modules()) {
            if !store().allowed(m.id) || !self.filter.picks(m) {
                continue;
            }
            if !query.is_empty()
                && !(contains_ci(m.label(), &query)
                    || contains_ci(m.name, &query)
                    || m.aliases().iter().any(|a| contains_ci(a, &query)))
            {
                continue;
            }
            visible.push(m);
        }
        // Keep the Enter key pointed at the first thing on screen.
        self.matches = visible.iter().map(|m| m.id).collect();

        let mut content_h = visible.len() as f32 * (look.row_h + 3.0) + 4.0;
        if let Some(id) = self.expanded
            && store().allowed(id)
        {
            content_h += self.settings_height(id);
        }
        let scroll = self.scroll(Window::Main, ui, active, content_h, view_h);
        let guard = p.push_clip(mx, top, mw, view_h);
        self.band = (top, top + view_h);
        let mut ry = top + 2.0 - scroll;
        let outlined = self.outlined();
        for m in visible.iter() {
            let hovered = self.module_row(p, ui, mx + LIST_PAD, ry, inner, m, outlined == Some(m.id), active);
            if hovered {
                if ui.input.right_click {
                    self.toggle_settings(m.id);
                }
            }
            ry += look.row_h + 3.0;
            if self.expanded == Some(m.id) {
                ry = self.settings(p, ui, mx + LIST_PAD, ry, inner, m.id, active);
            }
        }
        if visible.is_empty() {
            let line = if query.is_empty() {
                crate::lang::tr!("clickgui.panel.nothing_allowed")
            } else {
                crate::lang::tr!("clickgui.no_match")
            };
            self.label(p, line, mx + LIST_PAD + 4.0, ry + 2.0, inner - 8.0, look.text_dim());
        }
        p.pop_clip(guard);
    }

    /// One row: name, description, category badge, Settings button, pill.
    fn module_row(
        &mut self,
        p: &mut Painter,
        ui: &Ui,
        x: f32,
        y: f32,
        w: f32,
        m: &'static ModuleDef,
        outlined: bool,
        active: bool,
    ) -> bool {
        let look = self.look;
        let on = store().armed(m.id);
        let hovered = active && self.hit(ui, x, y, w, look.row_h);
        let h = look.row_h;

        p.rounded_rect(x, y, w, h, 4.0, look.chip());
        if hovered {
            p.fill(x, y, w, h, look.row_hover());
        }
        if outlined {
            p.outline(x, y, w, h, look.accent_hi());
        }

        // The pill and the Settings button anchor the right edge.
        let pill_x = (x + w - 6.0 - ROW_PILL_W_pub()).floor();
        let st_label = crate::lang::tr!("clickgui.row_settings");
        let st_w = (width_of(p, st_label) + 2.0 * SETTINGS_BTN_PAD).floor();
        let st_x = (pill_x - COL_GAP - st_w).floor();
        let tag = cat_tag(m.category);
        let badge_w = (width_of(p, tag) + 12.0).floor();
        let badge_x = (st_x - COL_GAP - badge_w).floor();

        // Name, then description into whatever is left.
        let desc_w = (badge_x - COL_GAP - (x + LIST_PAD + NAME_W)).max(24.0);
        let name_ink = if on { look.text_title() } else { look.text() };
        self.label(p, m.label(), x + 6.0, text_y(y, h), NAME_W - 4.0, name_ink);
        self.label(
            p,
            m.about(),
            x + LIST_PAD + NAME_W,
            text_y(y, h),
            desc_w,
            look.text_dim(),
        );

        // Category badge.
        p.rounded_rect(badge_x, y + (h - BADGE_H) * 0.5, badge_w, BADGE_H, 3.0, look.badge());
        p.text_plain(
            tag,
            badge_x + 6.0,
            y + (h - BADGE_H) * 0.5 + 1.5,
            look.accent_hi(),
            look.shadow,
        );

        // Settings button.
        let st_over = active && ui.hovering(st_x, y, st_w, h);
        p.rounded_rect(
            st_x,
            y + 2.0,
            st_w,
            h - 4.0,
            4.0,
            if st_over { look.nest_hi() } else { look.nest() },
        );
        p.text_plain(
            st_label,
            st_x + SETTINGS_BTN_PAD,
            text_y(y + 2.0, h - 4.0),
            if st_over { look.text() } else { look.text_dim() },
            look.shadow,
        );
        let open = self.expanded == Some(m.id);
        if open {
            p.fill(st_x + 3.0, y + h - 5.0, st_w - 6.0, 1.0, look.accent());
        }
        if st_over && ui.input.left_click {
            self.toggle_settings(m.id);
            return hovered;
        }

        // Toggle pill: clicking it or the bare row toggles the module.
        let pill_y = y + (h - ROW_PILL_H_pub()) * 0.5;
        row_pill(p, look, pill_x, pill_y, on);
        if hovered && ui.input.left_click {
            let on_pill = ui
                .mouse()
                .is_some_and(|c| inside_pub(c, pill_x, pill_y, ROW_PILL_W_pub(), ROW_PILL_H_pub()));
            let _ = on_pill;
            store().toggle(m.id);
        }
        if hovered && let Some(cursor) = ui.mouse() {
            self.tip = Some((m.about(), cursor.x, cursor.y));
        }
        hovered
    }

    /// Settings keeps its own renderer; this wrapper only matches the
    /// dispatch the other pages use.
    pub(super) fn page_config(&mut self, p: &mut Painter, ui: &Ui, active: bool) {
        let _ = active;
        self.config_window(p, ui);
    }

    /// The keybind list: one bind row per module, grouped by category.
    pub(super) fn page_keybinds(&mut self, p: &mut Painter, ui: &Ui, active: bool) {
        let look = self.look;
        let content_h = 6.0
            + Category::ALL
                .iter()
                .map(|c| {
                    let rows = c.modules().filter(|m| store().allowed(m.id)).count();
                    if rows == 0 {
                        0.0
                    } else {
                        10.0 + rows as f32 * (look.row_h + 2.0)
                    }
                })
                .sum::<f32>();
        let Some((x, top, w, _view, scroll)) = self.config_shell(
            p,
            ui,
            crate::lang::tr!("clickgui.nav.keybinds"),
            content_h,
            active,
            0.0,
        ) else {
            return;
        };
        let guard = p.push_clip(x, top, w, (self.main.3 - 18.0).max(0.0));
        self.band = (top, top + self.main.3);
        let ix = x + 4.0;
        let iw = w - 8.0;
        let mut cy = top + 4.0 - scroll;
        for cat in Category::ALL {
            let mods: Vec<&'static ModuleDef> =
                cat.modules().filter(|m| store().allowed(m.id)).collect();
            if mods.is_empty() {
                continue;
            }
            self.label(
                p,
                cat.label(),
                ix,
                cy,
                iw,
                if self.look.light() {
                    theme::TEXT_TITLE_L
                } else {
                    theme::TEXT_TITLE
                },
            );
            cy += 10.0;
            for m in mods {
                self.bind_row(p, ui, ix, cy, iw, m.id, active);
                cy += look.row_h + 2.0;
            }
        }
        p.pop_clip(guard);
    }

    /// The profile manager: rows to switch, a delete button each, and the
    /// create box at the bottom. Every change is written straight away.
    pub(super) fn page_profiles(&mut self, p: &mut Painter, ui: &Ui, active: bool) {
        let look = self.look;
        let names = profiles::names();
        let content_h = 8.0
            + names.len() as f32 * (look.row_h + 3.0)
            + 6.0
            + 26.0
            + self.profile_note.as_ref().map_or(0.0, |_| 12.0);
        let Some((x, top, w, _view, scroll)) = self.config_shell(
            p,
            ui,
            crate::lang::tr!("clickgui.nav.profiles"),
            content_h,
            active,
            0.0,
        ) else {
            return;
        };
        let guard = p.push_clip(x, top, w, (self.main.3 - 18.0).max(0.0));
        self.band = (top, top + self.main.3);
        let ix = x + 4.0;
        let iw = w - 8.0;
        let mut cy = top + 4.0 - scroll;
        let current = profiles::active();

        if current.is_empty() {
            let line = crate::lang::tr!("clickgui.profiles.unnamed");
            self.label(p, line, ix, cy, iw, look.text_dim());
            cy += look.row_h + 3.0;
        }

        for name in &names {
            let on = *name == current;
            let hovered = active && self.hit(ui, ix, cy, iw, look.row_h);
            p.rounded_rect(ix, cy, iw, look.row_h, 4.0, look.chip());
            if hovered {
                p.fill(ix, cy, iw, look.row_h, look.row_hover());
            }
            // Active badge floats by the right edge, before the trash button.
            let trash_w = 14.0;
            let trash_x = (ix + iw - trash_w).floor();
            let badge = crate::lang::tr!("clickgui.profiles.active");
            let bw = (width_of(p, badge) + 12.0).floor();
            let bx = (trash_x - 6.0 - bw).floor();
            if on {
                p.rounded_rect(bx, cy + (look.row_h - BADGE_H) * 0.5, bw, BADGE_H, 3.0, look.badge());
                p.text_plain(
                    badge,
                    bx + 6.0,
                    cy + (look.row_h - BADGE_H) * 0.5 + 1.5,
                    look.accent_hi(),
                    look.shadow,
                );
            }
            let over_trash = active && ui.hovering(trash_x, cy, trash_w, look.row_h);
            theme::icon(
                p,
                theme::Icon::Trash,
                trash_x + 3.0,
                cy + (look.row_h - 8.0) * 0.5,
                if over_trash {
                    RED | 0xFF00_0000
                } else {
                    look.text_dim()
                },
            );
            self.label(
                p,
                name,
                ix + 7.0,
                text_y(cy, look.row_h),
                bw,
                if on { look.text_title() } else { look.text() },
            );
            if over_trash && ui.input.left_click {
                match profiles::remove(name) {
                    Ok(_) => self.profile_note = None,
                    Err(e) => self.profile_note = Some(e),
                }
            } else if hovered && ui.input.left_click {
                match profiles::switch(name) {
                    Ok(_) => self.profile_note = None,
                    Err(e) => self.profile_note = Some(e),
                }
            } else if hovered && let Some(cursor) = ui.mouse() {
                self.tip = Some((
                    crate::lang::tr!("clickgui.profiles.tip"),
                    cursor.x,
                    cursor.y,
                ));
            }
            cy += look.row_h + 3.0;
        }

        // Create box.
        cy += 4.0;
        let bh = 20.0;
        let create = crate::lang::tr!("clickgui.profiles.create");
        let cw = (width_of(p, create) + 2.0 * SETTINGS_BTN_PAD).floor();
        let fx = ix;
        let fw = (iw - cw - 6.0).max(40.0);
        let cx = (fx + fw + 6.0).floor();

        let over_box = active && ui.hovering(fx, cy, fw, bh);
        if over_box && ui.input.left_click {
            self.profile_name.focused = true;
        }
        p.rounded_rect(fx, cy, fw, bh, 5.0, look.chip());
        let typing = self.profile_name.focused;
        if typing {
            self.profile_name.handle_input(ui.input);
        }
        let hint = crate::lang::tr!("clickgui.profiles.hint");
        search_field(
            p,
            look,
            None,
            &mut self.profile_name,
            fx + 6.0,
            cy + 4.0,
            fw - 12.0,
            bh - 8.0,
            hint,
        );
        let over_create = active && ui.hovering(cx, cy, cw, bh);
        p.rounded_rect(cx, cy, cw, bh, 5.0, if over_create { look.accent() } else { look.nest_hi() });
        p.text_plain(
            create,
            cx + SETTINGS_BTN_PAD,
            text_y(cy, bh),
            if over_create { theme::TEXT_ON } else { look.text() },
            look.shadow,
        );
        if over_create && ui.input.left_click {
            match profiles::create(self.profile_name.text.trim()) {
                Ok(_) => {
                    self.profile_name.clear();
                    self.profile_name.focused = false;
                    self.profile_note = None;
                }
                Err(e) => self.profile_note = Some(e),
            }
        }
        cy += bh + 4.0;
        if let Some(err) = self.profile_note.clone() {
            self.label(p, &err, ix, cy, iw, RED | 0xFF00_0000);
        }
        p.pop_clip(guard);
    }

    /// A short static page: what this is, where it comes from, what it runs.
    pub(super) fn page_about(&mut self, p: &mut Painter, ui: &Ui, active: bool) {
        let look = self.look;
        let (mx, my, mw, mh) = self.main;
        let _ = (mx, my, mw, mh, active);
        let x = mx + 14.0;
        let w = mw - 28.0;
        let mut cy = my + 16.0;
        p.text_plain(
            "TORCH",
            x,
            cy,
            if self.look.light() {
                theme::TEXT_TITLE_L
            } else {
                theme::TEXT_TITLE
            },
            look.shadow,
        );
        let vw = width_of(p, "TORCH");
        p.fill(x, cy + 11.0, vw, 1.0, look.accent());
        cy += 20.0;
        let rows = [
            format!("version {}", env!("CARGO_PKG_VERSION")),
            "A Minecraft client rebuilt from the ground up in Rust.".to_string(),
            "Minecraft versions: 26.2, 26.1.1, 1.21.11".to_string(),
            String::new(),
            "github.com/torch-client/torch-client".to_string(),
            "torchclient.com".to_string(),
            String::new(),
            "License: AGPL-3.0-or-later".to_string(),
        ];
        for row in rows {
            if row.is_empty() {
                cy += 6.0;
                continue;
            }
            p.text_plain(&row, x, cy, look.text(), look.shadow);
            cy += 12.0;
        }
        let _ = ui;
    }
}

// Small adapters so this file reads the same constants the shell owns.
fn CHIP_H_pub() -> f32 {
    if cfg!(feature = "module_panel") {
        24.0
    } else {
        14.0
    }
}
fn ROW_PILL_W_pub() -> f32 {
    if cfg!(feature = "module_panel") {
        26.0
    } else {
        21.0
    }
}
fn ROW_PILL_H_pub() -> f32 {
    if cfg!(feature = "module_panel") {
        14.0
    } else {
        11.0
    }
}
fn inside_pub(at: bevy::math::Vec2, x: f32, y: f32, w: f32, h: f32) -> bool {
    at.x >= x && at.x < x + w && at.y >= y && at.y < y + h
}
