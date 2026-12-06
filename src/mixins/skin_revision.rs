fn skin_revision(game: &Game<'_>) {
    horizon_csl::horizon::live_geometry::hold_during_update(
        game.player_model.iter().chain(game.mobs.iter())
            .filter(|mob| mob.skin.as_deref().is_some_and(|s| s.starts_with("skins/horizon_csl/")))
            .filter_map(|mob| mob.skin_3d.clone()),
    );
    if let Some(remote) = game.remote.as_ref() {
        horizon_csl::horizon::state::begin_revision(
            remote
                .skins
                .iter()
                .map(|(id, skin)| (*id, skin.clone()))
                .collect(),
            remote.skins_revision,
        );
    }
}
