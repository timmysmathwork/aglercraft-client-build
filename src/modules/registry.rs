use std::ops::Range;

use super::better_tooltips::{DEFAULT_DISPLAY as BETTER_TOOLTIPS_DISPLAY, DisplayWhen};
use super::extra_hud::{Durability, Shown};
use super::fullbright::FullbrightMode;
use super::freecam::InputMode;
use super::list::BitList;
use super::extras::MenuBackground;
use super::optimizers::AnchorParticles;
use super::shulker_tooltips::ShulkerStyle;
use super::visual::DayTime;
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

const SHULKER_LIST: Show = Show::is(
    shulker_tooltips::STYLE.0,
    &[ShulkerStyle::List as u8, ShulkerStyle::Both as u8],
);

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

    ShulkerTooltips / shulker_tooltips: Utility, Legit,
        "Previews a shulker box's contents when you hover over it: an icon grid, a list of names and counts, or both" {
        STYLE: "Style",
            "Grid draws the box's slots with icons; List writes the contents merged by item, most first; Both draws the grid with the list under it",
            Enum<ShulkerStyle> { default: ShulkerStyle::Grid };
        SHOW_COUNT: "Quantities",
            "Write the stack size after each item's name in the list",
            Toggle { on: true } if SHULKER_LIST;
        MAX_ROWS: "Max rows",
            "List at most this many items, then summarize the rest as +N more",
            Slider { min: 4.0, max: 16.0, value: 8.0, decimals: 0 } if SHULKER_LIST;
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

    TabListCustomizer / tab_list_customizer: Visual, Legit,
        "Shows latency numbers in the player list and toggles the ping icons" {
        PING_NUMBERS: "Ping numbers", "Write each player's server-reported latency in milliseconds",
            Toggle { on: true };
        ICONS: "Ping icons", "Show the signal bars icon",
            Toggle { on: true };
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

    CrystalOptimizer / crystal_optimizer: Performance, Legit,
        "Skips drawing end-crystal beams and end-crystal entities beyond the ranges you pick. The crystals keep spinning, targeting and exploding as the server says" {
        BEAMS: "Draw beams", "Draw the beam a crystal aims at its target block",
            Toggle { on: true };
        BEAM_RANGE: "Beam range",
            "A crystal farther than this never draws its beam, even with beams on",
            Slider { min: 16.0, max: 256.0, value: 96.0, decimals: 0 };
        RANGE: "Render range",
            "End crystals farther than this are not drawn at all",
            Slider { min: 32.0, max: 256.0, value: 128.0, decimals: 0 };
    }

    AnchorOptimizer / anchor_optimizer: Performance, Legit,
        "Throttles the smoke and hum charged respawn anchors give off around you. Charging, damage and light are untouched" {
        PARTICLES: "Particles",
            "All keeps every wisp; Reduced spawns about a quarter as many; None spawns none",
            Enum<AnchorParticles> { default: AnchorParticles::Reduced };
        SOUND: "Ambient sound", "Keep the anchor's quiet hum",
            Toggle { on: true };
        RANGE: "Range", "Anchors farther than this are treated as silent",
            Slider { min: 8.0, max: 64.0, value: 24.0, decimals: 0 };
    }

    MainMenu / main_menu: Interface, Legit,
        "Chooses what draws behind the menus" {
        BACKGROUND: "Background", "The rotating panorama or the classic dirt tile",
            Enum<MenuBackground> { default: MenuBackground::Panorama };
    }

    HudEditor / hud_editor: Interface, Legit,
        "Binds a key that opens the HUD editor straight from a menu" {
        KEY: "Open key", "Press while in a menu to open the HUD editor",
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
}
