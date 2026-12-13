//! The mod's own settings screen: tabs, sections, a row per setting with its value on the
//! right and a reset button, the hovered row explained at the side; and the little button
//! that opens it from the inventory. Colours follow the launcher's night theme.
use crate::items;
use crate::settings::{self, ID, Kind, Setting};
use mod_api::{ClientHost, DrawContext};
use std::sync::Mutex;
use std::time::Instant;

mod colour {
    pub const SHADE: u32 = 0xB00B_1028;
    pub const PANEL: u32 = 0xF012_1A36;
    pub const ROW: u32 = 0xE01A_2448;
    pub const HOVER: u32 = 0xFF2C_3A66;
    pub const EDGE: u32 = 0x40B8_E08A;
    pub const ACCENT: u32 = 0xFF5F_AE3C;
    pub const ACCENT_HI: u32 = 0xFF9F_DC6E;
    pub const TEXT: u32 = 0xFFF1_F6EA;
    pub const MUTED: u32 = 0xFFA8_B4A0;
    pub const OFF: u32 = 0xFFFF_9A8A;
    pub const ON_ACCENT: u32 = 0xFF0C_1A06;
}

const ROW: f32 = 16.0;
const RESET: f32 = 16.0;
/// The tab of the item list, after the tabs of the settings.
const ITEMS_TAB: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Tab(usize),
    Row(&'static str),
    Reset(&'static str),
    Remove(usize),
    ResetAll,
    Done,
}

struct Screen {
    tab: usize,
    scroll: f32,
    scroll_target: f32,
    last_frame: Option<Instant>,
    /// What is where, from the last drawing: `[x, y, width, height]`.
    hits: Vec<([f32; 4], Hit)>,
    /// The slider being dragged, and its bar's `[x, width]`.
    drag: Option<(&'static str, f32, f32)>,
    /// Done was pressed: the next tick closes the screen.
    closing: bool,
    /// Opened from the inventory, which comes back when this closes.
    from_inventory: bool,
    /// Asked to open: ticks left to try.
    opening: u8,
    shown: bool,
}

static SCREEN: Mutex<Screen> = Mutex::new(Screen {
    tab: 0,
    scroll: 0.0,
    scroll_target: 0.0,
    last_frame: None,
    hits: Vec::new(),
    drag: None,
    closing: false,
    from_inventory: false,
    opening: 0,
    shown: false,
});

fn inside([x, y, w, h]: [f32; 4], [px, py]: [f32; 2]) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

fn tr(host: &dyn ClientHost, key: &str) -> String {
    host.translate(key).unwrap_or_else(|| key.rsplit('.').next().unwrap_or(key).to_owned())
}

/// `text` broken into lines no wider than `width`.
fn wrap(draw: &dyn DrawContext, text: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let longer = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if draw.text_width(&longer) > width && !line.is_empty() {
            lines.push(std::mem::replace(&mut line, word.to_owned()));
        } else {
            line = longer;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Asks for the screen; it opens at the next tick.
pub fn open(from_inventory: bool) {
    if let Ok(mut s) = SCREEN.lock() {
        s.opening = 5;
        s.from_inventory = from_inventory;
        s.closing = false;
        s.drag = None;
    }
}

/// Once a tick: opening, closing, and going back to the inventory.
pub fn tick(host: &mut dyn ClientHost) {
    let Ok(mut s) = SCREEN.lock() else { return };
    let ours = host.mod_screen() == Some(ID);
    if s.opening > 0 {
        s.opening -= 1;
        if !ours {
            host.close_screen();
        }
        if ours || host.mod_screen_open(ID) {
            s.opening = 0;
            s.shown = true;
        }
        return;
    }
    if s.closing {
        s.closing = false;
        host.mod_screen_close(ID);
        return;
    }
    if s.shown && !ours {
        s.shown = false;
        s.drag = None;
        s.last_frame = None;
        s.scroll = s.scroll_target;
        if std::mem::take(&mut s.from_inventory) {
            host.open_inventory();
        }
    }
}

/// The button beside the inventory panel `rect`.
pub fn button_at(rect: [f32; 4]) -> [f32; 4] {
    [(rect[0] - 20.0).max(2.0), rect[1] + 4.0, 16.0, 16.0]
}

pub fn draw_button(host: &dyn ClientHost, draw: &mut dyn DrawContext, rect: [f32; 4], mouse: [f32; 2]) {
    let at = button_at(rect);
    let [x, y, w, h] = at;
    let over = inside(at, mouse);
    draw.fill(at, if over { colour::ACCENT } else { colour::PANEL });
    draw.fill([x, y, w, 1.0], colour::ACCENT_HI);
    draw.fill([x, y + h - 1.0, w, 1.0], colour::ACCENT);
    // Three sliders.
    for (i, knob) in [9.0, 4.0, 7.0].into_iter().enumerate() {
        let line = y + 4.0 + 4.0 * i as f32;
        draw.fill([x + 3.0, line, w - 6.0, 1.0], colour::TEXT);
        draw.fill([x + knob, line - 1.0, 3.0, 3.0], if over { colour::TEXT } else { colour::ACCENT_HI });
    }
    if over {
        let text = tr(host, "inventory_dynamics.screen.open");
        let width = draw.text_width(&text) + 8.0;
        let tip = [(mouse[0] - width - 6.0).max(2.0), mouse[1] - 6.0, width, 14.0];
        draw.fill(tip, colour::PANEL);
        draw.text(&text, [tip[0] + 4.0, tip[1] + 3.0], colour::TEXT, true);
    }
}

/// An arrow going round, drawn in the middle of `at`.
fn reset_icon(draw: &mut dyn DrawContext, [x, y, w, h]: [f32; 4], ink: u32) {
    let [x, y] = [(x + (w - 7.0) / 2.0).floor(), (y + (h - 7.0) / 2.0).floor()];
    for [dx, dy, w, h] in [
        [2.0, 1.0, 4.0, 1.0], [6.0, 2.0, 1.0, 4.0], [2.0, 6.0, 4.0, 1.0], [1.0, 4.0, 1.0, 2.0],
        [0.0, 1.0, 1.0, 1.0], [1.0, 0.0, 1.0, 3.0], [2.0, 0.0, 1.0, 1.0], [2.0, 2.0, 1.0, 1.0],
    ] {
        draw.fill([x + dx, y + dy, w, h], ink);
    }
}

/// A line of text of a row or a heading.
enum Line {
    Section(&'static str),
    Setting(&'static Setting),
    Note(&'static str),
    Item(usize, String),
}

fn lines(host: &dyn ClientHost, tab: usize) -> Vec<Line> {
    let mut out = Vec::new();
    if tab == ITEMS_TAB {
        if let Some(mode) = settings::find("list_mode") {
            out.push(Line::Setting(mode));
        }
        out.push(Line::Note("inventory_dynamics.screen.items_hint"));
        let list = items::all(host);
        if list.is_empty() {
            out.push(Line::Note("inventory_dynamics.screen.items_empty"));
        }
        out.extend(list.into_iter().enumerate().map(|(i, item)| Line::Item(i, item)));
        return out;
    }
    let mut section = "";
    for setting in settings::ALL.iter().filter(|s| s.tab == tab && s.section != "items") {
        if setting.section != section {
            section = setting.section;
            out.push(Line::Section(section));
        }
        out.push(Line::Setting(setting));
    }
    out
}

/// Whether a setting does nothing now because its section's switch is off.
fn dimmed(host: &dyn ClientHost, setting: &Setting) -> bool {
    let switch = match setting.section {
        "cursor" => "cursor_fragments",
        "hovered" => "hover_fragments",
        "slots" => "idle_fragments",
        "actions" => "slot_fragments",
        "swing" => "swing",
        _ => return false,
    };
    setting.key != switch && settings::find(switch).is_some_and(|s| settings::get(host, s) < 0.5)
}

fn button(draw: &mut dyn DrawContext, at: [f32; 4], label: &str, mouse: [f32; 2], filled: bool) {
    let over = inside(at, mouse);
    let fill = match (filled, over) {
        (true, true) => colour::ACCENT_HI,
        (true, false) => colour::ACCENT,
        (false, true) => colour::HOVER,
        (false, false) => colour::ROW,
    };
    draw.fill(at, fill);
    let [x, y, w, h] = at;
    let width = draw.text_width(label);
    let ink = if filled { colour::ON_ACCENT } else { colour::TEXT };
    draw.text(label, [(x + (w - width) / 2.0).floor(), y + (h - 8.0) / 2.0], ink, !filled);
}

pub fn render(host: &dyn ClientHost, draw: &mut dyn DrawContext, mouse: [f32; 2]) {
    let Ok(mut s) = SCREEN.lock() else { return };
    let [width, height] = draw.size();
    s.hits.clear();
    draw.fill([0.0, 0.0, width, height], colour::SHADE);

    let left = (width * 0.03).floor().max(6.0);
    let list_w = (width * 0.62).floor() - left;
    let side_x = left + list_w + 8.0;
    let side_w = width - side_x - left;

    // Title and tabs.
    draw.text("Inventory Dynamics", [left, 8.0], colour::ACCENT_HI, true);
    let names = ["general", "spawn", "physics", "items"];
    let mut x = left;
    let tab_w = ((width - 2.0 * left - 6.0) / names.len() as f32).floor().min(120.0);
    for (i, name) in names.iter().enumerate() {
        let at = [x, 20.0, tab_w, 16.0];
        button(draw, at, &tr(host, &format!("{ID}.tab.{name}")), mouse, s.tab == i);
        s.hits.push((at, Hit::Tab(i)));
        x += tab_w + 2.0;
    }
    draw.fill([left, 37.0, width - 2.0 * left, 1.0], colour::EDGE);

    // The rows, smoothly scrolled in GUI pixels and clipped to the viewport.
    let (top, bottom) = (42.0, height - 8.0);
    let view_h = (bottom - top).max(0.0);
    let all = lines(host, s.tab);
    let content_h = all.len() as f32 * ROW;
    let max_scroll = (content_h - view_h).max(0.0);
    s.scroll_target = s.scroll_target.clamp(0.0, max_scroll);
    let now = Instant::now();
    let dt = s
        .last_frame
        .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32())
        .clamp(0.0, 0.1);
    s.last_frame = Some(now);
    let diff = s.scroll_target - s.scroll;
    if diff.abs() <= 0.25 {
        s.scroll = s.scroll_target;
    } else if dt > 0.0 {
        let factor = 1.0 - 0.5_f32.powf(dt * 20.0);
        s.scroll = (s.scroll + diff * factor).clamp(0.0, max_scroll);
    } else {
        s.scroll = s.scroll.clamp(0.0, max_scroll);
    }

    let in_list = inside([left, top, list_w, view_h], mouse);
    let list_mouse = if in_list { mouse } else { [-10_000.0, -10_000.0] };
    let mut hovered: Option<(String, String)> = None;
    let clipped = draw.push_clip([left, top, list_w, view_h]).is_ok();
    for (idx, line) in all.into_iter().enumerate() {
        let y = top + idx as f32 * ROW - s.scroll;
        if y + ROW <= top || y >= bottom {
            continue;
        }
        let row = [left, y, list_w, ROW - 2.0];
        let clip_hit = |[hx, hy, hw, hh]: [f32; 4]| -> Option<[f32; 4]> {
            let y0 = hy.max(top);
            let y1 = (hy + hh).min(bottom);
            (y1 > y0).then_some([hx, y0, hw, y1 - y0])
        };
        match line {
            Line::Section(name) => {
                let text = tr(host, &format!("{ID}.section.{name}"));
                let w = draw.text_width(&text);
                let mid = (left + (list_w - w) / 2.0).floor();
                draw.fill([left, y + 7.0, mid - left - 6.0, 1.0], colour::EDGE);
                draw.fill([mid + w + 6.0, y + 7.0, left + list_w - (mid + w + 6.0), 1.0], colour::EDGE);
                draw.text(&text, [mid, y + 3.0], colour::ACCENT_HI, true);
            }
            Line::Note(key) => {
                draw.text(&tr(host, key), [left + 2.0, y + 3.0], colour::MUTED, true);
            }
            Line::Item(index, item) => {
                draw.fill(row, colour::ROW);
                draw.text(&item, [left + 5.0, y + 3.0], colour::TEXT, true);
                let at = [left + list_w - RESET, y, RESET, ROW - 2.0];
                button(draw, at, "x", list_mouse, false);
                if let Some(hit) = clip_hit(at) {
                    s.hits.push((hit, Hit::Remove(index)));
                }
            }
            Line::Setting(setting) => {
                let value = settings::get(host, setting);
                let dim = dimmed(host, setting);
                let main = [left, y, list_w - RESET - 2.0, ROW - 2.0];
                let over = inside(row, list_mouse);
                draw.fill(main, if inside(main, list_mouse) { colour::HOVER } else { colour::ROW });
                let (shown, ink) = match setting.kind {
                    Kind::Toggle(_) if value > 0.5 => {
                        (tr(host, &format!("{ID}.value.on")), colour::ACCENT_HI)
                    }
                    Kind::Toggle(_) => (tr(host, &format!("{ID}.value.off")), colour::OFF),
                    Kind::Choice(options, _) => {
                        let name = options[(value as usize).min(options.len() - 1)];
                        (tr(host, &format!("{ID}.choice.{}.{name}", setting.key)), colour::TEXT)
                    }
                    Kind::Range(min, max, step, _) => {
                        // The bar under the row shows where in its range the value is.
                        let part = ((value - min) / (max - min)).clamp(0.0, 1.0);
                        draw.fill([main[0], y + ROW - 4.0, (main[2] * part).floor(), 2.0], colour::ACCENT);
                        let places = if step >= 1.0 { 0 } else { 2 };
                        (format!("{value:.places$}"), colour::TEXT)
                    }
                };
                let label = tr(host, &format!("{ID}.setting.{}", setting.key));
                let label_ink = if dim { colour::MUTED } else { colour::TEXT };
                draw.text(&label, [left + 5.0, y + 3.0], label_ink, true);
                let w = draw.text_width(&shown);
                let ink = if dim { colour::MUTED } else { ink };
                draw.text(&shown, [main[0] + main[2] - w - 5.0, y + 3.0], ink, true);
                let at = [left + list_w - RESET, y, RESET, ROW - 2.0];
                let changed = (value - settings::default_of(setting)).abs() > 0.001;
                button(draw, at, "", list_mouse, false);
                reset_icon(draw, at, if changed { colour::ACCENT_HI } else { colour::MUTED });
                if let Some(hit) = clip_hit(main) {
                    s.hits.push((hit, Hit::Row(setting.key)));
                }
                if let Some(hit) = clip_hit(at) {
                    s.hits.push((hit, Hit::Reset(setting.key)));
                }
                if over {
                    hovered = Some((
                        label,
                        tr(host, &format!("{ID}.setting.{}.tooltip", setting.key)),
                    ));
                }
            }
        }
    }
    if clipped {
        let _ = draw.pop_clip();
    }
    if max_scroll > 0.0 {
        let track = view_h;
        let thumb = (track * view_h / content_h).max(12.0);
        let at = top + (track - thumb) * s.scroll / max_scroll;
        draw.fill([left + list_w + 2.0, top, 2.0, track], colour::ROW);
        draw.fill([left + list_w + 2.0, at, 2.0, thumb], colour::ACCENT);
    }

    // The side panel: what the hovered row does, and the buttons.
    draw.fill([side_x, top, side_w, height - top - 8.0], colour::PANEL);
    if let Some((label, text)) = hovered {
        let mut y = top + 6.0;
        for line in wrap(draw, &label, side_w - 12.0) {
            draw.text(&line, [side_x + 6.0, y], colour::ACCENT_HI, true);
            y += 10.0;
        }
        y += 4.0;
        for line in wrap(draw, &text, side_w - 12.0) {
            draw.text(&line, [side_x + 6.0, y], colour::MUTED, true);
            y += 10.0;
        }
    }
    let reset = [side_x + 6.0, height - 52.0, side_w - 12.0, 18.0];
    let done = [side_x + 6.0, height - 30.0, side_w - 12.0, 18.0];
    button(draw, reset, &tr(host, &format!("{ID}.screen.reset")), mouse, false);
    button(draw, done, &tr(host, &format!("{ID}.screen.done")), mouse, true);
    s.hits.push((reset, Hit::ResetAll));
    s.hits.push((done, Hit::Done));
}

/// Puts the dragged slider's value where the pointer is.
fn slide(host: &dyn ClientHost, key: &str, x: f32, w: f32, mouse: [f32; 2]) {
    let Some(setting) = settings::find(key) else { return };
    let Kind::Range(min, max, _, _) = setting.kind else { return };
    let part = ((mouse[0] - x) / w).clamp(0.0, 1.0);
    settings::set(host, setting, min + (max - min) * part);
}

/// A mouse press on the screen; `back` for the right button.
pub fn press(host: &dyn ClientHost, mouse: [f32; 2], back: bool) {
    let Ok(mut s) = SCREEN.lock() else { return };
    let Some((rect, hit)) = s.hits.iter().copied().find(|(r, _)| inside(*r, mouse)) else { return };
    match hit {
        Hit::Tab(tab) => {
            s.tab = tab;
            s.scroll = 0.0;
            s.scroll_target = 0.0;
        }
        Hit::Row(key) => {
            let Some(setting) = settings::find(key) else { return };
            let value = settings::get(host, setting);
            match setting.kind {
                Kind::Toggle(_) => settings::set(host, setting, 1.0 - value),
                Kind::Choice(options, _) => {
                    let n = options.len();
                    let next = (value as usize + if back { n - 1 } else { 1 }) % n;
                    settings::set(host, setting, next as f32);
                }
                Kind::Range(..) => {
                    s.drag = Some((key, rect[0], rect[2]));
                    slide(host, key, rect[0], rect[2], mouse);
                }
            }
        }
        Hit::Reset(key) => {
            if let Some(setting) = settings::find(key) {
                settings::set(host, setting, settings::default_of(setting));
            }
        }
        Hit::Remove(index) => {
            if let Some(item) = items::all(host).get(index) {
                items::toggle(host, item);
            }
        }
        Hit::ResetAll => {
            for setting in settings::ALL {
                settings::set(host, setting, settings::default_of(setting));
            }
        }
        Hit::Done => s.closing = true,
    }
}

pub fn drag(host: &dyn ClientHost, mouse: [f32; 2]) {
    let Ok(s) = SCREEN.lock() else { return };
    if let Some((key, x, w)) = s.drag {
        slide(host, key, x, w, mouse);
    }
}

pub fn release() {
    if let Ok(mut s) = SCREEN.lock() {
        s.drag = None;
    }
}

pub fn scroll(amount: f32) {
    if amount.abs() <= f32::EPSILON {
        return;
    }
    if let Ok(mut s) = SCREEN.lock() {
        s.scroll_target = (s.scroll_target - amount.signum() * ROW * 2.0).max(0.0);
    }
}
