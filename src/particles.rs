//! Particles in screen space (GUI px), drawn over the open screen.
//!
//! The simulation lives here; the drawing itself happens inside the game's own
//! inventory drawing (see `mixins/draw_particles.rs`), because that is where the
//! item textures and the game's particle sprites can be reached.
use crate::art::Art;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// What a particle looks like.
#[derive(Clone, Copy)]
pub enum Look {
    /// A chip of the item's own texture: the texels at atlas `[u0, v0, u1, v1]`, in a shape.
    Chip([f32; 4], Art),
    /// Pixel art, its frames played over the life.
    Anim(&'static [Art]),
    /// One picture of pixel art, chosen at birth.
    Still(&'static [Art], u8),
    /// A particle sprite of the game, by atlas name; several are frames played over the life.
    Sprite(&'static [&'static str]),
    /// One sprite of several, chosen at birth.
    OneOf(&'static [&'static str], u8),
    /// A plain square.
    Solid,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    pub gravity: f32,
    pub drag: f32,
    pub angle: f32,
    pub spin: f32,
    pub size: f32,
    /// How the size changes over the life: 0 keeps it, 1 grows from nothing and shrinks
    /// back (a sparkle), -1 shrinks to nothing.
    pub pulse: f32,
    pub age: f32,
    pub life: f32,
    pub fade_in: f32,
    pub fade_out: f32,
    pub rgba: [f32; 4],
    pub look: Look,
    /// Over the limit and on its way out.
    pub dying: bool,
}

impl Particle {
    pub fn new(pos: [f32; 2], look: Look, size: f32, life: f32) -> Self {
        Self {
            pos,
            vel: [0.0; 2],
            gravity: 0.0,
            drag: 0.0,
            angle: 0.0,
            spin: 0.0,
            size,
            pulse: 0.0,
            age: 0.0,
            life,
            fade_in: 0.0,
            fade_out: 0.15,
            rgba: [1.0; 4],
            look,
            dying: false,
        }
    }
}

/// The texture of an item, as the game last drew it.
#[derive(Clone)]
struct Texture {
    /// One rectangle per textured face: atlas `[u0, v0, u1, v1]`.
    faces: Vec<[f32; 4]>,
    /// Drawn as a 3D model (a block), not a flat icon.
    block: bool,
}

pub struct World {
    pub particles: Vec<Particle>,
    textures: BTreeMap<String, Texture>,
    seed: u64,
    last: Option<Instant>,
    pub limit: usize,
    pub opacity: f32,
    pub scale: f32,
    pub life_scale: f32,
    /// Over the limit: the new particle is dropped rather than the oldest one.
    pub newest_goes: bool,
    /// Over the limit: the oldest fades out over this many seconds instead of vanishing.
    pub fade_on_limit: f32,
    deferred: bool,
}

impl World {
    const fn new() -> Self {
        Self {
            particles: Vec::new(),
            textures: BTreeMap::new(),
            seed: 0x9E37_79B9_7F4A_7C15,
            last: None,
            limit: 5000,
            opacity: 1.0,
            scale: 1.0,
            life_scale: 1.0,
            newest_goes: false,
            fade_on_limit: 0.0,
            deferred: false,
        }
    }

    /// 0..1, xorshift64*.
    pub fn rand(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.seed = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32) / (1u64 << 24) as f32
    }

    /// -1..1.
    pub fn signed(&mut self) -> f32 {
        self.rand() * 2.0 - 1.0
    }

    pub fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.rand()
    }

    pub fn add(&mut self, mut p: Particle) {
        if self.particles.len() >= self.limit {
            let dying = self.particles.iter().filter(|p| p.dying).count();
            if self.particles.len() - dying >= self.limit {
                if self.newest_goes {
                    return;
                }
                let fade = self.fade_on_limit;
                let crowded = self.particles.len() >= self.limit * 2;
                match self.particles.iter_mut().find(|p| !p.dying) {
                    Some(old) if fade > 0.0 && !crowded => {
                        old.dying = true;
                        old.life = old.life.min(old.age + fade);
                        old.fade_out = fade;
                    }
                    // The oldest goes at once.
                    _ => {
                        self.particles.remove(0);
                    }
                }
            }
        }
        p.life *= self.life_scale;
        p.size *= self.scale;
        self.particles.push(p);
        HAS_PARTICLES.store(true, Ordering::Release);
    }

    /// Whether `item` was seen drawn as a block.
    pub fn block(&self, item: &str) -> bool {
        self.textures.get(item).is_some_and(|t| t.block)
    }

    /// A chip cut from the item's texture in one of `shapes`, or `None` before the game drew it.
    pub fn chip(&mut self, item: &str, shapes: &'static [Art]) -> Option<Look> {
        let block = self.textures.get(item)?.block;
        let n = self.textures.get(item)?.faces.len();
        if n == 0 || shapes.is_empty() {
            return None;
        }
        let shape = shapes[((self.rand() * shapes.len() as f32) as usize).min(shapes.len() - 1)];
        let (cols, rows) = (shape[0].len() as f32, shape.len() as f32);
        let pick = ((self.rand() * n as f32) as usize).min(n - 1);
        let [u0, v0, u1, v1] = self.textures.get(item)?.faces[pick];
        // A face is 16 texels across.
        let (du, dv) = ((u1 - u0) / 16.0, (v1 - v0) / 16.0);
        // A flat icon is mostly see-through at its edges: cut from its middle.
        let (lo, hi) = if block { (0.0, 16.0) } else { (4.0, 12.0) };
        let x = lo + (self.rand() * (hi - lo - cols).max(0.0)).floor();
        let y = lo + (self.rand() * (hi - lo - rows).max(0.0)).floor();
        let rect = [u0 + x * du, v0 + y * dv, u0 + (x + cols) * du, v0 + (y + rows) * dv];
        Some(Look::Chip(rect, shape))
    }

    fn step(&mut self, dt: f32) {
        for p in &mut self.particles {
            p.age += dt;
            p.vel[1] += p.gravity * dt;
            let keep = (-p.drag * dt).exp();
            p.vel = [p.vel[0] * keep, p.vel[1] * keep];
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.angle += p.spin * dt;
        }
        self.particles.retain(|p| p.age < p.life);
    }
}

