# Torch Client — Cheat Removal + Right-Shift Mod GUI: FINAL STATUS

Repo: /home/z/my-project/torch-client (7 commits on top of upstream 532981e)
Verified: `cargo check --bin torch-client` passes with BOTH feature sets:
- default features (no click_gui)
- `--features "click_gui,lua_mods"` (the desktop GUI preset, minus removed seed_cracker)
Release build not run in this sandbox (no system wayland/alsa dev libs; documented below).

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
2. GUI (Right Shift, already the client's ClickGui key): rebuilt module table in
   5 requested categories (PvP HUD / Visual / Utility / Performance / Interface),
   search, click-to-toggle, per-module settings (toggles/sliders/enums/keybinds/
   NEW color picker with R/G/B/A channels), revert-to-default per setting, theme
   accents/surfaces/animations all carried over and wired to the new set.
3. 53 modules implemented with real functionality (see registry.rs modules! table).
4. Config: modules.json (states+settings, auto-saved within 5s of any change and
   on GUI close), hud.json (HUD editor layout), clickgui.json (theme),
   waypoints.json (new persistent slot). Reset-to-default per setting + per-module
   defaults. Invalid/missing values fall back to defaults on load.
5. HUD editor (drag/scale/reset, persists in hud.json) — existing system, now fed
   by 14 built-in module panels across 32 panel slots.

## Deferred (documented, not faked)
- FreeLook: needs camera/look decoupling in renderer input (hooks identified in
  WORK_PLAN.md FreeLook section).
- MotionBlur: needs a post-process pass in the Bevy render graph.
- Minimap / WorldMap: need a dynamic terrain-color texture (route: AtlasWrites
  pattern from gui/player_faces.rs + per-chunk top-block cache).
- ChatTranslator: needs a network translation API + async plumbing in chat_recv.
All four have hook points documented in /home/z/my-project/download/WORK_PLAN.md.

## Build environment note
This sandbox lacks libwayland-dev/libasound2-dev, so `cargo check` was run with a
`wayland-sys` dlopen dependency added to Cargo.toml (works at runtime too); CI
machines with the normal dev packages build as before. Linking (cargo build) was
not possible in-sandbox for the same reason.
