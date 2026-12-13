fn tilt_begin(batch: &mut HudBatch) {
    mod_inventory_dynamics::tilt::begin(batch.vertices.len());
}
