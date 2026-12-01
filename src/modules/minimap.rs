//! Minimap: a north-up terrain map around you, built from the chunks your
//! client has already loaded. The bot side scans loaded chunks into a small
//! color grid; the renderer pushes the grid into one GPU texture and samples
//! it in a HUD panel. Unexplored area stays dark; the server only ever sees
//! your normal chunk loading. This is a radar of terrain, not of entities.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use azalea_core::position::BlockPos as AzBlockPos;
use azalea_world::Instance;

use super::registry::{self, Id};
use super::store;
use crate::gui::Snapshot;
use crate::gui::painter::Painter;
#[cfg(lua_mods)]
use crate::renderer::mod_capture::{self, ImageOp, TexelFormat};

/// Grid side in blocks; one texel per block.
const GRID: usize = 128;
/// Distinct from map-item keys (`1 << 62`).
const TEXTURE_KEY: u64 = 1 << 61;

const SCAN_BUDGET: usize = 96; // columns per bot tick
const LOOK_UP: i32 = 24;
const LOOK_DOWN: i32 = 32;

struct Grid {
    /// Block coordinates of cell `[0]`.
    ox: i32,
    oz: i32,
    /// RGBA, GRID x GRID, row-major; alpha 0 marks unscanned.
    data: Vec<u8>,
    rev: u32,
}

impl Grid {
    fn new(ox: i32, oz: i32) -> Self {
        Self {
            ox,
            oz,
            data: vec![0; GRID * GRID * 4],
            rev: 1,
        }
    }

    fn index(&self, x: i32, z: i32) -> Option<usize> {
        let gx = x - self.ox;
        let gz = z - self.oz;
        if (0..GRID as i32).contains(&gx) && (0..GRID as i32).contains(&gz) {
            Some((gz as usize * GRID + gx as usize) * 4)
        } else {
            None
        }
    }
}

static GRID_M: parking_lot::Mutex<Option<Grid>> = parking_lot::Mutex::new(None);
static CURSOR: AtomicU32 = AtomicU32::new(0);
static SENT_REV: AtomicU32 = AtomicU32::new(0);

fn recenter(world: &Instance, px: i32, pz: i32) -> Grid {
    // anchor to 16 so neighboring sessions line up visually
    let ox = (px - GRID as i32 / 2) & !15;
    let oz = (pz - GRID as i32 / 2) & !15;
    let mut grid = Grid::new(ox, oz);
    // dim unexplored instead of pure black
    for cell in grid.data.chunks_exact_mut(4) {
        cell.copy_from_slice(&[16, 18, 24, 255]);
    }
    let _ = world;
    grid
}

/// Runs on the bot thread inside the world tick with a block-read budget.
pub fn tick(world: &Instance, pos: [f64; 3]) {
    let px = pos[0].floor() as i32;
    let pz = pos[2].floor() as i32;
    let mut guard = GRID_M.lock();
    let recenter_needed = match guard.as_ref() {
        Some(g) => {
            let dx = px - (g.ox + GRID as i32 / 2);
            let dz = pz - (g.oz + GRID as i32 / 2);
            dx.abs() > (GRID as i32 / 2 - 24) || dz.abs() > (GRID as i32 / 2 - 24)
        }
        None => true,
    };
    if recenter_needed {
        *guard = Some(recenter(world, px, pz));
        CURSOR.store(0, Relaxed);
    }
    let Some(grid) = guard.as_mut() else {
        return;
    };

    // scan dirty cells first (mark_dirty clears alpha), then sweep the ring
    let mut budget = SCAN_BUDGET;
    let data = &mut grid.data;
    let mut dirty: Vec<(usize, i32, i32)> = Vec::new();
    for gz in 0..GRID as i32 {
        for gx in 0..GRID as i32 {
            let idx = (gz as usize * GRID + gx as usize) * 4;
            if data[idx + 3] == 0 {
                dirty.push((idx, grid.ox + gx, grid.oz + gz));
            }
        }
    }
    dirty.sort_unstable_by_key(|(idx, _, _)| {
        let x = (idx / 4 % GRID) as i32 - (px - grid.ox);
        let z = (idx / 4 / GRID) as i32 - (pz - grid.oz);
        x * x + z * z
    });
    for (idx, x, z) in dirty.into_iter().take(budget) {
        let color = scan_column(world, x, z, px);
        data[idx..idx + 4].copy_from_slice(&color);
        budget -= 1;
    }
    if budget == 0 {
        grid.rev = grid.rev.wrapping_add(1);
        return;
    }

    // ring sweep over everything, nearest rows first
    let total = GRID * GRID;
    for _ in 0..budget.min(total) {
        let i = CURSOR.fetch_add(1, Relaxed) as usize % total;
        let gx = (i % GRID) as i32;
        let gz = (i / GRID) as i32;
        let color = scan_column(world, grid.ox + gx, grid.oz + gz, px);
        let idx = i * 4;
        if data[idx..idx + 4] != color {
            data[idx..idx + 4].copy_from_slice(&color);
            grid.rev = grid.rev.wrapping_add(1);
        }
    }
    if budget < SCAN_BUDGET {
        grid.rev = grid.rev.wrapping_add(1);
    }
}

/// Marks a block-change cell for a rescan; called from the block-change hook.
pub fn mark_dirty(x: i32, z: i32) {
    let mut guard = GRID_M.lock();
    let Some(grid) = guard.as_mut() else {
        return;
    };
    if let Some(idx) = grid.index(x, z) {
        grid.data[idx + 3] = 0;
    }
}

