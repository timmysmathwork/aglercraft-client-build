# Torch Client — Remove Cheats & Build Right-Shift GUI: WORK PLAN / CONTINUATION NOTES

Repo: /home/z/my-project/torch-client (Rust, Bevy 0.19 + vendored azalea; MC 26.2/26.1.1/1.21.11; AGPL-3.0)
Toolchain: nightly-2026-08-21 (installed via rustup, PATH=$HOME/.cargo/bin)
Build: `cargo build --release --bin torch-client --features "explore_modrinth,benchmark_feature,update_checker,audio,shader_support,native_shaders,click_gui,lua_mods,ui_utils"` (= desktop_clickgui minus removed seed_cracker). Iterate with `cargo check --bin torch-client --features ...` (deps already warming in background).

## Architecture map (verified)
- Module registry: `src/modules/registry.rs` — `modules!` macro builds `Id` enum, `MODULES`, `SETTINGS`, per-module handle mods (e.g. `registry::zoom::FOV`), `BASE` slot table. `Category` enum; `Mode` (Legit/Normal/Blatant, cheat tiers — profile gating removed, enum kept for lua script mods).
- Module store: `src/modules/store.rs` — atomics; `enabled/armed/set_enabled/toggle/bind/value/set_value/visible`; `store()` singleton loads persist. REMOVED: profile/allowed masks.
- Persist: `src/modules/persist.rs` — modules.json via `platform::storage::MODULES` (XDG_CONFIG_HOME/torch-client or /tmp/torch-client; wasm localStorage). Save on GUI close (`renderer/systems.rs:2044` flush_changed) + session end (`renderer/input.rs:103-115`). Version bumped to 3, profile removed.
- Click GUI: `src/gui/clickgui/` (mod.rs 3545 lines: state+widgets+input; columns.rs desktop layout; panel.rs touch; theme.rs; picker.rs BitList overlay). Opens on **RIGHT SHIFT** (`Action::ClickGui`, `keybinds.rs:390`, handled `renderer/input.rs:1447-1472`, `toggle_screen` registered systems.rs:3165). Look (theme) persists to clickgui.json. `p.pop()` scale-in animation (mod.rs:1107-1114).
- Module list UI: columns.rs `panel()` per category, module_row click=toggle, right-click=settings expand (`settings()` mod.rs:1799-1990: toggle/slider/range/choice/list/key/button/text widgets + revert-to-default per setting). Search: `search_window` + `refresh_matches` (mod.rs:1374). Config tab: theme swatches + scale/opacity/radius/rows/sound (`config_window` mod.rs:2474).
- HUD: `src/gui/hud_layout.rs` (elements! macro → ElementId, ModPanel slots, HudLayout persist to hud.json, stack/free layouts, snapping), `src/gui/hud.rs` (draw), `src/gui/hud_editor.rs` (drag/scale/reset/undo editor; opens from Options or keybind). Builtin mod panels in `src/modules/hud_panels.rs` (Panel{module, def:ModPanel, draw fn}; drawn via `hud.draw(p, vw, vh, ElementId::mod_panel_slot(i), ...)`) — INFRA FOR NEW HUD MODULES.
- Module ticking: `src/play/interaction.rs::handle_interaction` (tick.rs:1519 → interaction.rs:107); attack issue at interaction.rs:345-358 (`bot.attack(e.entity)` — hook point for combo/reach/kill).
- Input: `src/renderer/input.rs` — `bot_movement_input` sprint latch 689-758 (option toggle_sprint), `poll_module_binds` 1026-1063 (module keybinds toggle), clicks 1180-1202 (CPS hook: track `just(Action::Attack/Use)`), health decrease detect `client/packets.rs:123-134`.
- Snapshot (per-frame GUI data): `src/gui/mod.rs:1558-1620` (health, food, slots, tab_list, boss_bars, active_effects, chat_incoming...). HudInfo: `gui/hud.rs:99-114` (pos/yaw/fps...), filled `renderer/systems.rs:1520-1699`.
- Dynamic images for HUD: `gui/atlas_writes.rs` `AtlasWrites::push(region, RGBA8)` + `painter.region_quad` (pattern: gui/player_faces.rs) — route for MINIMAP.
- Weather/time/sky: `renderer/environment.rs` `set_rain_level/set_thunder_level` (global atomics, consumed in `Environment::resolve` 639-690); `renderer/timeline.rs::sample_with(ticks, bases)` pure fn — override ticks for TimeChanger.
- Hurt color: `entities/mod.rs:208 hurt_overlay_alpha` + `renderer/entity.wgsl:206` overlay_color.
- Particles: `util/particles.rs` ParticleStatus (All/Decreased/Minimal) read at spawn_particles:745 from gui options — module can override.
- FPS limiting: `renderer/framerate.rs` `FramerateLimitTracker::limit` (single choke point, reads gui.options.max_fps/inactivity_fps_limit) — DynamicFps gate.
- Entity culling: bevy Visibility/frustum culling already; distance cull hook: `entities/mod.rs:1982 in_range` + show gating 2040-2047; players in `renderer/player_model.rs`.
- Tab list (ping): `client/tablist.rs` TabRow.latency (server-reported); own uuid via `bot.profile()` (client/tick.rs:305).
- Chat: entries created `client/chat_recv.rs:50 handle_chat` (push at 150-155, ChatEntry{spans,events,tag,original}); wrapped/drawn `gui/chat.rs` (push_entries 254, wrap 293, draw 621, draw_lines 1013) — ChatTimestamps/CustomChat hooks.
- Screens: `gui/mod.rs` Screen enum + `state.nav` + `renderer/systems.rs:2020 enter_screen`; key-open pattern input.rs:1447-1498 (HudEditor) — recipe for WorldMap screen.
- Screenshot: `renderer/screenshot.rs` + `platform/screenshot.rs` (dir = config/screenshots); `platform/url.rs:64 open_folder(path)` EXISTS (xdg-open); clipboard `platform/clipboard.rs`.
- Keybinds: `gui/keybinds.rs` Action enum + BINDS; module binds separate (store).bind(id), polled in poll_module_binds.

