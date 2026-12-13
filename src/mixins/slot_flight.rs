fn slot_flight(
    game: &Game<'_>,
    batch: &mut HudBatch,
    stack: &Option<ItemStack>,
    x: f32,
    y: f32,
) -> ::core::ops::ControlFlow<()> {
    mod_inventory_dynamics::scene::slot(
        [x, y],
        stack.as_ref().filter(|s| s.count > 0).map(|s| (&*s.item, s.count as u32)),
    );
    // An item not seen before: draw it once, take note of its texture, take the drawing back.
    // (No hook on the game's item drawing, which other mods change.)
    if let Some(stack) = stack.as_ref().filter(|s| s.count > 0)
        && !mod_inventory_dynamics::particles::knows(&stack.item)
    {
        let (vertices, blends, pictures) =
            (batch.vertices.len(), batch.blends.len(), batch.pictures.len());
        game.draw_item_model(batch, stack, x, y);
        let quads: ::std::vec::Vec<([f32; 2], [f32; 2])> = batch.vertices[vertices..]
            .iter()
            .filter(|v| v.text == 0)
            .map(|v| (v.pos, v.uv))
            .collect();
        mod_inventory_dynamics::particles::learn(&stack.item, &quads);
        batch.vertices.truncate(vertices);
        batch.blends.truncate(blends);
        batch.pictures.truncate(pictures);
        if let Some((range, _)) = batch.blends.last_mut() {
            range.end = range.end.min(vertices as u32);
        }
    }
    let Some((at, pivot, [sin, cos])) = mod_inventory_dynamics::flight::pose([x, y]) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    if let Some(stack) = stack {
        let start = batch.vertices.len();
        game.draw_item(batch, stack, at[0], at[1]);
        for vertex in batch.vertices.iter_mut().skip(start) {
            let [dx, dy] = [vertex.pos[0] - pivot[0], vertex.pos[1] - pivot[1]];
            vertex.pos = [pivot[0] + dx * cos - dy * sin, pivot[1] + dx * sin + dy * cos];
        }
    }
    ::core::ops::ControlFlow::Break(())
}
