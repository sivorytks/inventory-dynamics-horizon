//! The stack on the cursor hangs from it like a pendulum.
//!
//! Each item is held at one point: tools and weapons by the handle, so they hang
//! point down and swing about it; blocks by their top; other things a little above
//! their middle. The weight of the item is a point at a fixed distance from the held
//! point, moved twenty times a second as the game ticks: it keeps going the way it
//! went, falls, and is pulled back to that distance. So a small jerk of the cursor
//! leaves it behind, and a hard one leaves it behind for a tick and then throws it
//! forward. Between ticks the turn and the held point are interpolated, as the game
//! does with everything that moves. The numbers come from measuring the behaviour
//! this mod recreates frame by frame.
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

mod tuning {
    /// Seconds between two steps of the pendulum: a game tick.
    pub const TICK: f32 = 0.05;
    /// Distance from the held point to the weight, GUI px.
    pub const LENGTH: f32 = 7.0;
    /// How much faster the weight falls with each tick, GUI px: a swing of about 1.5 s.
    pub const GRAVITY: f32 = 0.28;
    /// What is left of the weight's speed after a tick.
    pub const KEEP: f32 = 0.99;
}

/// Where an item is held, from its middle in GUI px, and how far it turns when hanging still.
/// `block`: the game draws it as a 3D model.
fn hold(item: &str, block: bool) -> ([f32; 2], f32) {
    let name = item.rsplit(':').next().unwrap_or(item);
    const HANDLED: &[&str] = &[
        "sword", "axe", "pickaxe", "shovel", "hoe", "spear", "mace", "trident", "stick", "rod",
        "bone", "bamboo", "brush", "bow",
    ];
    // Long things lying corner to corner in their icon, held by the top right end.
    const BY_THE_END: &[&str] = &[
        "bread", "carrot", "cod", "salmon", "feather", "kelp", "wheat", "sugar_cane", "beef",
        "porkchop", "mutton", "chicken", "rabbit", "potato", "shard",
    ];
    let handled = HANDLED.iter().any(|h| name.ends_with(h) || name.contains(&format!("{h}_")))
        && name != "bowl"
        && !name.contains("bone_meal")
        && !name.contains("bone_block");
    if block {
        // A block hangs from the middle of its top face.
        ([1.4, -4.7], 0.0)
    } else if name.ends_with("torch") {
        // Held by the foot of the stick, it hangs flame down.
        ([0.0, 6.0], std::f32::consts::PI)
    } else if handled {
        // The handle sits in the bottom left corner of the icon; the blade points down when still.
        ([-5.5, 5.5], 135f32.to_radians())
    } else if BY_THE_END.iter().any(|k| name.contains(k)) {
        // It turns until its middle hangs right below the end it is held by.
        let held = [5.0f32, -6.0];
        (held, -(held[0] / -held[1]).atan())
    } else if ["ingot", "brick", "nugget", "scrap"].iter().any(|k| name.contains(k)) && !name.contains("bricks") {
        // A bar lying almost flat, held by its upper right end: it hangs nearly upright.
        let held = [6.0f32, -2.0];
        (held, -(held[0] / -held[1]).atan())
    } else if name.ends_with("bucket") {
        // Held by the handle's top right: it hangs tilted.
        ([4.0, -6.0], -30f32.to_radians())
    } else {
        ([1.0, -5.0], 0.0)
    }
}

struct Swing {
    item: String,
    pivot: [f32; 2],
    rest: f32,
    /// Radians, clockwise on screen; 0 is the icon as drawn in a slot.
    angle: f32,
    /// Where the weight was at the last tick and the one before, GUI px.
    weight: [f32; 2],
    before: [f32; 2],
    /// The turn of the weight away from straight below, at the last two ticks.
    off: f32,
    was: f32,
    /// The cursor at the last two ticks.
    held: [f32; 2],
    held_before: [f32; 2],
    /// Time since the last tick, s.
    since: f32,
    /// Where the held point is drawn, relative to the cursor.
    lag: [f32; 2],
    then: Option<Instant>,
}

impl Swing {
    fn new(item: &str, block: bool) -> Self {
        let (pivot, rest) = hold(item, block);
        Self {
            item: item.to_owned(),
            pivot,
            rest,
            angle: 0.0,
            weight: [0.0; 2],
            before: [0.0; 2],
            off: 0.0,
            was: 0.0,
            held: [0.0; 2],
            held_before: [0.0; 2],
            since: 0.0,
            lag: [0.0; 2],
            then: None,
        }
    }

