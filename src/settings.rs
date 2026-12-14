//! The player's choices: one table, shown on the mod's own screen (see `ui`) and, as a
//! plain list, under Options > Mods > Inventory Dynamics > Config.
use mod_api::{ClientHost, Registrar, SettingSpec};
use std::sync::atomic::{AtomicBool, Ordering};

pub const ID: &str = "inventory_dynamics";

static DIRTY: AtomicBool = AtomicBool::new(true);

pub fn take_dirty() -> bool {
    DIRTY.swap(false, Ordering::AcqRel)
}

#[derive(Clone, Copy)]
pub enum Kind {
    Toggle(bool),
    /// Smallest, largest, step, default.
    Range(f32, f32, f32, f32),
    /// The options' names and the default one.
    Choice(&'static [&'static str], usize),
}

#[derive(Clone, Copy)]
pub struct Setting {
    pub key: &'static str,
    pub kind: Kind,
    pub tab: usize,
    pub section: &'static str,
}

const fn s(tab: usize, section: &'static str, key: &'static str, kind: Kind) -> Setting {
    Setting { key, kind, tab, section }
}
const ON: Kind = Kind::Toggle(true);
const OFF: Kind = Kind::Toggle(false);
const COUNT: Kind = Kind::Range(0.0, 3.0, 0.05, 1.0);
const COOLDOWN: Kind = Kind::Range(0.25, 4.0, 0.05, 1.0);

/// In the order the screen lists them. The defaults are what was measured.
pub const ALL: &[Setting] = &[
    s(0, "main", "enabled", ON),
    s(0, "main", "inventory_button", ON),
    s(0, "visual", "deletion_mode", Kind::Choice(&["oldest", "newest"], 0)),
    s(0, "visual", "fragment_limit", Kind::Range(100.0, 5000.0, 100.0, 5000.0)),
    s(0, "visual", "fragment_opacity", Kind::Range(0.05, 1.0, 0.05, 1.0)),
    s(0, "visual", "fade_out", Kind::Range(0.0, 2.0, 0.1, 0.0)),
    s(0, "visual", "fragment_size", Kind::Range(0.5, 2.5, 0.05, 1.0)),
    s(0, "visual", "fragment_lifetime", Kind::Range(0.5, 5.0, 0.1, 2.0)),
    s(0, "items", "list_mode", Kind::Choice(&["off", "blacklist", "whitelist"], 0)),
    s(1, "global", "fragment_amount", COUNT),
    s(1, "global", "cooldown", COOLDOWN),
    s(1, "cursor", "cursor_fragments", ON),
    s(1, "cursor", "cursor_count", COUNT),
    s(1, "cursor", "cursor_cooldown", COOLDOWN),
    s(1, "hovered", "hover_fragments", OFF),
    s(1, "hovered", "hover_count", COUNT),
    s(1, "hovered", "hover_cooldown", COOLDOWN),
    s(1, "slots", "idle_fragments", OFF),
    s(1, "slots", "idle_count", COUNT),
    s(1, "slots", "idle_cooldown", COOLDOWN),
    s(1, "actions", "slot_fragments", ON),
    s(1, "actions", "take_fragments", ON),
    s(1, "actions", "put_fragments", ON),
    s(1, "actions", "quick_move_fragments", ON),
    s(1, "actions", "action_count", COUNT),
    s(1, "actions", "action_chance", Kind::Range(0.0, 100.0, 5.0, 100.0)),
    s(2, "swing", "swing", ON),
    s(2, "swing", "swing_strength", Kind::Range(0.25, 2.0, 0.05, 1.0)),
    s(2, "flight", "flight", ON),
];

pub fn find(key: &str) -> Option<&'static Setting> {
    ALL.iter().find(|s| s.key == key)
}

/// The value now, as a number: 0 or 1 for a toggle, the index for a choice.
pub fn get(host: &dyn ClientHost, setting: &Setting) -> f32 {
    match setting.kind {
        Kind::Toggle(on) => f32::from(u8::from(host.setting_bool(setting.key).unwrap_or(on))),
        Kind::Range(_, _, _, at) => host.setting_f64(setting.key).map_or(at, |v| v as f32),
        Kind::Choice(_, at) => host.setting_choice(setting.key).map_or(at as f32, |v| v as f32),
    }
}

pub fn default_of(setting: &Setting) -> f32 {
    match setting.kind {
        Kind::Toggle(on) => f32::from(u8::from(on)),
        Kind::Range(_, _, _, at) => at,
        Kind::Choice(_, at) => at as f32,
    }
}

