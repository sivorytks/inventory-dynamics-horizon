fn draw_particles(game: &Game<'_>, batch: &mut HudBatch) {
    if !mod_inventory_dynamics::particles::has_any() {
        return;
    }
    let atlas = &game.gui.atlas;
    let white = atlas.white;
    let white = [(white.u0 + white.u1) / 2.0, (white.v0 + white.v1) / 2.0];
    let mut last_sprite: Option<(&'static str, [[f32; 2]; 4])> = None;
    mod_inventory_dynamics::particles::draw(|corners, uv, color| {
        let uv = match uv {
            mod_inventory_dynamics::particles::Uv::Rect([u0, v0, u1, v1]) => [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
            mod_inventory_dynamics::particles::Uv::Sprite(name) => {
                if let Some((cached, rect)) = last_sprite
                    && cached == name
                {
                    rect
                } else {
                    let rect = match atlas.sprites.get(name) {
                        Some(r) => [[r.u0, r.v0], [r.u1, r.v0], [r.u1, r.v1], [r.u0, r.v1]],
                        None => [white; 4],
                    };
                    last_sprite = Some((name, rect));
                    rect
                }
            }
            mod_inventory_dynamics::particles::Uv::White => [white; 4],
        };
        batch.quad(corners, uv, color);
    });
}
