use std::ops::Range;

use super::better_tooltips::{DEFAULT_DISPLAY as BETTER_TOOLTIPS_DISPLAY, DisplayWhen};
use super::extra_hud::{Durability, Shown};
use super::fullbright::FullbrightMode;
use super::freecam::InputMode;
use super::list::BitList;
use super::nametags::{Health, Sizing};
use super::extras::MenuBackground;
use super::visual::{CrossStyle, DayTime, WeatherMode};
use crate::util::particles::ParticleStatus;
use crate::gui::keybinds::Bound;
use crate::lang::Key;
use bevy::input::keyboard::KeyCode;

#[derive(Clone, Copy)]
pub struct SettingDef {
    pub name: &'static str,
    pub name_key: Key,
    pub tip: &'static str,
    pub tip_key: Key,
    pub kind: Kind,
    pub show: Show,
}

impl SettingDef {
    pub fn label(&self) -> &'static str {
        self.name_key.or(self.name)
    }

    pub fn about(&self) -> &'static str {
        self.tip_key.or(self.tip)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(lua_mods), allow(dead_code))]
pub enum Show {
    Always,
    On(u8),
    Off(u8),
    Is(u8, u32),
    Any(&'static [Show]),
    All(&'static [Show]),
}

impl Show {
    pub const fn is(slot: u16, options: &[u8]) -> Show {
        let mut mask = 0u32;
        let mut i = 0;
        while i < options.len() {
            mask |= 1 << options[i];
            i += 1;
        }
        Show::Is(offset_of(slot), mask)
    }
}

const fn offset_of(slot: u16) -> u8 {
    let mut i = 0;
    while i < COUNT {
        if slot >= BASE[i] && slot < BASE[i + 1] {
            return (slot - BASE[i]) as u8;
        }
        i += 1;
    }
    panic!("not a built-in setting slot")
}

#[derive(Clone, Copy)]
pub enum Kind {
    Toggle {
        on: bool,
    },
    Slider {
        min: f32,
        max: f32,
        value: f32,
        decimals: u8,
    },
    Range {
        min: f32,
        max: f32,
        low: f32,
        high: f32,
        decimals: u8,
        log: bool,
    },
    Enum {
        options: &'static [&'static str],
        keys: &'static [Key],
        index: u8,
    },
    List {
        list: &'static BitList,
    },
    Text {
        max_len: usize,
        default: &'static str,
        expand: bool,
        hint: &'static str,
        hint_key: Key,
    },
    Key {
        default: Bound,
    },
    Color {
        default: u32,
        alpha: bool,
    },
    Button {
        text: &'static str,
        text_key: Key,
        key: &'static str,
    },
}

pub fn option_label(options: &[&'static str], keys: &[Key], i: usize) -> &'static str {
    let Some(&english) = options.get(i) else {
        return "";
    };
    keys.get(i).map_or(english, |k| k.or(english))
}

pub trait Options: Copy + 'static {
    const NAMES: &'static [&'static str];
    const KEYS: &'static [Key];
    fn from_index(i: u8) -> Self;
}

macro_rules! options {
    (
        $(#[$m:meta])*
        $vis:vis enum $name:ident { $($(#[$vm:meta])* $v:ident = $label:literal),* $(,)? }
    ) => {
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        $vis enum $name { $($(#[$vm])* $v),* }

        impl $crate::modules::registry::Options for $name {
            const NAMES: &'static [&'static str] = &[$($label),*];
            const KEYS: &'static [$crate::lang::Key] = &[$(
                $crate::lang::Key::of(concat!("options.", stringify!($name), ".", stringify!($v))),
            )*];
            fn from_index(i: u8) -> Self {
                const ALL: &[$name] = &[$($name::$v),*];
                ALL[(i as usize).min(ALL.len() - 1)]
            }
        }

        const _: &[$crate::lang::Key] = <$name as $crate::modules::registry::Options>::KEYS;
    };
}
pub(crate) use options;

pub mod handle {
    use std::marker::PhantomData;

    #[derive(Clone, Copy)]
    pub struct Toggle(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Slider(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Range(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Text(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Key(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Color(pub(in crate::modules) u16);
    #[derive(Clone, Copy)]
    pub struct Enum<T>(pub(in crate::modules) u16, PhantomData<T>);

    impl<T> Enum<T> {
        pub(in crate::modules) const fn new(slot: u16) -> Self {
            Enum(slot, PhantomData)
        }
    }
}

/// Tier a module sits in. Only script mods carry a tier now; every built-in
/// module is Legit, and nothing is gated behind a profile any more.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Mode {
    Legit = 0,
    Normal = 1,
    Blatant = 2,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Legit, Mode::Normal, Mode::Blatant];
    pub const NAMES: [&'static str; 3] = ["Legit", "Normal", "Blatant"];
    pub const KEYS: [Key; 3] = [
        Key::of("modules.mode.legit"),
        Key::of("modules.mode.normal"),
        Key::of("modules.mode.blatant"),
    ];

    #[cfg_attr(not(lua_mods), allow(dead_code))]
    pub fn label(self) -> &'static str {
        Self::KEYS[self as usize].get()
    }
    pub fn step(self, by: i8) -> Mode {
        let i = (self as i8 + by).clamp(0, Self::ALL.len() as i8 - 1);
        Self::ALL[i as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    PvpHud,
    Visual,
    Utility,
    Performance,
    Interface,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::PvpHud,
        Category::Visual,
        Category::Utility,
        Category::Performance,
        Category::Interface,
    ];

    pub fn name(self) -> &'static str {
        ["PvP HUD", "Visual", "Utility", "Performance", "Interface"][self as usize]
    }

    pub fn label(self) -> &'static str {
        const KEYS: [Key; 5] = [
            Key::of("modules.category.pvphud"),
            Key::of("modules.category.visual"),
            Key::of("modules.category.utility"),
            Key::of("modules.category.performance"),
            Key::of("modules.category.interface"),
        ];
        KEYS[self as usize].get()
    }

    pub fn modules(self) -> impl Iterator<Item = &'static ModuleDef> {
        modules().filter(move |m| m.category == self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ModuleIx(pub u16);

impl From<Id> for ModuleIx {
    #[inline(always)]
    fn from(id: Id) -> ModuleIx {
        ModuleIx(id as u16)
    }
}

#[derive(Clone, Copy)]
pub struct ModuleDef {
    pub id: ModuleIx,
    pub name: &'static str,
    pub name_key: Key,
    pub desc: &'static str,
    pub desc_key: Key,
    pub category: Category,
    pub mode: Mode,
    pub built: bool,
    first: u16,
    len: u16,
    #[cfg(lua_mods)]
    own: &'static [SettingDef],
}

const ALIASES: &[(&str, &[&str])] = &[];

impl ModuleDef {
    pub fn aliases(&self) -> &'static [&'static str] {
        ALIASES
            .iter()
            .find(|(n, _)| *n == self.name)
            .map_or(&[], |(_, a)| *a)
    }

    pub fn label(&self) -> &'static str {
        self.name_key.or(self.name)
    }

    pub fn about(&self) -> &'static str {
        self.desc_key.or(self.desc)
    }

    pub fn slots(&self) -> Range<usize> {
        self.first as usize..(self.first + self.len) as usize
    }

    pub fn settings(&self) -> &'static [SettingDef] {
        #[cfg(lua_mods)]
        if self.id.0 as usize >= COUNT {
            return self.own;
        }
        &SETTINGS[self.slots()]
    }
}

pub fn module(id: impl Into<ModuleIx>) -> &'static ModuleDef {
    let i = id.into().0 as usize;
    #[cfg(lua_mods)]
    if i >= COUNT {
        return &scripts().modules[i - COUNT];
    }
    &MODULES[i]
}

pub fn modules() -> impl Iterator<Item = &'static ModuleDef> {
    #[cfg(lua_mods)]
    let extra = scripts().modules;
    #[cfg(not(lua_mods))]
    let extra: &'static [ModuleDef] = &[];
    MODULES.iter().chain(extra).filter(|m| m.built)
}

pub fn module_count() -> usize {
    #[cfg(lua_mods)]
    return COUNT + scripts().modules.len();
    #[cfg(not(lua_mods))]
    COUNT
}

pub fn setting(slot: usize) -> Option<&'static SettingDef> {
    if slot < SETTING_COUNT {
        return Some(&SETTINGS[slot]);
    }
    #[cfg(lua_mods)]
    return scripts().settings.get(slot - SETTING_COUNT);
    #[cfg(not(lua_mods))]
    None
}

#[cfg(lua_mods)]
pub(super) struct Extra {
    pub name: &'static str,
    pub desc: &'static str,
    pub category: Category,
    pub mode: Mode,
    pub settings: Vec<SettingDef>,
}

#[cfg(lua_mods)]
pub(super) struct Scripts {
    pub modules: &'static [ModuleDef],
    pub settings: &'static [SettingDef],
}

#[cfg(lua_mods)]
static SCRIPTS: std::sync::atomic::AtomicPtr<Scripts> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

#[cfg(lua_mods)]
static NO_SCRIPTS: Scripts = Scripts {
    modules: &[],
    settings: &[],
};

#[cfg(lua_mods)]
static GENERATION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(lua_mods)]
pub(super) fn scripts() -> &'static Scripts {
    let table = SCRIPTS.load(std::sync::atomic::Ordering::Acquire);
    unsafe { table.as_ref() }.unwrap_or(&NO_SCRIPTS)
}

