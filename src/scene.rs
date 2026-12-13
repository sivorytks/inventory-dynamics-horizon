//! What the open screen drew last frame: every slot's stack where it was drawn and
//! the stack on the cursor. Read from the drawing itself, so it works on any screen
//! with slots: the inventory, the creative inventory, chests and stations.
use std::sync::Mutex;

#[derive(Clone, Default, PartialEq)]
pub struct Drawn {
    pub item: String,
    pub count: u32,
}

impl Drawn {
    pub fn set(&mut self, item: &str, count: u32) {
        if self.item != item {
            self.item.clear();
            self.item.push_str(item);
        }
        self.count = count;
    }

    pub fn clear(&mut self) {
        self.item.clear();
        self.count = 0;
    }
}

#[derive(Clone, Default)]
pub struct Frame {
    /// Reusable backing storage for slots drawn in a frame.
    pub slots: Vec<([f32; 2], Drawn)>,
    slot_count: usize,
    pub carried: Option<Drawn>,
    pub cursor: Option<[f32; 2]>,
}

impl Frame {
    pub fn active_slots(&self) -> &[([f32; 2], Drawn)] {
        &self.slots[..self.slot_count]
    }

    pub fn reset(&mut self) {
        self.slot_count = 0;
        if let Some(c) = &mut self.carried {
            c.clear();
        }
        self.cursor = None;
    }

    pub fn carried_active(&self) -> Option<&Drawn> {
        self.carried.as_ref().filter(|c| c.count > 0 && !c.item.is_empty())
    }
}

static NOW: Mutex<Option<Frame>> = Mutex::new(None);

/// A slot is being drawn at `at`.
pub fn slot(at: [f32; 2], item: Option<(&str, u32)>) {
    if let Ok(mut now) = NOW.lock() {
        let frame = now.get_or_insert_default();
        let idx = frame.slot_count;
        if idx < frame.slots.len() {
            let entry = &mut frame.slots[idx];
            entry.0 = at;
            match item {
                Some((id, count)) => entry.1.set(id, count),
                None => entry.1.clear(),
            }
        } else {
            let drawn = item.map_or_else(Drawn::default, |(id, count)| Drawn {
                item: id.to_owned(),
                count,
            });
            frame.slots.push((at, drawn));
        }
        frame.slot_count = idx + 1;
    }
}

/// The stack on the cursor is being drawn.
pub fn carried(item: &str, count: u32, cursor: [f32; 2]) {
    if let Ok(mut now) = NOW.lock() {
        let frame = now.get_or_insert_default();
        match &mut frame.carried {
            Some(c) => c.set(item, count),
            None => frame.carried = Some(Drawn { item: item.to_owned(), count }),
        }
        frame.cursor = Some(cursor);
    }
}

/// Swap everything drawn since the last call into `out`, reusing both buffers' capacities.
pub fn take_into(out: &mut Frame) {
    out.reset();
    if let Ok(mut now) = NOW.lock() {
        let current = now.get_or_insert_default();
        std::mem::swap(current, out);
    }
}

/// Everything drawn since the last call.
pub fn take() -> Frame {
    let mut out = Frame::default();
    take_into(&mut out);
    out
}