    fn advance(&mut self, cursor: [f32; 2], now: Instant, strength: f32) {
        let Some(then) = self.then.replace(now) else {
            // Picked up as it lay in the slot, then it falls into place.
            self.off = -self.rest;
            self.was = self.off;
            let (sin, cos) = self.off.sin_cos();
            self.weight = [
                cursor[0] * strength - sin * tuning::LENGTH,
                cursor[1] * strength + cos * tuning::LENGTH,
            ];
            self.before = self.weight;
            self.held = cursor;
            self.held_before = cursor;
            return;
        };
        self.since += (now - then).as_secs_f32().min(0.2);
        while self.since >= tuning::TICK {
            self.since -= tuning::TICK;
            self.tick(cursor, strength);
        }
        let t = self.since / tuning::TICK;
        let pi = std::f32::consts::PI;
        let turn = (self.off - self.was + pi).rem_euclid(std::f32::consts::TAU) - pi;
        self.angle = self.rest + self.was + turn * t;
        self.lag = [
            self.held_before[0] + (self.held[0] - self.held_before[0]) * t - cursor[0],
            self.held_before[1] + (self.held[1] - self.held_before[1]) * t - cursor[1],
        ];
    }

    fn tick(&mut self, cursor: [f32; 2], strength: f32) {
        // A stronger swing is a cursor that seems to move further.
        let at = [cursor[0] * strength, cursor[1] * strength];
        let next = [
            self.weight[0] + (self.weight[0] - self.before[0]) * tuning::KEEP,
            self.weight[1] + (self.weight[1] - self.before[1]) * tuning::KEEP + tuning::GRAVITY,
        ];
        self.before = self.weight;
        let [dx, dy] = [next[0] - at[0], next[1] - at[1]];
        let far = dx.hypot(dy);
        let [dx, dy] = if far > 1e-3 { [dx / far, dy / far] } else { [0.0, 1.0] };
        self.weight = [at[0] + dx * tuning::LENGTH, at[1] + dy * tuning::LENGTH];
        self.was = self.off;
        self.off = (-dx).atan2(dy);
        self.held_before = self.held;
        self.held = cursor;
    }

    /// Where the middle of the icon is drawn, relative to the cursor.
    fn centre(&self) -> [f32; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let [px, py] = [-self.pivot[0], -self.pivot[1]];
        [self.lag[0] + px * cos - py * sin, self.lag[1] + px * sin + py * cos]
    }
}

struct State {
    start: usize,
    swing: Option<Swing>,
    drawn: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { start: 0, swing: None, drawn: None });

/// The player's swing setting, as bits of an f32; 0 switches the swing off.
static STRENGTH: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

pub fn set_strength(strength: f32) {
    STRENGTH.store(strength.to_bits(), Ordering::Relaxed);
}

/// Called just before the carried stack is drawn, with the number of vertices so far.
pub fn begin(vertex_count: usize) {
    if let Ok(mut state) = STATE.lock() {
        state.start = vertex_count;
    }
}

/// Called just after, with the cursor and the stack's item id. Gives the first vertex
/// of the stack, the cursor, where to draw the held point, the held point of the icon
/// and `[sin, cos]` of the turn: each vertex `v` goes to `to + turn(v - cursor - held)`.
pub fn end(
    cursor: [f32; 2],
    item: &str,
    block: bool,
) -> Option<(usize, [f32; 2], [f32; 2], [f32; 2], [f32; 2])> {
    let mut guard = STATE.lock().ok()?;
    let state = &mut *guard;
    let now = Instant::now();
    let fresh = state.drawn.is_none_or(|t| (now - t).as_secs_f32() > 0.25);
    state.drawn = Some(now);
    let pivot = hold(item, block).0;
    if fresh || state.swing.as_ref().is_none_or(|s| s.item != item || s.pivot != pivot) {
        state.swing = Some(Swing::new(item, block));
    }
    let strength = f32::from_bits(STRENGTH.load(Ordering::Relaxed));
    if strength <= 0.0 {
        return None;
    }
    let swing = state.swing.as_mut()?;
    swing.advance(cursor, now, strength);
    let (sin, cos) = swing.angle.sin_cos();
    let to = [cursor[0] + swing.lag[0], cursor[1] + swing.lag[1]];
    Some((state.start, cursor, to, swing.pivot, [sin, cos]))
}

/// Where the middle of the carried stack was last drawn, relative to the cursor.
pub fn centre() -> [f32; 2] {
    let Ok(state) = STATE.lock() else { return [0.0; 2] };
    let on = f32::from_bits(STRENGTH.load(Ordering::Relaxed)) > 0.0;
    match (&state.swing, on) {
        (Some(swing), true) => swing.centre(),
        _ => [0.0; 2],
    }
}