#[cfg(lua_mods)]
pub fn generation() -> u32 {
    GENERATION.load(std::sync::atomic::Ordering::Acquire)
}

#[cfg(lua_mods)]
pub(super) fn install(extra: Vec<Extra>) {
    let total: usize = extra.iter().map(|e| e.settings.len()).sum();
    assert!(
        COUNT + extra.len() <= u16::MAX as usize,
        "script modules overflow ModuleIx"
    );
    assert!(
        SETTING_COUNT + total <= u16::MAX as usize,
        "script settings overflow a slot"
    );

    let settings: &'static [SettingDef] = extra
        .iter()
        .flat_map(|e| e.settings.iter().copied())
        .collect::<Vec<_>>()
        .leak();
    let mut modules = Vec::with_capacity(extra.len());
    let mut at = 0;
    for (k, e) in extra.iter().enumerate() {
        let len = e.settings.len();
        modules.push(ModuleDef {
            id: ModuleIx((COUNT + k) as u16),
            name: e.name,
            name_key: Key::NONE,
            desc: e.desc,
            desc_key: Key::NONE,
            category: e.category,
            mode: e.mode,
            built: true,
            first: (SETTING_COUNT + at) as u16,
            len: len as u16,
            own: &settings[at..at + len],
        });
        at += len;
    }
    let table = Box::into_raw(Box::new(Scripts {
        modules: modules.leak(),
        settings,
    }));
    SCRIPTS.store(table, std::sync::atomic::Ordering::Release);
    GENERATION.fetch_add(1, std::sync::atomic::Ordering::Release);
}

