//! Which particles each kind of item sheds, and how they move.
//!
//! Items are sorted into families by their id. Most items shed pieces of their
//! own texture; liquids drip, metals and gems glint, cooked food steams, powders
//! dust, fire flickers, and so on. Every number here was tuned by eye against
//! recordings of the behaviour this mod recreates.
use crate::art;
use crate::particles::{Look, Particle, World};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq)]
pub enum Effect {
    /// Pieces of the item's texture.
    Pieces,
    /// Fine falling grains (sand, gravel, powder blocks).
    Grains,
    /// Grey steam puffs (cooked and baked food).
    Steam,
    /// Drops of a liquid of this colour.
    Drip([f32; 3]),
    /// Little star sparkles of this colour.
    Glint([f32; 3]),
    /// Fine dust of this colour.
    Dust([f32; 3]),
    /// A flame at the top: the sprite's name.
    Flame(&'static [&'static str]),
    /// Lava: flames, popping embers and soot.
    Lava,
    /// Purple ender motes.
    Ender,
    /// The totem's green and yellow glitter.
    Totem,
    /// Music notes.
    Notes,
    /// Sculk souls.
    Sculk,
    /// Enchanting glyphs.
    Glyphs,
    /// Smoke and sparks of a fuse.
    Fuse,
    /// A firefly.
    Firefly,
    /// Bits of leaf.
    Leaves,
    /// Snowflakes.
    Snow,
    /// Souls, as over soul sand: shed when the stack is moved.
    Souls,
}

const GLITTER: &[&str] = &[
    "particle/glitter_0", "particle/glitter_1", "particle/glitter_2", "particle/glitter_3",
    "particle/glitter_4", "particle/glitter_5", "particle/glitter_6", "particle/glitter_7",
];
const SOULS: &[&str] = &[
    "particle/sculk_soul_0", "particle/sculk_soul_1", "particle/sculk_soul_2", "particle/sculk_soul_3",
    "particle/sculk_soul_4", "particle/sculk_soul_5", "particle/sculk_soul_6", "particle/sculk_soul_7",
    "particle/sculk_soul_8", "particle/sculk_soul_9", "particle/sculk_soul_10",
];
const GLYPHS: &[&str] = &[
    "particle/sga_a", "particle/sga_b", "particle/sga_c", "particle/sga_d", "particle/sga_e",
    "particle/sga_f", "particle/sga_g", "particle/sga_h", "particle/sga_i", "particle/sga_j",
    "particle/sga_k", "particle/sga_l", "particle/sga_m", "particle/sga_n", "particle/sga_o",
    "particle/sga_p", "particle/sga_q", "particle/sga_r", "particle/sga_s", "particle/sga_t",
    "particle/sga_u", "particle/sga_v", "particle/sga_w", "particle/sga_x", "particle/sga_y",
    "particle/sga_z",
];
const SPARKS: &[&str] = &[
    "particle/spark_7", "particle/spark_6", "particle/spark_5", "particle/spark_4",
    "particle/spark_3", "particle/spark_2", "particle/spark_1", "particle/spark_0",
];
const SOUL: &[&str] = &[
    "particle/soul_0", "particle/soul_1", "particle/soul_2", "particle/soul_3", "particle/soul_4", "particle/soul_5",
    "particle/soul_6", "particle/soul_7", "particle/soul_8", "particle/soul_9", "particle/soul_10",
];
const FLAME: &[&str] = &["particle/flame"];
const SOUL_FLAME: &[&str] = &["particle/soul_fire_flame"];
const COPPER_FLAME: &[&str] = &["particle/copper_fire_flame"];
const NOTE: &[&str] = &["particle/note"];
const LAVA: &[&str] = &["particle/lava"];
const FIREFLY: &[&str] = &["particle/firefly"];
const DROP: &[&str] = &["particle/drip_fall"];

fn rgb(hex: u32) -> [f32; 3] {
    [((hex >> 16) & 0xFF) as f32 / 255.0, ((hex >> 8) & 0xFF) as f32 / 255.0, (hex & 0xFF) as f32 / 255.0]
}

/// Things that shed no pieces of themselves.
fn plain(name: &str) -> bool {
    name.starts_with("chainmail")
        || ["clock", "compass", "shears", "flint_and_steel", "mace", "shield", "brush"].iter().any(|k| name.contains(k))
}

