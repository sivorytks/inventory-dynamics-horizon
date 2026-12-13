fn tilt_end(game: &Game<'_>, batch: &mut HudBatch) {
    let cursor = [game.cursor.0, game.cursor.1];
    let Some(carried) = game.carried.as_ref() else {
        return;
    };
    mod_inventory_dynamics::scene::carried(&carried.item, carried.count as u32, cursor);
    // The same note of its texture for a stack that was never seen in a slot.
    if !mod_inventory_dynamics::particles::knows(&carried.item) {
        let (vertices, blends, pictures) =
            (batch.vertices.len(), batch.blends.len(), batch.pictures.len());
        game.draw_item_model(batch, carried, cursor[0] - 8.0, cursor[1] - 8.0);
        let quads: ::std::vec::Vec<([f32; 2], [f32; 2])> = batch.vertices[vertices..]
            .iter()
            .filter(|v| v.text == 0)
            .map(|v| (v.pos, v.uv))
            .collect();
        mod_inventory_dynamics::particles::learn(&carried.item, &quads);
        batch.vertices.truncate(vertices);
        batch.blends.truncate(blends);
        batch.pictures.truncate(pictures);
        if let Some((range, _)) = batch.blends.last_mut() {
            range.end = range.end.min(vertices as u32);
        }
    }
    let block = mod_inventory_dynamics::particles::is_block(&carried.item);
    let Some((start, at, to, held, [sin, cos])) = mod_inventory_dynamics::tilt::end(cursor, &carried.item, block) else {
        return;
    };
    for vertex in batch.vertices.iter_mut().skip(start) {
        let [dx, dy] = [vertex.pos[0] - at[0] - held[0], vertex.pos[1] - at[1] - held[1]];
        vertex.pos = [to[0] + dx * cos - dy * sin, to[1] + dx * sin + dy * cos];
    }
}
