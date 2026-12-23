fn elytra(
    game: &Game<'_>,
    mob: &Mob,
    chest: Option<&str>,
    camera: glam::DVec3,
    partial: f32,
    light: u32,
    out: &mut Vec<horizon_client_render::render_geometry::Vertex>,
) -> ::core::ops::ControlFlow<()> {
    let Some(remote) = game.remote.as_ref() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let uuid = remote
        .level_players
        .get(&(mob.id as i32))
        .copied()
        .or_else(|| {
            game.player_model
                .as_ref()
                .filter(|own| own.id == mob.id)
                .map(|_| remote.profile)
        });
    let Some(profile) = uuid.and_then(horizon_csl::horizon::cached) else {
        return ::core::ops::ControlFlow::Continue(());
    };
    if profile.cape.as_ref().is_none() && profile.elytra.as_ref().is_none() {
        return ::core::ops::ControlFlow::Continue(());
    }
    let texture = horizon_csl::horizon::pack_wings::select(
        profile.elytra.as_ref().map(|t| t.location.as_str()),
        profile
            .cape
            .as_ref()
            .map(|t| (
                t.location.as_str(),
                t.elytra_pixels || horizon_csl::horizon::hd_atlas::is_composed(
                    game.gui.atlas.revision, &t.location,
                ),
            )),
        |key| game.gui.atlas.sprites.contains_key(key),
    );
    // 只替换纹理，保留宿主对翅膀图层、染色和附魔光效的处理。
    if horizon_client::mobs::stock_layer_mask::hidden_stock_layers()
        .contains(mod_api::StockLayer::Wings)
    {
        return ::core::ops::ControlFlow::Break(());
    }
    let stack = mob
        .extra
        .slot_stack(horizon_items::equipment::CHEST)
        .filter(|s| chest == Some(&*s.item));
    let wearer = Wearer {
        cape: texture,
        baby: false,
        angles: mob.extra.elytra.angles(partial),
        crouching: mob.extra.crouching,
    };
    let base = horizon_client::mobs::render::base_transform(mob, partial, camera);
    game.worn_wings_geometry(mob, partial, chest, stack, wearer, base, light, out);
    ::core::ops::ControlFlow::Break(())
}
