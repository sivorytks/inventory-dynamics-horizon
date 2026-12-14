//! Inventory Dynamics: lively inventory screens (original implementation).
//!
//! The stack on the cursor hangs from it and swings; items shed particles of
//! their kind while held and where they land in or leave a slot; shift-clicked
//! stacks fly to their new slot.
//!
//! Everything here is written from observed behaviour only; no third-party code or assets.
/// The packaged icon, attached to the mod's entry on the Mods screen.
pub const ICON_PNG: &[u8] = include_bytes!("../icon.png");

pub mod families;
pub mod art;
pub mod flight;
mod items;
pub mod particles;
pub mod scene;
mod settings;
pub mod tilt;
mod ui;

use families::{Cause, Effect};
use mod_api::{
    self, ClientHost, ClientModifiers, ClientTickPreEvent, Flow, Hooks, InputKeyEvent, KeyAction, KeyRegistration,
    Registrar, RegistrationContext, ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent,
    ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent, ScreenMouseScrolledPreEvent,
    ScreenRenderBackgroundEvent, ScreenRenderPostEvent,
};
use settings::{ID, Options, Source};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

const OPEN_KEY: &str = "open_settings";
const ITEM_KEY: &str = "toggle_item";

#[derive(Clone, PartialEq, Default)]
struct SlotSig {
    item: String,
    count: u32,
}

/// One stack that sheds as it sits somewhere: its effects and their running clocks.
struct Emitter {
    item: String,
    effects: Vec<Effect>,
    clocks: Vec<(f32, f32)>,
}

impl Emitter {
    fn new(item: &str) -> Self {
        let effects = families::effects(item);
        let clocks = vec![(0.0, 0.0); effects.len()];
        Self { item: item.to_owned(), effects, clocks }
    }

    /// A frame of `dt` seconds at `at`, having travelled `moved` GUI px.
    fn run(&mut self, w: &mut particles::World, at: [f32; 2], dt: f32, moved: f32, source: Source) {
        for (effect, (hold, travel)) in self.effects.iter().zip(self.clocks.iter_mut()) {
            // Notes only play while the stack is still.
            if moved > 0.0 && *effect == Effect::Notes {
                *hold = 0.0;
            }
            // A longer cooldown is slower time.
            let (dt, moved) = (dt / source.cooldown, moved / source.cooldown);
            families::spawn(w, &self.item, *effect, Cause::Hold, at, hold, dt, source.count);
            if moved > 0.0 {
                families::spawn(w, &self.item, *effect, Cause::Travel(moved), at, travel, dt, source.count);
            }
        }
    }
}

#[derive(Default)]
struct State {
    prev_slots: Vec<SlotSig>,
    prev_at: Vec<[f32; 2]>,
    prev_carried: SlotSig,
    frame_buf: scene::Frame,
    last_mouse: Option<[f32; 2]>,
    last_frame: Option<Instant>,
    options_at: Option<Instant>,
    held: Option<Emitter>,
    hovered: Option<(usize, Emitter)>,
    idle: BTreeMap<usize, Emitter>,
    /// The item under the pointer (or on it), for the list key.
    pointed: Option<String>,
    /// What the list key did, and when.
    notice: Option<(String, Instant)>,
    options: Options,
}

/// A representative colour of an item, for the rare particle drawn before the game drew its texture.
pub fn color_for_id(id: &str) -> [f32; 3] {
    let name = id.rsplit(':').next().unwrap_or(id);
    const TABLE: &[(&str, u32)] = &[
        ("log", 0x6B4F2A), ("wood", 0x6B4F2A), ("planks", 0xB8945F), ("stick", 0x8B6B3A),
        ("cobblestone", 0x7D7D7D), ("stone", 0x8A8A8A), ("deepslate", 0x4A4A50), ("dirt", 0x866043),
        ("grass", 0x5F9B3C), ("leaves", 0x3F7F2A), ("sand", 0xDBCF9B), ("gravel", 0x837F7E),
        ("coal", 0x2B2B2B), ("iron", 0xD8D8D8), ("gold", 0xF2CF3D), ("diamond", 0x4AEDD9),
        ("emerald", 0x17DD62), ("apple", 0xD62A1C), ("bread", 0xC9984A), ("wool", 0xE8E8E8),
    ];
    let hex = TABLE.iter().find(|(k, _)| name.contains(k)).map_or(0x9A8A7A, |(_, c)| *c);
    [((hex >> 16) & 0xFF) as f32 / 255.0, ((hex >> 8) & 0xFF) as f32 / 255.0, (hex & 0xFF) as f32 / 255.0]
}