macro_rules! one {
    ($x:tt) => {
        1
    };
}

macro_rules! kind {
    ($index:ident $konst:ident; Enum<$t:ty> { default: $d:expr }) => {
        Kind::Enum {
            options: <$t as Options>::NAMES,
            keys: <$t as Options>::KEYS,
            index: $d as u8,
        }
    };
    ($index:ident $konst:ident; Button { $($b:tt)* }) => {
        Kind::Button {
            text_key: Key::of(concat!("modules.", stringify!($index), ".", stringify!($konst), ".text")),
            $($b)*
        }
    };
    ($index:ident $konst:ident; Text { $($b:tt)* }) => {
        Kind::Text {
            hint_key: Key::of(concat!("modules.", stringify!($index), ".", stringify!($konst), ".hint")),
            $($b)*
        }
    };
    ($index:ident $konst:ident; $v:ident { $($b:tt)* }) => {
        Kind::$v { $($b)* }
    };
}

macro_rules! show {
    () => {
        Show::Always
    };
    ($e:expr) => {
        $e
    };
}

macro_rules! handles {
    ($id:ident; $n:expr;) => {};
    ($id:ident; $n:expr; $konst:ident Enum<$t:ty>; $($rest:tt)*) => {
        pub const $konst: handle::Enum<$t> = handle::Enum::new(slot(Id::$id, $n));
        handles!($id; $n + 1; $($rest)*);
    };
    ($id:ident; $n:expr; $konst:ident List; $($rest:tt)*) => {
        handles!($id; $n + 1; $($rest)*);
    };
    ($id:ident; $n:expr; $konst:ident Button; $($rest:tt)*) => {
        handles!($id; $n + 1; $($rest)*);
    };
    ($id:ident; $n:expr; $konst:ident $v:ident; $($rest:tt)*) => {
        pub const $konst: handle::$v = handle::$v(slot(Id::$id, $n));
        handles!($id; $n + 1; $($rest)*);
    };
}

macro_rules! modules {
    ($(
        $id:ident / $index:ident: $cat:ident, $mode:ident, $desc:literal $(if built($($built:tt)*))? {
            $($konst:ident: $sname:literal, $tip:literal, $v:ident $(<$t:ty>)? { $($body:tt)* } $(if $show:expr)?;)*
        }
    )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(u8)]
        pub enum Id { $($id),* }

        pub const COUNT: usize = 0 $(+ one!($id))*;

        impl Id {
            #[cfg(test)]
            pub const ALL: [Id; COUNT] = [$(Id::$id),*];
        }

        pub static MODULES: [ModuleDef; COUNT] = [$(
            ModuleDef {
                id: ModuleIx(Id::$id as u16),
                name: stringify!($id),
                name_key: Key::of(concat!("modules.", stringify!($index), ".name")),
                desc: $desc,
                desc_key: Key::of(concat!("modules.", stringify!($index), ".desc")),
                category: Category::$cat,
                mode: Mode::$mode,
                built: true $(&& cfg!($($built)*))?,
                first: BASE[Id::$id as usize],
                len: LENS[Id::$id as usize],
                #[cfg(lua_mods)]
                own: &[],
            },
        )*];

        const LENS: [u16; COUNT] = [$(0 $(+ one!($konst))*),*];

        pub static SETTINGS: [SettingDef; SETTING_COUNT] = [$($(
            SettingDef {
                name: $sname,
                name_key: Key::of(concat!("modules.", stringify!($index), ".", stringify!($konst), ".name")),
                tip: $tip,
                tip_key: Key::of(concat!("modules.", stringify!($index), ".", stringify!($konst), ".tip")),
                kind: kind!($index $konst; $v $(<$t>)? { $($body)* }),
                show: show!($($show)?),
            },
        )*)*];

        $(
            #[doc = concat!("Handles to ", stringify!($id), "'s settings.")]
            pub mod $index {
                #[allow(unused_imports)]
                use super::*;
                handles!($id; 0; $($konst $v $(<$t>)?;)*);
            }
        )*
    };
}

const BASE: [u16; COUNT + 1] = {
    let mut b = [0; COUNT + 1];
    let mut i = 0;
    while i < COUNT {
        b[i + 1] = b[i] + LENS[i];
        i += 1;
    }
    b
};

pub const SETTING_COUNT: usize = BASE[COUNT] as usize;

const fn slot(id: Id, n: u16) -> u16 {
    BASE[id as usize] + n
}

const EXTRA_HUD_WARN: Show = Show::On(offset_of(extra_hud::WARNING.0));
const EXTRA_HUD_EMPTY: Show = Show::is(
    extra_hud::SHOWN.0,
    &[Shown::Always as u8, Shown::IfAny as u8],
);

const BETTER_TOOLTIPS_KEYBIND: Show = Show::is(
    better_tooltips::DISPLAY_WHEN.0,
    &[DisplayWhen::Keybind as u8],
);
const BETTER_TOOLTIPS_MAPS: Show = Show::On(offset_of(better_tooltips::MAPS.0));