/// The particles an item sheds, from its id.
pub fn effects(item: &str) -> Vec<Effect> {
    let name = item.rsplit(':').next().unwrap_or(item);
    let has = |s: &str| name.contains(s);
    let mut out = Vec::new();

    // Liquids.
    let drip = if has("lava") && !has("lava_bucket") {
        None
    } else if has("water") || has("_bucket") && !has("milk") && !has("lava") && !has("powder_snow") {
        Some(0x3F76E4)
    } else if has("milk") {
        Some(0xF2F2F2)
    } else if has("honey") {
        Some(0xF0A01C)
    } else if has("lava") {
        Some(0xF06010)
    } else if has("mushroom_stew") || has("rabbit_stew") {
        Some(0xB0835A)
    } else if has("beetroot_soup") {
        Some(0x9E1C24)
    } else if has("suspicious_stew") {
        Some(0x8A6A4A)
    } else if has("magma_cream") {
        Some(0xF0802A)
    } else if has("ghast_tear") {
        Some(0xC8E8F0)
    } else if has("crying_obsidian") {
        Some(0x8A2BE0)
    } else if name == "potion" || has("splash_potion") || has("lingering_potion") {
        Some(0x3F76E4)
    } else if name == "melon_slice" || name == "glistering_melon_slice" {
        Some(0xD8342C)
    } else {
        None
    };
    if let Some(c) = drip {
        out.push(Effect::Drip(rgb(c)));
    }
    if has("lava") {
        out.push(Effect::Lava);
    }

    // Shine.
    let glint = [
        ("shears", 0xFFFFFF),
        ("flint_and_steel", 0xFFFFFF),
        ("mace", 0xFFFFFF),
        ("shield", 0xFFFFFF),
        ("clock", 0xFFF06A),
        ("compass", 0xFFFFFF),
        ("netherite", 0x9A8A8F),
        ("diamond", 0x7FF5E8),
        ("emerald", 0x6CF29A),
        ("gold", 0xFFF06A),
        ("copper", 0xF0A07A),
        ("iron", 0xFFFFFF),
        ("amethyst", 0xD9A6FF),
        ("quartz", 0xFFFFFF),
        ("lapis", 0x6A8CFF),
        ("prismarine", 0x9FF0E0),
        ("obsidian", 0xB07CFF),
        ("ice", 0xCFE8FF),
        ("glass", 0xE6F7FF),
        ("resin", 0xFFB36A),
        ("echo_shard", 0x4AD0D0),
    ]
    .into_iter()
    .find(|(k, _)| has(k) && !(*k == "gold" && has("golden_carrot") && false));
    if let Some((_, c)) = glint {
        out.push(Effect::Glint(rgb(c)));
    }

    // Fire.
    if has("soul_torch") || has("soul_lantern") || has("soul_campfire") {
        out.push(Effect::Flame(SOUL_FLAME));
    } else if has("copper_torch") || has("copper_lantern") {
        out.push(Effect::Flame(COPPER_FLAME));
    } else if name == "torch" || name == "lantern" || name == "campfire" || has("fire_charge") || has("blaze_rod") {
        out.push(Effect::Flame(FLAME));
    }
    if has("torchflower") {
        out.push(Effect::Flame(FLAME));
    }

    // Powders.
    let dust = [
        ("gunpowder", 0x5A5A5A),
        ("sugar", 0xF4F4F4),
        ("glowstone_dust", 0xFFD34A),
        ("blaze_powder", 0xFFA02A),
        ("redstone", 0xD01010),
        ("bone_meal", 0xEDEDE0),
        ("white_dye", 0xF0F0F0),
        ("light_gray_dye", 0x9D9D97),
        ("gray_dye", 0x474F52),
        ("black_dye", 0x1D1D21),
        ("brown_dye", 0x835432),
        ("red_dye", 0xB02E26),
        ("orange_dye", 0xF9801D),
        ("yellow_dye", 0xFED83D),
        ("lime_dye", 0x80C71F),
        ("green_dye", 0x5E7C16),
        ("cyan_dye", 0x169C9C),
        ("light_blue_dye", 0x3AB3DA),
        ("blue_dye", 0x3C44AA),
        ("purple_dye", 0x8932B8),
        ("magenta_dye", 0xC74EBD),
        ("pink_dye", 0xF38BAA),
        ("cocoa_beans", 0x835432),
        ("ink_sac", 0x1D1D21),
    ]
    .into_iter()
    .find(|(k, _)| has(k));
    if let Some((_, c)) = dust {
        out.push(Effect::Dust(rgb(c)));
    }

    if has("ender_pearl") || has("ender_eye") || has("end_crystal") || has("chorus") || has("dragon") {
        out.push(Effect::Ender);
    }
    if has("nether_star") {
        out.push(Effect::Souls);
    }
    if has("totem") {
        out.push(Effect::Totem);
    }
    if has("note_block") || has("jukebox") || has("music_disc") {
        out.push(Effect::Notes);
    }
    if has("sculk") {
        out.push(Effect::Sculk);
    }
    if has("enchanting_table") || has("enchanted_book") || name == "bookshelf" || has("chiseled_bookshelf") {
        out.push(Effect::Glyphs);
    }
    if name == "tnt" || has("tnt_minecart") {
        out.push(Effect::Fuse);
    }
    if has("firefly") {
        out.push(Effect::Firefly);
    }
    let cooked = has("cooked_") || name == "bread" || name == "baked_potato" || name == "pumpkin_pie"
        || has("_stew") || has("_soup");
    if cooked {
        out.push(Effect::Steam);
    }

    // What falls off everything else.
    let grains = (name.ends_with("sand") && !has("sandstone")) || name == "gravel" || has("concrete_powder")
        || name == "suspicious_gravel" || name == "suspicious_sand";
    if grains {
        out.push(Effect::Grains);
    } else if has("snow") && !has("snow_golem") {
        out.push(Effect::Snow);
    } else if has("leaves") || has("sapling") || has("_propagule") {
        out.push(Effect::Leaves);
    } else if (out.is_empty() || cooked || name == "bread") && !plain(name) {
        out.push(Effect::Pieces);
    }
    out
}