pub static WORLD: Mutex<World> = Mutex::new(World::new());
static HAS_PARTICLES: AtomicBool = AtomicBool::new(false);
static TEX_GEN: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static KNOWN_CACHE: RefCell<(u64, HashSet<String>)> = RefCell::new((0, HashSet::new()));
}

/// Fast lock-free check whether any particle is currently live.
pub fn has_any() -> bool {
    HAS_PARTICLES.load(Ordering::Acquire)
}

/// Whether the game has drawn this item for us to cut pieces from.
pub fn knows(item: &str) -> bool {
    let cur_gen = TEX_GEN.load(Ordering::Acquire);
    let cached = KNOWN_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.0 != cur_gen {
            cache.0 = cur_gen;
            cache.1.clear();
            false
        } else {
            cache.1.contains(item)
        }
    });
    if cached {
        return true;
    }
    let known = WORLD.lock().is_ok_and(|w| w.textures.contains_key(item));
    if known {
        KNOWN_CACHE.with(|cell| {
            let mut cache = cell.borrow_mut();
            if cache.0 == cur_gen {
                cache.1.insert(item.to_owned());
            }
        });
    }
    known
}

/// The vertices the game just drew for `item` (six per quad: position, texture),
/// from which its texture's faces are learnt, and whether it is a block.
pub fn learn(item: &str, quads: &[([f32; 2], [f32; 2])]) {
    let known = WORLD.lock().is_ok_and(|w| w.textures.contains_key(item));
    if known || quads.len() < 6 {
        return;
    }
    let mut faces = Vec::new();
    let mut block = false;
    for q in quads.chunks_exact(6) {
        // Glint passes use texture coordinates of 2 and up.
        if q.iter().any(|(_, uv)| uv[0] >= 2.0) {
            continue;
        }
        let (mut u0, mut v0, mut u1, mut v1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (_, uv) in q {
            u0 = u0.min(uv[0]);
            v0 = v0.min(uv[1]);
            u1 = u1.max(uv[0]);
            v1 = v1.max(uv[1]);
        }
        if u1 - u0 <= 0.0 || v1 - v0 <= 0.0 {
            continue;
        }
        // A flat icon's quads are upright rectangles; a block's faces are slanted.
        // An upright rectangle has two distinct x and two distinct y among its corners.
        let distinct = |axis: usize| {
            let mut seen: Vec<f32> = Vec::new();
            for (p, _) in q {
                if !seen.iter().any(|s| (s - p[axis]).abs() < 0.05) {
                    seen.push(p[axis]);
                }
            }
            seen.len()
        };
        if distinct(0) > 2 || distinct(1) > 2 {
            block = true;
        }
        let face = [u0, v0, u1, v1];
        if !faces.iter().any(|f: &[f32; 4]| f.iter().zip(face.iter()).all(|(x, y)| (x - y).abs() < 1e-6)) {
            faces.push(face);
        }
    }
    if faces.is_empty() {
        return;
    }
    // Faces of a block cover its whole texture; a flat icon's single quad does too,
    // but large models (many small quads) are better served by their largest quads.
    faces.sort_by(|a, b| ((b[2] - b[0]) * (b[3] - b[1])).total_cmp(&((a[2] - a[0]) * (a[3] - a[1]))));
    faces.truncate(3);
    if let Ok(mut w) = WORLD.lock() {
        if w.textures.len() > 2048 {
            w.textures.clear();
            TEX_GEN.fetch_add(1, Ordering::AcqRel);
        }
        w.textures.insert(item.to_owned(), Texture { faces, block });
    }
    let cur_gen = TEX_GEN.load(Ordering::Acquire);
    KNOWN_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.0 != cur_gen {
            cache.0 = cur_gen;
            cache.1.clear();
        }
        cache.1.insert(item.to_owned());
    });
}