const COORD_LOGGER_LINE: Show = Show::On(offset_of(coord_logger::LINE.0));

const NAMETAGS_ARMOR: Show = Show::Any(&[
    Show::On(offset_of(nametags::ARMOR.0)),
    Show::On(offset_of(nametags::HELD.0)),
]);
const NAMETAGS_ITEMS: Show = Show::On(offset_of(nametags::ITEMS.0));

const TYPED_MAX: &[(u16, f32)] = &[];

const LOG_SLIDERS: &[u16] = &[];

pub fn slider_log(slot: usize) -> bool {
    LOG_SLIDERS.iter().any(|&s| s as usize == slot)
}

pub fn typed_max(slot: usize, max: f32) -> f32 {
    TYPED_MAX
        .iter()
        .find(|(s, _)| *s as usize == slot)
        .map_or(max, |(_, m)| *m)
}

modules! {
    ExtraHud / extra_hud: PvpHud, Legit,
        "Adds HUD panels: your armor, its durability and a low durability warning" {
        SHOWN: "Shown",
            "Which armor slots get a box: all four, all four while any is worn, worn pieces, or pieces below the warning",
            Enum<Shown> { default: Shown::NotEmpty };
        VERTICAL: "Vertical", "Stack the slots in a column instead of a row",
            Toggle { on: false };
        REVERSED: "Reversed", "Boots first instead of the helmet",
            Toggle { on: false };
        BACKGROUND: "Background", "Draw the hotbar's slot frame behind the pieces",
            Toggle { on: true };
        EMPTY_ICONS: "Empty icons", "Draw the inventory's outline icon in an empty slot",
            Toggle { on: true } if EXTRA_HUD_EMPTY;
        DURABILITY: "Durability",
            "The item's own bar only, or the bar with the uses left or the percentage left written beside it",
            Enum<Durability> { default: Durability::Bar };
        WARNING: "Warning", "Show a warning icon over a piece about to break",
            Toggle { on: true };
        MIN_LEFT: "Uses left", "Warn at or below this many uses left",
            Slider { min: 0.0, max: 500.0, value: 20.0, decimals: 0 } if EXTRA_HUD_WARN;
        MIN_PERCENT: "Percent left", "Warn at or below this percentage of durability left",
            Slider { min: 0.0, max: 100.0, value: 10.0, decimals: 0 } if EXTRA_HUD_WARN;
        BOB: "Bob", "How many pixels the warning icon jitters by, 0 for still",
            Slider { min: 0.0, max: 8.0, value: 3.0, decimals: 0 } if EXTRA_HUD_WARN;
    }

    Nametags / nametags: Visual, Legit,
        "Enlarges player names and shows health, gamemode, distance, armor and held items" {
        SCALE: "Scale", "",
            Slider { min: 0.5, max: 4.0, value: 1.6, decimals: 1 };
        SIZING: "Sizing",
            "Whether a tag shrinks with distance like vanilla or stays one size at any range",
            Enum<Sizing> { default: Sizing::Perspective };
        HEALTH: "Health",
            "How much health is left, as a number after the name, a bar above it, or both",
            Enum<Health> { default: Health::Number };
        GAMEMODE: "Gamemode",
            "Show each player's gamemode, and mark one the tab list has never heard of",
            Toggle { on: true };
        DISTANCE: "Distance", "", Toggle { on: true };
        ARMOR: "Armor",
            "Draw each player's armor above the name, as Meteor does",
            Toggle { on: true };
        HELD: "Held Item",
            "Add the main hand item before the armor and the offhand item after it",
            Toggle { on: true };
        DURABILITY: "Durability",
            "The item's own bar only, or the bar with the uses left or the percentage left written above it",
            Enum<Durability> { default: Durability::Percent } if NAMETAGS_ARMOR;
        ENCHANTS: "Enchants",
            "List each piece's enchantments above it, cut to three letters and a level",
            Toggle { on: true } if NAMETAGS_ARMOR;
        ITEMS: "Items",
            "Show the name of every dropped item within vanilla's 64 block tag range",
            Toggle { on: false };
        ITEM_COUNT: "Item Count",
            "Write the stack size in gray after a dropped item's name when it holds more than one",
            Toggle { on: true } if NAMETAGS_ITEMS;
        ITEM_DISTANCE: "Item Distance",
            "Write the distance after a dropped item's name, as Distance does for players",
            Toggle { on: false } if NAMETAGS_ITEMS;
    }

    Zoom / zoom: Visual, Legit,
        "Eases the camera's field of view in on toggle, and back out again" {
        FOV: "Fov",
            "Degrees the camera eases to while zoomed in",
            Slider { min: 1.0, max: 90.0, value: 30.0, decimals: 0 };
        DURATION: "Duration",
            "Seconds the zoom takes to ease in or out",
            Slider { min: 0.05, max: 2.0, value: 0.15, decimals: 2 };
        SLOW_LOOK: "Slow look",
            "Turn slower while zoomed, by the zoomed FOV over the normal one, so the mouse moves the crosshair across the same share of the view",
            Toggle { on: true };
    }

    Fullbright / fullbright: Visual, Legit,
        "Draws the world at full light, either baked into the meshes or as a night vision floor on the lightmap" {
        MODE: "Mode",
            "Lighting bakes full light into every chunk mesh and remeshes the world on a switch. Night Vision raises the lightmap floor instead, with no remesh",
            Enum<FullbrightMode> { default: FullbrightMode::NightVision };
    }

    NoRender / no_render: Visual, Legit,
        "Hides overlays, HUD elements and world effects you pick" {
        HURT_CAM: "Hurt camera", "No camera tilt when you take damage or die",
            Toggle { on: false };
        PORTAL: "Portal and nausea", "No portal swirl, nausea overlay or screen warp",
            Toggle { on: false };
        FIRE: "Fire", "No fire overlay while burning",
            Toggle { on: false };
        LIQUID_OVERLAY: "Liquid overlay", "No water texture over the screen underwater",
            Toggle { on: false };
        IN_WALL: "In wall", "No black overlay with your head inside a block",
            Toggle { on: false };
        PUMPKIN: "Pumpkin", "No carved pumpkin blur while wearing one",
            Toggle { on: false };
        VIGNETTE: "Vignette", "No world border warning tint",
            Toggle { on: false };
        TOTEM: "Totem animation", "No item popping up in front of you when a totem triggers",
            Toggle { on: false };
        BOSS_BARS: "Boss bars", "No boss bars at the top of the screen",
            Toggle { on: false };
        SCOREBOARD: "Scoreboard", "No scoreboard sidebar",
            Toggle { on: false };
        POTION_ICONS: "Potion icons", "No effect icons in the top right corner",
            Toggle { on: false };
        TITLES: "Titles", "No title and subtitle text in the middle of the screen",
            Toggle { on: false };
        FOG: "Fog", "No distance fog in air, including a boss's world fog",
            Toggle { on: false };
        LIQUID_FOG: "Liquid fog", "No fog under water or in lava",
            Toggle { on: false };
        BLINDNESS: "Blindness", "No fog, dark sky or dimming from blindness and darkness",
            Toggle { on: false };
        BOSS_SKY: "Boss sky", "No sky darkening or world fog from a boss bar",
            Toggle { on: false };
        WEATHER: "Weather", "No rain or snow and no rain splashes; the rain sound and the darker sky stay",
            Toggle { on: false };
        LIGHTNING: "Lightning flash", "No sky flash when lightning strikes",
            Toggle { on: false };
    }

    Freecam / freecam: Visual, Legit,
        "Detaches the camera and leaves your body where it stands" {
        SPEED: "Speed",
            "Blocks per second the detached camera flies at",
            Slider { min: 1.0, max: 60.0, value: 5.0, decimals: 1 };
        SPRINT_SPEED: "Sprint speed", "",
            Slider { min: 1.0, max: 120.0, value: 20.0, decimals: 1 };
        INPUT_MODE: "Input mode",
            "Where left and right click go while detached. Player: what your body faces. Camera: the block or entity under the freecam's crosshair, within your body's reach. None: nowhere",
            Enum<InputMode> { default: InputMode::None };
    }

    Sneak / sneak: Utility, Legit,
        "Holds sneak on whether or not the key is pressed" {}

    NewChunks / new_chunks: Utility, Legit,
        "Marks chunks generated as you load them, from liquid that starts flowing next to a source. Only chunks loaded while this is on" {
        SHOW_OLD: "Show old",
            "Also mark chunks that already held flowing liquid when they arrived",
            Toggle { on: true };
        HEIGHT: "Height",
            "Y level the marks are drawn at",
            Slider { min: -64.0, max: 320.0, value: 0.0, decimals: 0 };
        RANGE: "Range",
            "How far from you in chunks marks are drawn",
            Slider { min: 4.0, max: 128.0, value: 32.0, decimals: 0 };
    }

    GamemodeNotifier / gamemode_notifier: Utility, Legit,
        "Says in chat when another player's gamemode changes" {
        SURVIVAL: "Survival",
            "Report changes to survival",
            Toggle { on: true };
        CREATIVE: "Creative",
            "Report changes to creative",
            Toggle { on: true };
        ADVENTURE: "Adventure",
            "Report changes to adventure",
            Toggle { on: true };
        SPECTATOR: "Spectator",
            "Report changes to spectator",
            Toggle { on: true };
    }

    CoordLogger / coord_logger: Utility, Legit,
        "Says where withers spawn, dragons die and end portals open. 26.2 servers send only the direction past 32 blocks; older ones may send the position" {
        WITHER: "Wither spawns",
            "Report a wither spawning",
            Toggle { on: true };
        DRAGON: "Dragon deaths",
            "Report an ender dragon dying",
            Toggle { on: true };
        END_PORTAL: "End portals",
            "Report an end portal opening",
            Toggle { on: true };
        LINE: "Draw direction",
            "Draw a line toward an event the server gave only a direction for",
            Toggle { on: true };
        LINE_SECONDS: "Line seconds",
            "How long the direction line stays",
            Slider { min: 5.0, max: 600.0, value: 60.0, decimals: 0 } if COORD_LOGGER_LINE;
    }

    BetterTooltips / better_tooltips: Utility, Legit,
        "Adds previews and extra rows to item tooltips" {
        DISPLAY_WHEN: "Display when",
            "Keybind shows previews only while the preview key is held, Always shows them on every tooltip",
            Enum<DisplayWhen> { default: BETTER_TOOLTIPS_DISPLAY };
        PREVIEW_KEY: "Preview key",
            "Hold this over an item to see its preview",
            Key { default: Bound::Key(KeyCode::AltLeft) } if BETTER_TOOLTIPS_KEYBIND;
        CONTAINERS: "Containers",
            "Preview a shulker box's or other container item's contents as a grid of slots",
            Toggle { on: true };
        COMPACT_CONTAINERS: "Compact containers",
            "List a container's contents merged by item, most first, instead of slot by slot",
            Toggle { on: true };
        BOOKS: "Books",
            "Preview the first page of a book",
            Toggle { on: true };
        BANNERS: "Banners",
            "Preview a banner, a patterned shield or a banner pattern's design, enlarged",
            Toggle { on: true };
        MAPS: "Maps",
            "Preview a map's picture, once the server has sent it",
            Toggle { on: true };
        MAP_SCALE: "Map scale",
            "Size of the map preview: 1 is 128 GUI pixels, the size of a map held in hand",
            Slider { min: 0.25, max: 2.0, value: 1.0, decimals: 2 } if BETTER_TOOLTIPS_MAPS;
        BUCKETS: "Buckets",
            "Show a bucketed mob's variant, size, age and health",
            Toggle { on: true };
        STATUS_EFFECTS: "Status effects",
            "List the effects a food or a suspicious stew gives, with their chance",
            Toggle { on: true };
        FOOD_VALUES: "Food values",
            "Show a food's hunger and saturation as rows of icons at the bottom of its tooltip, as AppleSkin does",
            Toggle { on: true };
        SHOW_HIDDEN_TOOLTIP: "Show hidden tooltip",
            "Show the tooltip of an item whose tooltip the server hid",
            Toggle { on: false };
        SHOW_HIDDEN_COMPONENTS: "Show hidden components",
            "Show the rows the server hid, such as enchantments, lore and attributes",
            Toggle { on: false };
    }

    Special / special: Utility, Legit,
        "Cuts a typed phrase out of chat lines, formatting codes ignored" {
        PHRASE: "Phrase",
            "Cut out of every chat line, wherever it appears",
            Text { max_len: 64, default: "", expand: true, hint: "Type a phrase" };
    }

    Commands / commands: Utility, Legit,
        "Runs chat lines that start with the prefix as client commands instead of sending them" {
        PREFIX: "Prefix",
            "What a line starts with to be run here rather than sent. Never /",
            Text { max_len: 4, default: ".", expand: false, hint: "." };
    }

    CpsCounter / cps_counter: PvpHud, Legit,
        "Counts your clicks per second, left and right" {
        SHOW_LEFT: "Left", "Count attack (left) clicks",
            Toggle { on: true };
        SHOW_RIGHT: "Right", "Count use (right) clicks",
            Toggle { on: true };
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    ComboCounter / combo_counter: PvpHud, Legit,
        "Counts consecutive hits you land; the count resets when you get hit or stop attacking" {
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    HealthDisplay / health_display: PvpHud, Legit,
        "Shows your health as a number beside the vanilla hearts" {
        ABSORPTION: "Absorption", "Also show absorption hearts above your health",
            Toggle { on: true };
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    HitIndicator / hit_indicator: PvpHud, Legit,
        "Flashes four corner brackets around the crosshair when one of your hits lands" {
        SIZE: "Size", "Length of each bracket arm in pixels",
            Slider { min: 4.0, max: 16.0, value: 8.0, decimals: 0 };
        GAP: "Gap", "Distance from the crosshair to the brackets",
            Slider { min: 2.0, max: 12.0, value: 6.0, decimals: 0 };
    }

    KillCounter / kill_counter: PvpHud, Legit,
        "Counts mobs and players you kill this session" {
        DEATHS: "Deaths", "Also count your deaths and show a kills to deaths ratio",
            Toggle { on: true };
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    PingDisplay / ping_display: PvpHud, Legit,
        "Shows the latency the server reports for your connection" {
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    PingGraph / ping_graph: PvpHud, Legit,
        "Plots your server-reported latency over time as a small bar chart" {
        SAMPLES: "Samples", "How many seconds of history the graph keeps",
            Slider { min: 20.0, max: 120.0, value: 60.0, decimals: 0 };
        BACKGROUND: "Background", "Draw a dark panel behind the graph",
            Toggle { on: true };
    }

    ReachDisplay / reach_display: PvpHud, Legit,
        "Shows how far the entity you last attacked was, measured client-side" {
        DECIMALS: "Decimals", "Digits shown after the decimal point",
            Slider { min: 0.0, max: 2.0, value: 2.0, decimals: 0 };
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    TargetHud / target_hud: PvpHud, Legit,
        "Shows the name, health and distance of the entity under your crosshair" {
        SHOW_HEALTH: "Health", "Show the target's health",
            Toggle { on: true };
        SHOW_DISTANCE: "Distance", "Show how far the target is",
            Toggle { on: true };
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    Keystrokes / keystrokes: PvpHud, Legit,
        "Shows which movement keys, sprint, jump and mouse buttons are held" {
        SHOW_MOUSE: "Mouse", "Show the left and right mouse buttons",
            Toggle { on: true };
        SHOW_JUMP: "Jump", "Always show the jump bar, even when the jump key is up",
            Toggle { on: false };
        BACKGROUND: "Background", "Give the unpressed keys a dark fill",
            Toggle { on: true };
    }

    CustomCrosshair / custom_crosshair: Visual, Legit,
        "Draws your own crosshair instead of the vanilla sprite" {
        STYLE: "Style",
            "Cross arms, a single dot, or a ring",
            Enum<CrossStyle> { default: CrossStyle::Cross };
        SIZE: "Size", "Length of the arms, or the dot or ring size",
            Slider { min: 2.0, max: 20.0, value: 10.0, decimals: 0 };
        THICKNESS: "Thickness", "Width of the arms or ring",
            Slider { min: 1.0, max: 6.0, value: 2.0, decimals: 0 };
        GAP: "Gap", "Empty space between the crosshair center and its arms",
            Slider { min: 0.0, max: 10.0, value: 3.0, decimals: 0 };
        COLOR: "Color", "Crosshair color, with opacity",
            Color { default: 0xF2_F2_F2_FF, alpha: true };
        OUTLINE: "Outline", "Draw a dark outline so the crosshair stands out on any background",
            Toggle { on: true };
        DYNAMIC: "Dynamic", "Widen the gap while your attack is recharging",
            Toggle { on: true };
    }

    DamageTint / damage_tint: Visual, Legit,
        "Flashes a full screen tint when you take damage, on top of the vanilla red vignette" {
        COLOR: "Color", "Tint color and starting opacity",
            Color { default: 0xE0_5A_5A_96, alpha: true };
        DURATION: "Duration", "Seconds the tint takes to fade out",
            Slider { min: 0.2, max: 2.0, value: 0.6, decimals: 2 };
    }

    HitColor / hit_color: Visual, Legit,
        "Scales how strongly hurt entities flash red" {
        STRENGTH: "Strength",
            "Multiplier on the hurt flash: 0 hides it entirely, above 1 makes it stronger",
            Slider { min: 0.0, max: 2.0, value: 1.0, decimals: 2 };
    }

    TimeChanger / time_changer: Visual, Legit,
        "Draws the sky at a fixed time of day. The server's daylight cycle, mob spawning and block light are untouched" {
        TIME: "Time", "Sky time to draw with",
            Enum<DayTime> { default: DayTime::Day };
    }

    WeatherChanger / weather_changer: Visual, Legit,
        "Draws a fixed weather. The server's real weather still governs gameplay; this only changes what you see and hear" {
        WEATHER: "Weather", "Weather to draw with",
            Enum<WeatherMode> { default: WeatherMode::Clear };
    }

    BossBarCustomizer / boss_bar_customizer: Visual, Legit,
        "Resizes the boss bars at the top of the screen and toggles their titles" {
        SCALE: "Scale", "Size multiplier for the whole boss bar",
            Slider { min: 0.5, max: 2.0, value: 1.0, decimals: 2 };
        TITLE: "Title", "Show the boss's name above its bar",
            Toggle { on: true };
    }

    TabListCustomizer / tab_list_customizer: Visual, Legit,
        "Shows latency numbers in the player list and toggles the ping icons" {
        PING_NUMBERS: "Ping numbers", "Write each player's server-reported latency in milliseconds",
            Toggle { on: true };
        ICONS: "Ping icons", "Show the signal bars icon",
            Toggle { on: true };
    }

    CustomParticles / custom_particles: Visual, Legit,
        "Overrides the particle density while enabled" {
        STATUS: "Density", "All particles, a reduced set, or only the essential ones",
            Enum<ParticleStatus> { default: ParticleStatus::All };
    }

    CoordinatesHud / coordinates_hud: PvpHud, Legit,
        "Shows your position in the HUD extras" {
        PRECISION: "Precision", "Digits after the decimal point on each axis",
            Slider { min: 0.0, max: 4.0, value: 2.0, decimals: 0 };
    }

    DirectionHud / direction_hud: PvpHud, Legit,
        "Shows the compass direction you are facing in the HUD extras" {}

    FpsCounter / fps_counter: PvpHud, Legit,
        "Shows your frame rate in the HUD extras, independent of the video settings toggle" {}

    PotionHud / potion_hud: PvpHud, Legit,
        "Shows your active effects as icons in the top right corner" {}

    SkyCustomizer / sky_customizer: Visual, Legit,
        "Draws a clear sky even while it rains; rain, its sound and gameplay are untouched" {
        CLEAR_SKY: "Clear sky in rain", "Keep the daytime sky color while it rains",
            Toggle { on: true };
    }

    FreeLook / free_look: Visual, Legit,
        "Hold a key to swing the camera around freely; your aim and the look you send to the server stay put" {
        KEY: "Hold key", "While held, mouse movement moves only the camera",
            Key { default: Bound::Unbound };
    }

    ToggleSprint / toggle_sprint: Utility, Legit,
        "Keeps you sprinting whenever you walk forward, no key held" {}

    ChatTimestamps / chat_timestamps: Utility, Legit,
        "Prefixes every chat line with the time it arrived" {
        OFFSET: "Clock offset",
            "Hours added to this machine's clock, in case your time zone differs from UTC",
            Slider { min: -12.0, max: 12.0, value: 0.0, decimals: 0 };
    }

    AutoGG / auto_gg: Utility, Legit,
        "Says a message in chat a moment after you die" {
        MESSAGE: "Message", "Sent to chat after the delay",
            Text { max_len: 64, default: "gg", expand: false, hint: "Message to send" };
        DELAY: "Delay", "Milliseconds to wait after dying before sending",
            Slider { min: 0.0, max: 5000.0, value: 800.0, decimals: 0 };
        ON_DEATH: "On death", "Trigger when you die",
            Toggle { on: true };
    }

    Waypoints / waypoints: Utility, Legit,
        "Saved positions listed on the HUD with their distance; manage them with the .waypoint command" {
        RANGE: "Range", "Only waypoints within this many blocks are listed",
            Slider { min: 32.0, max: 512.0, value: 256.0, decimals: 0 };
        MAX_SHOWN: "Max shown", "Nearest waypoints to list",
            Slider { min: 1.0, max: 8.0, value: 5.0, decimals: 0 };
    }

    Minimap / minimap: Utility, Legit,
        "A north-up terrain map built from the chunks you have loaded; it only shows terrain your client has seen" {
        SIZE: "Size", "Panel width and height in pixels",
            Slider { min: 64.0, max: 128.0, value: 128.0, decimals: 0 };
        ZOOM: "Zoom", "Blocks per pixel; higher zooms out",
            Slider { min: 1.0, max: 8.0, value: 2.0, decimals: 0 };
        BACKGROUND: "Background", "Draw a dark frame behind the map",
            Toggle { on: true };
    }

    InventoryHud / inventory_hud: Utility, Legit,
        "Draws your inventory on screen so you never open it to check what you carry" {
        BACKGROUND: "Background", "Draw a dark panel behind the slots",
            Toggle { on: true };
        SCALE: "Scale", "Size multiplier for the whole panel",
            Slider { min: 0.5, max: 2.0, value: 1.0, decimals: 2 };
    }

    ItemCounter / item_counter: Utility, Legit,
        "Counts every stack of your held item across the inventory" {
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    ItemDurability / item_durability: Interface, Legit,
        "Shows the durability of the tool or armor you are holding, with a colored bar" {
        BACKGROUND: "Background", "Draw a dark strip behind the text",
            Toggle { on: true };
    }

    MemoryUsage / memory_usage: Performance, Legit,
        "Shows the client's memory usage in the HUD extras" {}

    DynamicFps / dynamic_fps: Performance, Legit,
        "Lowers the frame rate while you are away from the keyboard to save power" {
        AFK_AFTER: "AFK after", "Seconds without input before the idle limit kicks in",
            Slider { min: 10.0, max: 600.0, value: 60.0, decimals: 0 };
    }

    EntityCulling / entity_culling: Performance, Legit,
        "Skips rendering entities farther than the chosen distance; they are still simulated and visible in world maps" {
        DISTANCE: "Distance", "Entities beyond this many blocks are not drawn",
            Slider { min: 16.0, max: 512.0, value: 128.0, decimals: 0 };
    }

    ChunkOptimizer / chunk_optimizer: Performance, Legit,
        "Caps how many chunk section meshes upload per frame, trading world loading speed for steadier frame times" {
        BUDGET: "Budget", "Share of the normal per-frame mesh upload budget to allow",
            Slider { min: 0.1, max: 1.0, value: 1.0, decimals: 2 };
    }

    FpsOptimizer / fps_optimizer: Performance, Legit,
        "Eases the render resolution down while frame times miss the target, and back up when there is headroom" {
        TARGET_FPS: "Target FPS", "Frame rate the optimizer aims for",
            Slider { min: 30.0, max: 240.0, value: 60.0, decimals: 0 };
        MIN_SCALE: "Minimum scale", "Lowest render resolution share it may drop to",
            Slider { min: 0.25, max: 1.0, value: 0.5, decimals: 2 };
    }

    MainMenu / main_menu: Interface, Legit,
        "Chooses what draws behind the menus" {
        BACKGROUND: "Background", "The rotating panorama or the classic dirt tile",
            Enum<MenuBackground> { default: MenuBackground::Panorama };
    }

    CustomChat / custom_chat: Interface, Legit,
        "Adjusts the chat history's background" {
        OPACITY: "Opacity", "Multiplier on the chat history background",
            Slider { min: 0.0, max: 1.0, value: 1.0, decimals: 2 };
    }

    HudEditor / hud_editor: Interface, Legit,
        "Binds a key that opens the HUD editor straight from a menu" {
        KEY: "Open key", "Press while in a menu to open the HUD editor",
            Key { default: Bound::Unbound };
    }

    ModMenu / mod_menu: Interface, Legit,
        "Binds a key that opens the client's mod menu" {
        KEY: "Open key", "Press while in a menu to open the mod menu",
            Key { default: Bound::Unbound };
    }

    ChatTranslator / chat_translator: Interface, Legit,
        "Appends a machine translation under incoming chat messages, via a public HTTP API you choose. Chat text is sent to that API" {
        TARGET: "Target language", "Two letter language code to translate into, e.g. en, de, zh",
            Text { max_len: 8, default: "en", expand: false, hint: "en" };
        API_URL: "API URL",
            "Template with {q} for the text and {tl} for the target language; must answer Google translate_a style JSON",
            Text { max_len: 200, default: "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={tl}&dt=t&q={q}", expand: false, hint: "https://..." };
    }

    ScreenshotManager / screenshot_manager: Interface, Legit,
        "Opens the folder where your screenshots are saved" {
        FOLDER: "Open Folder", "Reveal the screenshots folder in your file manager",
            Button { text: "Open Folder", key: "open_folder" };
    }
}