/// What makes particles.
#[derive(Clone, Copy, PartialEq)]
pub enum Cause {
    /// The stack hangs on the cursor (once per frame, `dt` seconds).
    Hold,
    /// The cursor moved this far with the stack (GUI px).
    Travel(f32),
    /// The stack landed in a slot.
    Put,
    /// The stack left a slot.
    Take,
}

/// Spawns `effect`'s particles for `cause`, for a stack whose middle is at `at`.
/// `timer` is the effect's own running clock while held; `amount` scales counts.
pub fn spawn(w: &mut World, item: &str, effect: Effect, cause: Cause, at: [f32; 2], timer: &mut f32, dt: f32, amount: f32) {
    // How many of this effect: per second held, per px travelled, per put or take.
    let (per_second, per_px, burst) = match effect {
        // Blocks crumble more than flat items, and moving shakes little off either.
        Effect::Pieces if w.block(item) => (2.6, 1.0 / 30.0, 1.0),
        Effect::Pieces => (0.6, 1.0 / 90.0, 1.0),
        Effect::Grains => (8.0, 1.0 / 3.5, 8.0),
        Effect::Steam => (1.6, 1.0 / 28.0, 4.0),
        Effect::Drip(_) => (0.4, 1.0 / 50.0, 1.0),
        Effect::Glint(_) => (4.0, 1.0 / 50.0, 3.0),
        Effect::Dust(_) if item.contains("redstone") => (4.5, 1.0 / 16.0, 2.0),
        Effect::Dust(_) => (10.0, 1.0 / 6.0, 8.0),
        Effect::Flame(_) => (1.3, 0.0, 1.0),
        Effect::Lava => (0.8, 1.0 / 40.0, 4.0),
        Effect::Ender => (10.0, 1.0 / 9.0, 5.0),
        Effect::Totem => (1.1, 1.0 / 17.0, 5.0),
        Effect::Notes => (2.6, 0.0, 0.0),
        Effect::Sculk => (2.3, 1.0 / 40.0, 3.0),
        Effect::Glyphs => (17.0, 1.0 / 4.0, 5.0),
        Effect::Fuse => (3.0, 1.0 / 20.0, 4.0),
        Effect::Firefly => (0.8, 0.0, 1.0),
        Effect::Leaves => (0.9, 1.0 / 25.0, 2.0),
        Effect::Snow => (2.7, 1.0 / 18.0, 3.0),
        Effect::Souls => (0.0, 1.0 / 30.0, 3.0),
    };
    let count = match cause {
        Cause::Hold => {
            *timer += dt * per_second * amount;
            let n = timer.floor();
            *timer -= n;
            n as usize
        }
        Cause::Travel(px) => {
            *timer += px * per_px * amount;
            let n = timer.floor().min(3.0);
            *timer -= timer.floor();
            n as usize
        }
        Cause::Put | Cause::Take => (burst * amount).round() as usize,
    };
    let burst = matches!(cause, Cause::Put | Cause::Take);
    for _ in 0..count {
        one(w, item, effect, at, burst);
    }
}