/// Whether `key` with `modifiers` is what the player bound to our mapping `id`.
fn bound(host: &dyn ClientHost, id: &str, key: &str, modifiers: u32) -> bool {
    host.all_keybinds()
        .iter()
        .any(|k| k.owner == ID && k.id == id && k.key == key && k.modifiers == modifiers & 7)
}

fn inventory_screen(id: &str) -> bool {
    matches!(id, "inventory" | "creative")
}

#[derive(Default)]
struct Mod {
    state: Mutex<State>,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        settings::register(r);
        for (id, key, modifiers) in [(OPEN_KEY, "key.keyboard.o", 2), (ITEM_KEY, "key.keyboard.h", 2)] {
            r.register_key_mapping(
                KeyRegistration::new(id, key)
                    .label(&format!("{ID}.key.{id}"))
                    .modifiers(ClientModifiers::new(modifiers)),
            );
        }
    }

    // Before the slots are drawn, so a flight hides its destination from the first frame.
    // What the slots held is read from the last frame's drawing (see `scene`).
    fn screen_render_background(&self, host: &dyn ClientHost, event: &mut ScreenRenderBackgroundEvent<'_>) {
        let Ok(mut st) = self.state.lock() else { return };
        let mut drawn = std::mem::take(&mut st.frame_buf);
        scene::take_into(&mut drawn);

        // A gap in frames means the screen was closed: what changed meanwhile is not a move.
        let now = Instant::now();
        let dt = st.last_frame.map_or(0.0, |t| (now - t).as_secs_f32());
        let reset = st.last_frame.is_none() || dt > 0.25;
        if reset {
            st.prev_slots.clear();
            st.prev_at.clear();
            st.prev_carried.item.clear();
            st.prev_carried.count = 0;
            st.held = None;
            st.hovered = None;
            st.idle.clear();
            flight::clear();
            particles::clear();
            st.last_mouse = None;
        }
        st.last_frame = Some(now);

        let refresh_opts = reset
            || settings::take_dirty()
            || st.options_at.is_none_or(|t| now.saturating_duration_since(t).as_secs_f32() >= 0.25);
        if refresh_opts {
            st.options = Options::read(host);
            st.options_at = Some(now);
            let o = st.options;
            tilt::set_strength(if o.enabled && o.swing { o.swing_strength } else { 0.0 });
            if let Ok(mut w) = particles::WORLD.lock() {
                w.limit = o.limit.max(1);
                w.opacity = o.opacity;
                w.scale = o.size;
                w.life_scale = o.lifetime / 2.0;
                w.newest_goes = o.newest_goes;
                w.fade_on_limit = o.fade_out;
            }
        }
        let o = st.options;
        if !o.enabled {
            flight::clear();
            particles::clear();
            st.frame_buf = drawn;
            return;
        }
        if !drawn.active_slots().is_empty()
            || drawn.carried_active().is_some()
            || !st.prev_slots.is_empty()
            || st.prev_carried.count > 0
        {
            observe(host, &mut st, &drawn, event.screen.mouse, dt.min(0.1));
        }
        st.frame_buf = drawn;
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() == Some(ID) {
            ui::render(host, &mut *event.draw, event.screen.mouse);
            return;
        }
        if !inventory_screen(event.screen.id) {
            return;
        }
        let Ok(st) = self.state.lock() else { return };
        if st.options.inventory_button {
            ui::draw_button(host, &mut *event.draw, event.screen.rect, event.screen.mouse);
        }
        if let Some((text, since)) = &st.notice
            && since.elapsed().as_secs_f32() < 2.5
        {
            let width = event.draw.text_width(text) + 8.0;
            let [x, y, w, _] = event.screen.rect;
            let at = [(x + (w - width) / 2.0).floor(), (y - 16.0).max(2.0)];
            event.draw.fill([at[0], at[1], width, 13.0], 0xF012_1A36);
            event.draw.text(text, [at[0] + 4.0, at[1] + 3.0], 0xFF9F_DC6E, true);
        }
    }

    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        ui::tick(host);
    }

    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if event.action == KeyAction::Press
            && host.playing()
            && bound(host, OPEN_KEY, event.key, event.modifiers.into())
        {
            ui::open(false);
        }
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        if !inventory_screen(event.screen.id) {
            return Flow::Continue;
        }
        let modifiers = event.modifiers.into();
        if bound(host, OPEN_KEY, event.key, modifiers) {
            ui::open(true);
            return Flow::Cancel;
        }
        if bound(host, ITEM_KEY, event.key, modifiers) {
            let Ok(mut st) = self.state.lock() else { return Flow::Continue };
            if let Some(item) = st.pointed.clone() {
                let listed = items::toggle(host, &item);
                let key = if listed { "screen.listed" } else { "screen.unlisted" };
                let text = host.translate(&format!("{ID}.{key}")).unwrap_or_else(|| key.to_owned());
                st.notice = Some((format!("{text}: {item}"), Instant::now()));
            }
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(ID) {
            ui::press(host, event.screen.mouse, event.button == 1);
            return Flow::Cancel;
        }
        let Ok(st) = self.state.lock() else { return Flow::Continue };
        let button = ui::button_at(event.screen.rect);
        let [x, y, w, h] = button;
        let [mx, my] = event.screen.mouse;
        if inventory_screen(event.screen.id)
            && st.options.inventory_button
            && (x..x + w).contains(&mx)
            && (y..y + h).contains(&my)
        {
            // With a stack on the cursor a click beside the panel would throw it away: not here.
            if st.prev_carried.count == 0 {
                ui::open(true);
            }
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        _: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(ID) {
            return Flow::Continue;
        }
        ui::release();
        Flow::Cancel
    }

    fn screen_mouse_dragged_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        if host.mod_screen() != Some(ID) {
            return Flow::Continue;
        }
        ui::drag(host, event.screen.mouse);
        Flow::Cancel
    }

    fn screen_mouse_scrolled_pre(&self, host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        if host.mod_screen() != Some(ID) {
            return Flow::Continue;
        }
        ui::scroll(event.scroll[1] as f32);
        Flow::Cancel
    }
}

