//! What the open screen drew last frame: every slot's stack where it was drawn and
//! the stack on the cursor. Read from the drawing itself, so it works on any screen
//! with slots: the inventory, the creative inventory, chests and stations.
use std::sync::Mutex;

#[derive(Clone, Default, PartialEq)]
pub struct Drawn {
    pub item: String,
    pub count: u32,
}

#[derive(Clone, Default)]
pub struct Frame {
    /// Top left corner of each slot in GUI px, and its stack (empty item for none).
    pub slots: Vec<([f32; 2], Drawn)>,
    pub carried: Option<Drawn>,
    pub cursor: Option<[f32; 2]>,
}

static NOW: Mutex<Option<Frame>> = Mutex::new(None);

/// A slot is being drawn at `at`.
pub fn slot(at: [f32; 2], item: Option<(&str, u32)>) {
    if let Ok(mut now) = NOW.lock() {
        let drawn = item.map_or_else(Drawn::default, |(item, count)| Drawn { item: item.to_owned(), count });
        now.get_or_insert_default().slots.push((at, drawn));
    }
}

/// The stack on the cursor is being drawn.
pub fn carried(item: &str, count: u32, cursor: [f32; 2]) {
    if let Ok(mut now) = NOW.lock() {
        let frame = now.get_or_insert_default();
        frame.carried = Some(Drawn { item: item.to_owned(), count });
        frame.cursor = Some(cursor);
    }
}

/// Everything drawn since the last call.
pub fn take() -> Frame {
    NOW.lock().ok().and_then(|mut now| now.take()).unwrap_or_default()
}
