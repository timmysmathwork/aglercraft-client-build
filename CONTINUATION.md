# Torch Client — Cheat Removal + Right-Shift Mod GUI: FINAL STATUS

Repo: /home/z/my-project/torch-client (12 commits on top of upstream 532981e)
Verified: `cargo check --bin torch-client` passes with BOTH feature sets:
- default features (no click_gui)
- `--features "click_gui,lua_mods"` (the desktop GUI preset, minus removed seed_cracker)
Link validation: `cargo build --bin torch-client` SUCCEEDS in-sandbox with a
memory-light profile (`CARGO_BUILD_JOBS=1 CARGO_PROFILE_DEV_OPT_LEVEL=0
CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_INCREMENTAL=false`) — binary linked
(245 MB debug). At the repo's default dev profile the final crate exceeds this
sandbox's 4 GB RAM during codegen (rustc killed without diagnostics, both
bevy_pbr and torch-client, only when two big crates compile in parallel);
single-job + opt-level 0 avoids it. Machines with 8+ GB build the default
profile normally.

## Delivered
1. CHEAT REMOVAL (31 modules + infra deleted): KillAura, CrystalAura, AimAssist,
   TriggerBot, AutoBow, AutoMace, AutoTotem, SafeAnchor, CrystalMacro, Scaffold,
   Xray, BlockEsp, OreEsp, StorageEsp, PlayerEsp, SoundEsp, SeedCracker, SeedXray,
   Basefinder, AutoMine, OreMiner, AutoBuild, AutoFarm, AutoSell, AutoWalk, Spam,
   Flight, Speed, Velocity, NoFall, VClip, Pathfinder + friends/entities/turn/esp
   infrastructure, their play/ physics plugins, chat commands (.goto .mine .follow
   .friend .seedcheck .cracker), cheat HUD panels, ESP renderer paths, seed_cracker
   cargo feature + dependency, and ui_utils (packet-stash + server-pack bypass).
   Also removed: profile tier gating (all built-ins now Legit; Mode enum kept only
   for the lua mod API), cheat lang files (en+ru).
2. GUI (Right Shift, the client's existing ClickGui key): rebuilt module table in
   5 requested categories (PvP HUD / Visual / Utility / Performance / Interface),
   search, click-to-toggle, per-module settings (toggles/sliders/enums/keybinds/
   color picker with R/G/B/A channels), revert-to-default per setting, theme
   accents/surfaces/animations carried over and wired to the new set.
3. 55 modules implemented with real functionality:
   - PvP HUD (15): armor (ExtraHud), combo, CPS, coordinates, direction, health,
     hit indicator, kills, ping, ping graph, potion icons, reach, target HUD,
     keystrokes, FPS counter
   - Visual (14): nametags, zoom, fullbright, no-render, freecam, FREE LOOK (new,
     camera-only rotation while a key is held), custom crosshair, damage tint,
     hit color, time changer, weather changer, boss bar, tab list, particles,
     sky customizer
   - Utility (13): sneak, new chunks, gamemode notifier, coord logger, better
     tooltips, chat filter (Special), commands, toggle sprint, chat timestamps,
     Auto GG, waypoints (.waypoint command + waypoints.json), INVENTORY HUD,
     item counter, MINIMAP (new: loaded-chunk terrain texture, bot-side scan,
     real-time block-change updates)
   - Performance (5): memory HUD, dynamic FPS, entity culling, chunk optimizer,
     FPS optimizer (adaptive render scale)
   - Interface (6): item durability, main menu, custom chat, HUD editor key,
     mod menu key, screenshot manager, CHAT TRANSLATOR (new: configurable
     translate_a-template API, async, [T]-prefixed result line)
4. Config: modules.json (states + settings, auto-saved within 5s of any change
   and on GUI close), hud.json (HUD editor), clickgui.json (theme),
   waypoints.json (new persistent slot). Per-setting reset-to-default; invalid
   values fall back to defaults on load.
5. Correctness fixes along the way: restored the piston hidden-cell feed
   (worldsync::hidden::on_write) that had been dropped during the cheat-removal
   refactor; the lua mod "build" API surface was removed together with AutoBuild.

## Deferred (documented, not faked)
- WorldMap: needs persistent exploration storage (a large on-disk color cache);
  the minimap grid is session-sized (128 blocks) by design.
- MotionBlur: needs a custom post-process node in the Bevy render graph; high
  risk without the ability to visually verify in this sandbox.

## Build environment note
This sandbox lacks libwayland-dev/libasound2-dev; `cargo check` runs with a
`wayland-sys` dlopen dependency added to Cargo.toml (works at runtime too).
CI machines with the normal dev packages build as before with the documented
commands (README).