fn scan_column(world: &Instance, x: i32, z: i32, py: i32) -> [u8; 4] {
    use azalea::block::BlockTrait;
    let mut y = (py + LOOK_UP).min(319);
    let bottom = (py - LOOK_DOWN).max(-64);
    while y >= bottom {
        if let Some(state) = world.get_block_state(AzBlockPos::new(x, y, z)) {
            let block: Box<dyn BlockTrait> = state.into();
            let id = block.id();
            if id.ends_with("air") {
                y -= 1;
                continue;
            }
            return color_of(&id);
        }
        y -= 1;
    }
    [0, 0, 0, 255]
}

fn color_of(id: &str) -> [u8; 4] {
    let c = if id.contains("water") || id.contains("bubble") {
        [46, 88, 178]
    } else if id.contains("lava") || id.contains("magma") {
        [214, 88, 32]
    } else if id.contains("grass_block") || id.contains("moss") {
        [92, 148, 74]
    } else if id.contains("leaves") || id.contains("azalea") || id.contains("foliage") {
        [58, 108, 52]
    } else if id.contains("log") || id.contains("stem") || id.contains("wood") {
        [104, 78, 48]
    } else if id.contains("dirt") || id.contains("mud") || id.contains("podzol") || id.contains("rooted") {
        [122, 88, 58]
    } else if id.contains("sand") || id.contains("clay") {
        [218, 202, 148]
    } else if id.contains("gravel") {
        [136, 126, 126]
    } else if id.contains("snow") || id.contains("quartz") {
        [238, 240, 244]
    } else if id.contains("ice") {
        [160, 200, 240]
    } else if id.contains("deepslate") || id.contains("basalt") || id.contains("blackstone") {
        [64, 64, 70]
    } else if id.contains("netherrack") || id.contains("nylium") {
        [110, 52, 52]
    } else if id.contains("end_stone") {
        [219, 222, 158]
    } else if id.contains("obsidian") {
        [36, 24, 56]
    } else if id.contains("terracotta") {
        [152, 94, 66]
    } else if id.contains("prismarine") {
        [84, 148, 138]
    } else if id.contains("ore") || id.contains("ancient_debris") {
        [148, 108, 92]
    } else if id.contains("planks") || id.contains("wool") || id.contains("concrete") {
        [168, 148, 128]
    } else {
        [126, 128, 132] // stone family and everything unrecognized
    };
    [c[0], c[1], c[2], 255]
}

// ===== renderer side =====

fn current() -> (Vec<u8>, u32, i32, i32) {
    let guard = GRID_M.lock();
    match guard.as_ref() {
        Some(g) => (g.data.clone(), g.rev, g.ox, g.oz),
        None => (Vec::new(), 0, 0, 0),
    }
}

/// Called every rendered frame; pushes the grid into the GPU texture when it
/// changed.
#[cfg(not(lua_mods))]
pub fn texture_maintenance() {}

#[cfg(lua_mods)]
pub fn texture_maintenance() {
    if !store().enabled(Id::Minimap) {
        return;
    }
    let (data, rev, _, _) = current();
    if data.is_empty() || rev == SENT_REV.load(Relaxed) {
        return;
    }
    if SENT_REV.swap(rev, Relaxed) == 0 {
        mod_capture::send(ImageOp::Create {
            key: TEXTURE_KEY,
            w: GRID as u32,
            h: GRID as u32,
            format: TexelFormat::Rgba8,
        });
    }
    mod_capture::send(ImageOp::Write {
        key: TEXTURE_KEY,
        rect: [0, 0, GRID as u32, GRID as u32],
        bytes: data.into_boxed_slice(),
    });
}

/// HUD panel draw.
pub fn draw_minimap(p: &mut Painter, snap: &Snapshot) {
    let s = store();
    let side = s.num(registry::minimap::SIZE).clamp(64.0, 128.0);
    let zoom = s.num(registry::minimap::ZOOM).clamp(1.0, 8.0);
    let window = side * zoom; // blocks visible
    let (_, _, ox, oz) = current();
    let px = snap.feet_pos[0];
    let pz = snap.feet_pos[2];
    if s.flag(registry::minimap::BACKGROUND) {
        p.fill(-2.0, -2.0, side + 4.0, side + 4.0, 0xB0_00_00_00);
    }
    if ox == 0 && oz == 0 && GRID_M.lock().is_none() {
        return;
    }
    let window = f64::from(window);
    #[cfg(lua_mods)]
    {
        let window = f64::from(window);
        let u0 = ((px - window / 2.0) - f64::from(ox)) / GRID as f64;
        let v0 = ((pz - window / 2.0) - f64::from(oz)) / GRID as f64;
        let du = window / GRID as f64;
        p.image(
            TEXTURE_KEY,
            0.0,
            0.0,
            side,
            side,
            [u0 as f32, v0 as f32, (u0 + du) as f32, (v0 + du) as f32],
            0xFF_FF_FF_FF,
        );
    }
    #[cfg(not(lua_mods))]
    {
        p.text_plain("Needs a lua_mods build", 6.0, side / 2.0 - 5.0, 0xFF_9A_9A_9A, true);
    }
    // player marker
    let cx = side / 2.0;
    let cy = side / 2.0;
    p.fill(cx - 1.5, cy - 1.5, 3.0, 3.0, 0xFF_F2_F2_F2);
    p.fill(cx - 0.5, cy - 4.5, 1.0, 2.0, 0xFF_F2_F2_F2);
}