/// Whether the game draws `item` as a block (a 3D model).
pub fn is_block(item: &str) -> bool {
    WORLD.lock().is_ok_and(|w| w.textures.get(item).is_some_and(|t| t.block))
}

pub fn clear() {
    if !HAS_PARTICLES.load(Ordering::Acquire) {
        return;
    }
    if let Ok(mut w) = WORLD.lock() {
        w.particles.clear();
        HAS_PARTICLES.store(false, Ordering::Release);
    }
}

/// The carried stack is about to be drawn: draw the particles after it instead.
pub fn defer() {
    if let Ok(mut w) = WORLD.lock() {
        w.deferred = true;
    }
}

/// Whether drawing was deferred to after the carried stack (and resets it).
pub fn take_deferred() -> bool {
    WORLD.lock().is_ok_and(|mut w| std::mem::replace(&mut w.deferred, false))
}

/// How one particle's quad is textured.
pub enum Uv {
    Rect([f32; 4]),
    Sprite(&'static str),
    White,
}

/// Steps the particles to now and hands out one quad per particle:
/// corners, texture and colour as `0xAABBGGRR`.
pub fn draw(mut quad: impl FnMut([[f32; 2]; 4], Uv, u32)) {
    if !HAS_PARTICLES.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut w) = WORLD.lock() else { return };
    let now = Instant::now();
    let dt = w.last.map_or(0.0, |t| (now - t).as_secs_f32());
    w.last = Some(now);
    if dt > 0.25 {
        // The screen was closed in between.
        w.particles.clear();
    }
    w.step(dt.min(0.1));
    if w.particles.is_empty() {
        HAS_PARTICLES.store(false, Ordering::Release);
        return;
    }
    let opacity = w.opacity;
    for p in &w.particles {
        let t = (p.age / p.life).clamp(0.0, 1.0);
        let mut alpha = p.rgba[3] * opacity;
        if p.fade_in > 0.0 {
            alpha *= (p.age / p.fade_in).min(1.0);
        }
        if p.fade_out > 0.0 {
            alpha *= ((p.life - p.age) / p.fade_out).min(1.0);
        }
        if alpha <= 0.003 {
            continue;
        }
        let size = p.size
            * if p.pulse > 0.0 {
                (t * std::f32::consts::PI).sin()
            } else if p.pulse < 0.0 {
                1.0 - t
            } else {
                1.0
            };
        let (sin, cos) = p.angle.sin_cos();
        let at = |dx: f32, dy: f32| [p.pos[0] + dx * cos - dy * sin, p.pos[1] + dx * sin + dy * cos];
        let color = |shade: char| {
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
            let mix = |v: f32| match shade {
                '+' => v + (1.0 - v) * 0.65,
                '-' => v * 0.7,
                _ => v,
            };
            (byte(alpha) << 24) | (byte(mix(p.rgba[2])) << 16) | (byte(mix(p.rgba[1])) << 8) | byte(mix(p.rgba[0]))
        };
        // Pixel art: one quad per run of equal pixels in a row.
        let art = match p.look {
            Look::Chip(_, shape) => Some(shape),
            Look::Anim(frames) => Some(frames[((t * frames.len() as f32) as usize).min(frames.len() - 1)]),
            Look::Still(frames, i) => Some(frames[i as usize % frames.len()]),
            _ => None,
        };
        if let Some(rows) = art {
            let (cols, lines) = (rows[0].len() as f32, rows.len() as f32);
            let (left, top) = (-cols * size * 0.5, -lines * size * 0.5);
            for (j, row) in rows.iter().enumerate() {
                let mut run: Option<(usize, char)> = None;
                for (i, c) in row.chars().chain(std::iter::once('.')).enumerate() {
                    // A chip is textured pixel by pixel, so its pixels are not merged.
                    if let Some((from, shade)) = run {
                        if c != shade || matches!(p.look, Look::Chip(..)) {
                            let (x0, x1) = (left + from as f32 * size, left + i as f32 * size);
                            let (y0, y1) = (top + j as f32 * size, top + (j + 1) as f32 * size);
                            let corners = [at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
                            let uv = match p.look {
                                Look::Chip([u0, v0, u1, v1], _) => {
                                    // The middle of this pixel's texel.
                                    let u = u0 + (u1 - u0) * (from as f32 + 0.5) / cols;
                                    let v = v0 + (v1 - v0) * (j as f32 + 0.5) / lines;
                                    Uv::Rect([u, v, u, v])
                                }
                                _ => Uv::White,
                            };
                            quad(corners, uv, color(shade));
                            run = None;
                        }
                    }
                    if c != '.' && run.is_none() {
                        run = Some((i, c));
                    }
                }
            }
            continue;
        }
        let h = size * 0.5;
        let uv = match p.look {
            Look::Sprite(frames) => {
                let i = ((t * frames.len() as f32) as usize).min(frames.len() - 1);
                Uv::Sprite(frames[i])
            }
            Look::OneOf(frames, i) => Uv::Sprite(frames[i as usize % frames.len()]),
            _ => Uv::White,
        };
        quad([at(-h, -h), at(h, -h), at(h, h), at(-h, h)], uv, color('#'));
    }
}