fn drawn_parts(d: &scene::Drawn) -> (&str, u32) {
    if d.count > 0 && !d.item.is_empty() {
        (&d.item, d.count)
    } else {
        ("", 0)
    }
}

/// A stack landed in or left a slot.
fn shed(host: &dyn ClientHost, o: &Options, item: &str, cause: Cause, at: [f32; 2], by_game: bool) {
    let wanted = match cause {
        Cause::Take => o.take,
        _ => o.put,
    };
    if !o.actions || !wanted || (by_game && !o.quick_move) || !items::allows(host, o.list_mode, item) {
        return;
    }
    let Ok(mut w) = particles::WORLD.lock() else { return };
    if w.rand() >= o.action_chance {
        return;
    }
    for effect in families::effects(item) {
        let mut clock = 0.0;
        families::spawn(&mut w, item, effect, cause, at, &mut clock, 0.0, o.action_count);
    }
}

fn observe(host: &dyn ClientHost, st: &mut State, drawn: &scene::Frame, mouse: [f32; 2], dt: f32) {
    let slots = drawn.active_slots();
    let (held_item, held_count) = match drawn.carried_active() {
        Some(c) => (c.item.as_str(), c.count),
        None => ("", 0),
    };
    // The game moved stacks itself when the cursor held the same thing before and after.
    let by_game = held_count == st.prev_carried.count && held_item == st.prev_carried.item;
    if !by_game {
        st.prev_carried.item.clear();
        st.prev_carried.item.push_str(held_item);
        st.prev_carried.count = held_count;
    }
    let o = st.options;

    // Compare only with a frame that drew the same slots in the same places.
    let same_layout = !slots.is_empty()
        && slots.len() == st.prev_at.len()
        && slots.iter().zip(st.prev_at.iter()).all(|((at, _), prev)| *at == *prev);

    if same_layout {
        let before = &st.prev_slots;
        for (i, (a, (rect, d))) in before.iter().zip(slots.iter()).enumerate() {
            let (b_item, b_count) = drawn_parts(d);
            if a.count == b_count && a.item == b_item {
                continue;
            }
            let _ = i;
            let centre = [rect[0] + 8.0, rect[1] + 8.0];
            if b_count > 0 && (a.item != b_item || b_count > a.count) {
                // A stack landed here.
                let source = by_game
                    .then(|| {
                        before.iter().zip(slots.iter()).position(|(was, (_, is_d))| {
                            let (is_item, is_count) = drawn_parts(is_d);
                            was.count > 0
                                && was.item == b_item
                                && (is_item != b_item || is_count < was.count)
                        })
                    })
                    .flatten()
                    .map(|j| slots[j].0);
                if let Some(from) = source.filter(|_| o.flight) {
                    flight::start(from, *rect);
                    continue;
                }
                shed(host, &o, b_item, Cause::Put, centre, by_game);
            } else if a.count > 0 && (a.item != b_item || b_count < a.count) {
                // A stack (or part of it) left this slot.
                // Thrown out with a key, nothing lands anywhere: nothing is shed then.
                let landed = before.iter().zip(slots.iter()).any(|(was, (_, is_d))| {
                    let (is_item, is_count) = drawn_parts(is_d);
                    is_count > 0
                        && is_item == a.item
                        && (was.item != is_item || is_count > was.count)
                });
                if by_game && !landed {
                    continue;
                }
                shed(host, &o, &a.item, Cause::Take, centre, by_game);
            }
        }
    }
    if !slots.is_empty() {
        if st.prev_slots.len() < slots.len() {
            st.prev_slots.resize_with(slots.len(), SlotSig::default);
        } else {
            st.prev_slots.truncate(slots.len());
        }
        st.prev_at.clear();
        for (dst, (at, d)) in st.prev_slots.iter_mut().zip(slots.iter()) {
            let (item, count) = drawn_parts(d);
            if dst.item != item {
                dst.item.clear();
                dst.item.push_str(item);
            }
            dst.count = count;
            st.prev_at.push(*at);
        }
    }

    let mouse = drawn.cursor.unwrap_or(mouse);
    let under = st
        .prev_at
        .iter()
        .position(|at| (at[0]..at[0] + 16.0).contains(&mouse[0]) && (at[1]..at[1] + 16.0).contains(&mouse[1]));
    let under_idx = under.filter(|&i| st.prev_slots.get(i).is_some_and(|s| s.count > 0));
    let pointed_str = if held_count > 0 {
        Some(held_item)
    } else {
        under_idx.map(|i| st.prev_slots[i].item.as_str())
    };
    match pointed_str {
        Some(item) => {
            if st.pointed.as_deref() != Some(item) {
                if let Some(p) = &mut st.pointed {
                    p.clear();
                    p.push_str(item);
                } else {
                    st.pointed = Some(item.to_owned());
                }
            }
        }
        None => st.pointed = None,
    }

    let run_idle = o.idle.on && !st.prev_slots.is_empty();
    let run_hover = o.hover.on
        && under_idx.is_some_and(|i| items::allows(host, o.list_mode, &st.prev_slots[i].item));
    let run_cursor = held_count > 0 && o.cursor.on && items::allows(host, o.list_mode, held_item);

    if !o.idle.on && !st.idle.is_empty() {
        st.idle.clear();
    }
    if !run_hover {
        st.hovered = None;
    }
    if held_count == 0 {
        st.last_mouse = None;
        st.held = None;
    }

    if !run_idle && !run_hover && !run_cursor {
        if held_count > 0 {
            st.last_mouse = Some(mouse);
            if st.held.as_ref().is_none_or(|e| e.item != held_item) {
                st.held = Some(Emitter::new(held_item));
            }
        }
        return;
    }

    let Ok(mut w) = particles::WORLD.lock() else { return };

    // Every stack sitting in a slot.
    if run_idle {
        for (i, (slot, at)) in st.prev_slots.iter().zip(st.prev_at.iter()).enumerate() {
            if slot.count == 0 || !items::allows(host, o.list_mode, &slot.item) {
                st.idle.remove(&i);
                continue;
            }
            let emitter = st.idle.entry(i).or_insert_with(|| Emitter::new(&slot.item));
            if emitter.item != slot.item {
                *emitter = Emitter::new(&slot.item);
            }
            emitter.run(&mut w, [at[0] + 8.0, at[1] + 8.0], dt, 0.0, o.idle);
        }
    }

    // The stack under the pointer.
    if run_hover && let Some(i) = under_idx {
        let item = st.prev_slots[i].item.as_str();
        if st.hovered.as_ref().is_none_or(|(at, e)| *at != i || e.item != item) {
            st.hovered = Some((i, Emitter::new(item)));
        }
        let at = [st.prev_at[i][0] + 8.0, st.prev_at[i][1] + 8.0];
        if let Some((_, emitter)) = st.hovered.as_mut() {
            emitter.run(&mut w, at, dt, 0.0, o.hover);
        }
    }

    // The stack on the cursor sheds as it hangs and as it travels.
    if held_count == 0 {
        return;
    }
    let moved = st.last_mouse.map_or(0.0, |l| (mouse[0] - l[0]).hypot(mouse[1] - l[1]));
    st.last_mouse = Some(mouse);
    if st.held.as_ref().is_none_or(|e| e.item != held_item) {
        st.held = Some(Emitter::new(held_item));
    }
    if !run_cursor {
        return;
    }
    let centre = tilt::centre();
    let mut middle = [mouse[0] + centre[0], mouse[1] + centre[1]];
    if held_item.ends_with("torch") && centre[1] > 0.0 {
        // A torch hangs flame down: its flame is below its middle, not above.
        middle[1] += 12.0;
    }
    if let Some(emitter) = st.held.as_mut() {
        emitter.run(&mut w, middle, dt, moved, o.cursor);
    }
}