## Cheat modules REMOVED (31)
TriggerBot, AimAssist, AutoBow, AutoMace, AutoTotem, CrystalAura, KillAura, SafeAnchor, CrystalMacro, Xray, BlockEsp, OreEsp, SeedXray, SoundEsp, Basefinder, SeedCracker, StorageEsp, PlayerEsp, AutoMine, OreMiner, AutoBuild(builder), AutoFarm(farmer), Scaffold, Flight, NoFall, VClip, Velocity, Speed, AutoWalk, AutoSell, Spam, Pathfinder + infra: friends.rs, entities.rs, nearby.rs, turn.rs, esp/ (scan/table/mod; blocks.rs kept as modules/blocks.rs), items.rs, play/{flight,no_fall,vclip,speed,velocity}.rs, ui_utils BYPASS stays (feature), Cargo seed_cracker feature + seedcrack dep. Also removed: profile/Mode gating in store/persist/commands/clickgui (Mode enum kept for lua mods), commands {.profile .seedcheck .cracker .goto .mine .stop .follow .friend}, esp overlay rendering in renderer/overlays.rs + systems registration + frame_view/session `esp` field, ESP panels in hud_panels, seed_cracker lang files.

## KEPT modules (13) → new categories
- PvP HUD: ExtraHud (display "Armor HUD")
- Visual: Nametags, Zoom, Fullbright, NoRender, Freecam
- Utility: Sneak, NewChunks, GamemodeNotifier, CoordLogger, BetterTooltips, Special (display "Chat Filter"), Commands
- Performance: (to add)
- Interface: (to add)

## REMAINING WORK (new modules — implement as real features)
Registry entries + module files + hud_panels wiring + lang/en_us/modules.json entries per module. Full target list per user spec (5 categories, 51 modules):
- PvP HUD: ArmorHud(=ExtraHud), ComboCounter, CPSCounter, CoordinatesHud, DirectionHud, FPSCounter, HealthDisplay, HitIndicator, KillCounter, PingDisplay, PingGraph, PotionHud, ReachDisplay, TargetHud, Keystrokes
- Visual: BossBarCustomizer, CustomCrosshair, CustomNametags(=Nametags), CustomParticles, DamageTint, HitColor, MotionBlur, SkyCustomizer, TabListCustomizer, TimeChanger, WeatherChanger, Zoom, Fullbright, FreeLook(=Freecam), NoRender
- Utility: ToggleSprint, ToggleSneak(=Sneak), AutoGG, ChatTimestamps, ChatTranslator (needs net: MyMemory API), Waypoints, Minimap (AtlasWrites+Region pattern), WorldMap (new Screen), InventoryHUD, ItemCounter
- Performance: ChunkOptimizer (upload budgets systems.rs:1007-1051), DynamicFps (framerate.rs gate), EntityCulling (entities/mod.rs:1982+2040), FpsOptimizer (ssaa render_scale option gate), MemoryUsage (gate Ram element)
- Interface: MainMenu, ModMenu (opens Mods tab), HudEditor (opens editor), CustomChat, ScreenshotManager (open_folder), ItemDurability
Plus: Kind::Color + color picker widget (user wants color pickers; add Value::Color(u32), persist "#RRGGBB", clickgui widget = R/G/B sliders + hex), GUI redesign into sidebar+list+settings pane (rewrite columns.rs layout, keep mod.rs widgets), auto-save debounce (~2s timer calling modules::flush_changed in gui update), lang rewrite (modules.json), README update, tests update.

## Status log
- [x] Repo cloned, toolchain installed, deps warming (background cargo check)
- [x] Full architecture explored (see above)
- [x] registry.rs rewritten (5 categories, cheats removed, Mode kept as inert metadata for lua)
- [ ] strip_cheats.py run + compile green ← IN PROGRESS
- [ ] new modules, GUI redesign, lang, README, release build
