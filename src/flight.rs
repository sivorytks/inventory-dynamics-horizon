//! A stack moved by the game itself (shift-click, number-key swap) flies to its new slot.
//!
//! The destination slot is not drawn in place until the flight is over: the game
//! asks here, slot by slot, where to draw what.
use std::sync::Mutex;
use std::time::Instant;

mod tuning {
    pub const TOTAL: f32 = 0.14; // seconds
    pub const TRAVEL: f32 = 0.09; // seconds: the stack has arrived after this
    pub const SPIN_FROM: f32 = 0.07; // seconds: the lean starts just before arrival
    pub const SPIN_DEGREES: f32 = 135.0;
}

struct Flight {
    from: [f32; 2], // top left of the source slot, GUI px
    to: [f32; 2],
    started: Instant,
}

static FLIGHTS: Mutex<Vec<Flight>> = Mutex::new(Vec::new());

pub fn start(from: [f32; 2], to: [f32; 2]) {
    if let Ok(mut flights) = FLIGHTS.lock() {
        flights.retain(|f| f.to != to);
        flights.push(Flight { from, to, started: Instant::now() });
    }
}

pub fn clear() {
    if let Ok(mut flights) = FLIGHTS.lock() {
        flights.clear();
    }
}

/// For the slot whose top left corner is `slot`: where to draw its stack right now,
/// the pivot of the lean and its `[sin, cos]`. `None` when nothing is flying there.
pub fn pose(slot: [f32; 2]) -> Option<([f32; 2], [f32; 2], [f32; 2])> {
    let mut flights = FLIGHTS.lock().ok()?;
    flights.retain(|f| f.started.elapsed().as_secs_f32() < tuning::TOTAL);
    let flight = flights
        .iter()
        .find(|f| (f.to[0] - slot[0]).abs() < 0.5 && (f.to[1] - slot[1]).abs() < 0.5)?;
    let t = flight.started.elapsed().as_secs_f32();
    let along = (t / tuning::TRAVEL).min(1.0);
    let along = along * along * (3.0 - 2.0 * along);
    let at = [
        flight.from[0] + (flight.to[0] - flight.from[0]) * along,
        flight.from[1] + (flight.to[1] - flight.from[1]) * along,
    ];
    let spin = ((t - tuning::SPIN_FROM) / (tuning::TOTAL - tuning::SPIN_FROM)).clamp(0.0, 1.0);
    // Same sense as the cursor stack: it trails behind the way it is going.
    let sense = if flight.to[0] < flight.from[0] { 1.0 } else { -1.0 };
    let (sin, cos) = (sense * spin * tuning::SPIN_DEGREES).to_radians().sin_cos();
    Some((at, [at[0] + 8.0, at[1] + 4.0], [sin, cos]))
}