/// Keeps `value` for `setting`, in the form the game reads back.
pub fn set(host: &dyn ClientHost, setting: &Setting, value: f32) {
    let text = match setting.kind {
        Kind::Toggle(_) => (value > 0.5).to_string(),
        Kind::Range(min, max, step, _) => {
            let v = ((value - min) / step).round() * step + min;
            format!("{}", (f64::from(v.clamp(min, max)) * 100.0).round() / 100.0)
        }
        Kind::Choice(options, _) => (value as usize % options.len()).to_string(),
    };
    host.set_setting(ID, setting.key, &text);
    DIRTY.store(true, Ordering::Release);
}

/// Where particles can come from, each with its own switch and rates.
#[derive(Clone, Copy)]
pub struct Source {
    pub on: bool,
    pub count: f32,
    pub cooldown: f32,
}

/// One frame's reading of the settings.
#[derive(Clone, Copy)]
pub struct Options {
    pub enabled: bool,
    pub inventory_button: bool,
    pub swing: bool,
    pub swing_strength: f32,
    pub flight: bool,
    pub cursor: Source,
    pub hover: Source,
    pub idle: Source,
    pub actions: bool,
    pub take: bool,
    pub put: bool,
    pub quick_move: bool,
    pub action_count: f32,
    /// 0..1.
    pub action_chance: f32,
    pub list_mode: usize,
    pub newest_goes: bool,
    pub fade_out: f32,
    pub size: f32,
    pub opacity: f32,
    pub lifetime: f32,
    pub limit: usize,
}

impl Default for Options {
    fn default() -> Self {
        let off = Source { on: false, count: 1.0, cooldown: 1.0 };
        Self {
            enabled: true,
            inventory_button: true,
            swing: true,
            swing_strength: 1.0,
            flight: true,
            cursor: Source { on: true, ..off },
            hover: off,
            idle: off,
            actions: true,
            take: true,
            put: true,
            quick_move: true,
            action_count: 1.0,
            action_chance: 1.0,
            list_mode: 0,
            newest_goes: false,
            fade_out: 0.0,
            size: 1.0,
            opacity: 1.0,
            lifetime: 2.0,
            limit: 5000,
        }
    }
}

impl Options {
    pub fn read(host: &dyn ClientHost) -> Self {
        let on = |key: &str, default: bool| host.setting_bool(key).unwrap_or(default);
        let f = |key: &str, default: f32| host.setting_f64(key).map_or(default, |v| v as f32);
        let ch = |key: &str, default: usize| host.setting_choice(key).map_or(default, |v| v as usize);
        let all = f("fragment_amount", 1.0);
        let wait = f("cooldown", 1.0);
        let source = |switch: &str, sw_def: bool, count: &str, cooldown: &str| Source {
            on: on(switch, sw_def),
            count: all * f(count, 1.0),
            cooldown: (wait * f(cooldown, 1.0)).max(0.01),
        };
        Self {
            enabled: on("enabled", true),
            inventory_button: on("inventory_button", true),
            swing: on("swing", true),
            swing_strength: f("swing_strength", 1.0),
            flight: on("flight", true),
            cursor: source("cursor_fragments", true, "cursor_count", "cursor_cooldown"),
            hover: source("hover_fragments", false, "hover_count", "hover_cooldown"),
            idle: source("idle_fragments", false, "idle_count", "idle_cooldown"),
            actions: on("slot_fragments", true),
            take: on("take_fragments", true),
            put: on("put_fragments", true),
            quick_move: on("quick_move_fragments", true),
            action_count: all * f("action_count", 1.0),
            action_chance: f("action_chance", 100.0) / 100.0,
            list_mode: ch("list_mode", 0),
            newest_goes: ch("deletion_mode", 0) > 0,
            fade_out: f("fade_out", 0.0),
            size: f("fragment_size", 1.0),
            opacity: f("fragment_opacity", 1.0),
            lifetime: f("fragment_lifetime", 2.0),
            limit: f("fragment_limit", 5000.0) as usize,
        }
    }
}

/// Labels and tooltips are translation keys, see `assets/inventory_dynamics/lang/`.
pub fn register(r: &mut dyn Registrar) {
    for setting in ALL {
        let key = setting.key;
        let label = format!("{ID}.setting.{key}");
        let spec = match setting.kind {
            Kind::Toggle(on) => SettingSpec::toggle(key, label, on),
            Kind::Range(min, max, step, at) => {
                let wide = |v: f32| (f64::from(v) * 100.0).round() / 100.0;
                SettingSpec::range(key, label, wide(min), wide(max), wide(step), wide(at))
            }
            Kind::Choice(options, at) => SettingSpec::choice(
                key,
                label,
                options.iter().map(|o| format!("{ID}.choice.{key}.{o}")),
                at,
            ),
        };
        // Refused only for a malformed or repeated key, which these are not; the default then applies.
        let _ = r.register_setting(spec.tooltip(format!("{ID}.setting.{key}.tooltip")));
    }
}