fn one(w: &mut World, item: &str, effect: Effect, at: [f32; 2], burst: bool) {
    // Somewhere on the item, a little low: things fall off its lower part.
    let on = [at[0] + w.signed() * 5.0, at[1] + w.between(-3.0, 6.0)];
    let out = |w: &mut World, speed: f32| {
        let a = w.rand() * TAU;
        let s = speed * w.between(0.4, 1.0);
        [a.cos() * s, a.sin() * s - speed * 0.5]
    };
    match effect {
        Effect::Pieces => {
            let shapes = if item.contains("wool") || item.contains("carpet") { art::CURLS } else { art::CHIPS };
            let look = w.chip(item, shapes).unwrap_or(Look::Solid);
            let size = if matches!(look, Look::Solid) { 3.0 } else { 1.0 };
            let mut p = Particle::new(on, look, size, w.between(1.0, 1.6));
            p.gravity = 140.0;
            p.vel = if burst { out(w, 40.0) } else { [w.signed() * 12.0, w.between(-12.0, 4.0)] };
            p.spin = w.signed() * 5.0;
            p.angle = w.rand() * TAU;
            if matches!(look, Look::Solid) {
                let c = crate::color_for_id(item);
                p.rgba = [c[0], c[1], c[2], 1.0];
            }
            w.add(p);
        }
        Effect::Grains => {
            let look = w.chip(item, art::SAND).unwrap_or(Look::Solid);
            let mut p = Particle::new([at[0] + w.signed() * 7.0, at[1] + w.between(0.0, 7.0)], look, 1.0, w.between(0.6, 1.0));
            p.gravity = 120.0;
            p.vel = if burst { out(w, 30.0) } else { [w.signed() * 8.0, w.between(-2.0, 12.0)] };
            if matches!(look, Look::Solid) {
                let c = crate::color_for_id(item);
                p.rgba = [c[0], c[1], c[2], 1.0];
            }
            w.add(p);
        }
        Effect::Steam => {
            // A puff stays where it was left, wandering off any way and thinning out.
            let spot = [at[0] + w.signed() * 4.0, at[1] + w.between(-1.0, 6.0)];
            let mut p = Particle::new(spot, Look::Still(art::PUFF, 0), 1.0, w.between(2.6, 3.6));
            let (heading, speed) = (w.rand() * TAU, w.between(4.0, 22.0));
            p.vel = [heading.cos() * speed, heading.sin() * speed - 3.0];
            p.drag = 0.45;
            let g = w.between(0.47, 0.51);
            p.rgba = [g * 1.03, g * 0.98, g * 0.93, 1.0];
            p.fade_out = 1.1;
            w.add(p);
        }
        Effect::Drip(c) => {
            let mut p = Particle::new([at[0] + w.signed() * 4.0, at[1] + w.between(3.0, 7.0)], Look::Still(art::DROPS, (w.rand() * 3.0) as u8), 1.0, w.between(1.0, 1.4));
            p.gravity = 200.0;
            p.vel = if burst { out(w, 30.0) } else { [0.0, w.between(0.0, 8.0)] };
            p.rgba = [c[0], c[1], c[2], 1.0];
            w.add(p);
        }
        Effect::Glint(c) => {
            let spot = [at[0] + w.signed() * 8.0, at[1] + w.signed() * 8.0];
            let mut p = Particle::new(spot, Look::Anim(art::SPARKLE), 1.0, w.between(0.45, 0.65));
            p.fade_out = 0.1;
            p.rgba = [c[0], c[1], c[2], 1.0];
            w.add(p);
        }
        Effect::Dust(c) => {
            let mut p = Particle::new(on, Look::Still(art::GRAINS, (w.rand() * 5.0) as u8), 1.0, w.between(1.0, 1.6));
            p.gravity = 40.0;
            p.drag = 1.5;
            p.vel = if burst { out(w, 30.0) } else { [w.signed() * 8.0, w.between(-4.0, 6.0)] };
            let k = w.between(0.85, 1.1);
            p.rgba = [c[0] * k, c[1] * k, c[2] * k, 1.0];
            w.add(p);
        }
        Effect::Flame(frames) => {
            // The flame of a torch sits at its top end.
            let tip = [at[0] + w.signed() * 1.0, at[1] - 7.0];
            let mut p = Particle::new(tip, Look::Sprite(frames), w.between(7.0, 9.0), w.between(0.7, 1.0));
            p.vel = [w.signed() * 1.5, w.between(-12.0, -6.0)];
            p.pulse = -1.0;
            p.fade_out = 0.1;
            w.add(p);
            if w.rand() < 0.3 {
                let mut s = Particle::new([tip[0], tip[1] - 3.0], Look::Anim(art::PUFF), 0.5, 0.8);
                s.vel = [w.signed() * 2.0, -10.0];
                s.rgba = [0.15, 0.15, 0.15, 0.9];
                w.add(s);
            }
        }
        Effect::Lava => {
            // Mostly bright embers thrown far; now and then a flame or a fleck of soot.
            let roll = w.rand();
            if roll < 0.66 {
                let mouth = [at[0] + w.signed() * 4.0, at[1] - 4.0];
                let mut p = Particle::new(mouth, Look::Sprite(LAVA), w.between(6.0, 7.5), w.between(2.4, 3.4));
                p.vel = [w.signed() * 32.0, w.between(-92.0, -30.0)];
                p.gravity = 75.0;
                p.fade_out = 0.1;
                w.add(p);
            } else if roll < 0.9 {
                let tip = [at[0] + w.signed() * 3.0, at[1] - 5.0];
                let mut p = Particle::new(tip, Look::Sprite(FLAME), w.between(6.0, 8.0), w.between(0.6, 0.9));
                p.vel = [w.signed() * 1.5, w.between(-12.0, -6.0)];
                p.pulse = -1.0;
                w.add(p);
            } else {
                let spot = [at[0] + w.signed() * 8.0, at[1] - w.between(2.0, 8.0)];
                let mut p = Particle::new(spot, Look::Still(art::MOTES, (w.rand() * 2.0) as u8), 1.0, w.between(0.7, 1.0));
                p.vel = [w.signed() * 4.0, w.between(-8.0, 2.0)];
                p.rgba = [0.07, 0.05, 0.05, 1.0];
                w.add(p);
            }
        }
        Effect::Ender => {
            let mut p = Particle::new([at[0] + w.signed() * 11.0, at[1] + w.signed() * 11.0], Look::Still(art::MOTES, (w.rand() * 4.0) as u8), 1.0, w.between(1.6, 2.4));
            p.vel = [w.signed() * 22.0, w.between(-18.0, 22.0)];
            p.gravity = 6.0;
            p.drag = 2.0;
            let k = w.between(0.75, 1.0);
            p.rgba = [0.85 * k, 0.25 * k, 0.95 * k, 1.0];
            p.fade_out = 0.3;
            w.add(p);
        }
        Effect::Totem => {
            let i = (w.rand() * GLITTER.len() as f32) as u8;
            let mut p = Particle::new([at[0] + w.signed() * 6.0, at[1] - w.between(2.0, 8.0)], Look::OneOf(GLITTER, i), w.between(6.0, 8.0), w.between(1.5, 2.2));
            p.vel = [w.signed() * 34.0, w.between(-40.0, -6.0)];
            p.gravity = 30.0;
            p.drag = 1.0;
            let pick = w.rand();
            let c = if pick < 0.5 { [0.45, 0.85, 0.2] } else if pick < 0.8 { [0.95, 0.85, 0.25] } else { [0.85, 0.3, 0.25] };
            p.rgba = [c[0], c[1], c[2], 1.0];
            w.add(p);
        }
        Effect::Notes => {
            let mut p = Particle::new([at[0] + w.signed() * 3.0, at[1] - 7.0], Look::Sprite(NOTE), 8.0, w.between(1.2, 1.6));
            p.vel = [w.signed() * 2.0, w.between(-9.0, -5.0)];
            // The note block's colour wheel.
            let h = w.rand();
            let col = |o: f32| ((h + o) * TAU).sin().max(0.0) * 0.65 + 0.35;
            p.rgba = [col(0.0), col(1.0 / 3.0), col(2.0 / 3.0), 1.0];
            p.fade_out = 0.3;
            w.add(p);
        }
        Effect::Sculk => {
            let mut p = Particle::new([at[0] + w.signed() * 5.0, at[1] - 3.0], Look::Sprite(SOULS), w.between(8.0, 10.0), w.between(1.1, 1.5));
            p.vel = [w.signed() * 3.0, w.between(-22.0, -12.0)];
            w.add(p);
        }
        Effect::Glyphs => {
            let i = (w.rand() * GLYPHS.len() as f32) as u8;
            let start = [at[0] + w.signed() * 18.0, at[1] + w.between(-18.0, 10.0)];
            let mut p = Particle::new(start, Look::OneOf(GLYPHS, i), w.between(8.0, 10.0), w.between(0.9, 1.4));
            // They drift towards the table, as over a real one.
            p.vel = [(at[0] - start[0]) * 0.9, (at[1] - 4.0 - start[1]) * 0.9];
            p.fade_in = 0.15;
            p.fade_out = 0.3;
            w.add(p);
        }
        Effect::Fuse => {
            if w.rand() < 0.5 {
                let mut p = Particle::new([at[0] + w.signed() * 3.0, at[1] - 6.0], Look::Anim(art::PUFF), w.between(0.4, 0.6), w.between(0.7, 1.0));
                p.vel = [w.signed() * 3.0, w.between(-12.0, -6.0)];
                p.rgba = [0.35, 0.35, 0.35, 0.9];
                w.add(p);
            } else {
                let mut p = Particle::new([at[0] + w.signed() * 3.0, at[1] - 6.0], Look::Sprite(SPARKS), w.between(3.0, 4.0), w.between(0.3, 0.5));
                p.vel = out(w, 20.0);
                p.gravity = 60.0;
                w.add(p);
            }
        }
        Effect::Firefly => {
            let mut p = Particle::new([at[0] + w.signed() * 8.0, at[1] + w.signed() * 8.0], Look::Sprite(FIREFLY), 3.0, w.between(1.2, 1.8));
            p.vel = [w.signed() * 6.0, w.signed() * 6.0];
            p.fade_in = 0.3;
            p.fade_out = 0.5;
            w.add(p);
        }
        Effect::Leaves => {
            let look = Look::Still(art::LEAF, (w.rand() * art::LEAF.len() as f32) as u8);
            let mut p = Particle::new(on, look, 1.0, w.between(1.6, 2.4));
            p.gravity = 30.0;
            p.drag = 1.0;
            p.vel = if burst { out(w, 36.0) } else { [w.signed() * 14.0, w.between(0.0, 10.0)] };
            p.angle = w.rand() * TAU;
            p.spin = w.signed() * 2.0;
            // The leaf textures are grey: they are tinted as foliage is.
            let k = if w.rand() < 0.5 { 0.62 } else { 1.0 };
            p.rgba = if item.contains("cherry") {
                [0.96 * k, 0.66 * k, 0.78 * k, 1.0]
            } else if item.contains("birch") {
                [0.5 * k, 0.65 * k, 0.33 * k, 1.0]
            } else if item.contains("spruce") {
                [0.3 * k, 0.45 * k, 0.3 * k, 1.0]
            } else {
                [0.3 * k, 0.63 * k, 0.18 * k, 1.0]
            };
            w.add(p);
        }
        Effect::Snow => {
            let spot = [at[0] + w.signed() * 9.0, at[1] + w.between(-2.0, 8.0)];
            let mut p = Particle::new(spot, Look::Still(art::FLAKE, if w.rand() < 0.2 { 0 } else { 1 }), 1.0, w.between(1.6, 2.4));
            p.gravity = 22.0;
            p.drag = 1.2;
            p.vel = if burst { out(w, 34.0) } else { [w.signed() * 12.0, w.between(-4.0, 10.0)] };
            p.fade_out = 0.5;
            w.add(p);
        }
        Effect::Souls => {
            let spot = [at[0] + w.signed() * 8.0, at[1] + w.signed() * 6.0];
            let mut p = Particle::new(spot, Look::Sprite(SOUL), w.between(4.5, 5.5), w.between(1.2, 1.7));
            p.vel = [w.signed() * 8.0, w.between(-22.0, -8.0)];
            p.drag = 0.6;
            p.fade_out = 0.2;
            w.add(p);
        }
    }
    let _ = PI;
    let _ = DROP;
}
