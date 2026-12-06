fn animate_capes(value: (), game: &mut Game<'_>) {
    let _policy_frame = horizon_csl::horizon::policy_frame();
    let _ = value;
    use horizon_csl::horizon::hd_atlas;
    static CLOCK: ::std::sync::OnceLock<::std::time::Instant> = ::std::sync::OnceLock::new();
    let ticks = (CLOCK
        .get_or_init(::std::time::Instant::now)
        .elapsed()
        .as_millis()
        / 50) as u64;
    let atlas = &game.gui.atlas;
    let slots = &game.skin_slots;
    let size = (atlas.width, atlas.height);
    let patches = &mut game.map_patches;
    let live = horizon_csl::horizon::active_animations();
    hd_atlas::animate_slots(
        atlas.revision,
        ticks,
        |location| live.contains(location),
        |slot, location, width, height| {
            let alias = atlas.sprites.get(location)?;
            let reserved = atlas.sprites.get(&hd_atlas::slot_key(slot))?;
            if !slots.contains(location)
                || alias.texels(size) != (width, height)
                || alias.u0 != reserved.u0
                || alias.v0 != reserved.v0
            {
                return None;
            }
            Some((
                (alias.u0 * size.0 as f32).round() as u32,
                (alias.v0 * size.1 as f32).round() as u32,
            ))
        },
        |(x, y), width, height, rgba| {
            patches.push(horizon_client::font::Patch {
                x,
                y,
                width,
                height,
                rgba,
            });
        },
    );
}
