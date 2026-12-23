fn inline_profiles(
    game: &mut Game<'_>,
    profiles: &[std::sync::Arc<serde_json::Value>],
) -> ::core::ops::ControlFlow<()> {
    use horizon_client::{item_render::SpecialHost, skins, tab_list};
    let faces = horizon_csl::horizon::head::inline_faces(profiles, |profile| {
        let id = skins::parse_profile(profile).id;
        let default = tab_list::default_skin(id);
        let name = profile
            .as_str()
            .or_else(|| profile.get("name").and_then(serde_json::Value::as_str));
        // An empty alias makes the HUD draw its default. Passing the actual
        // default path would let set_object_skin retain an older valid alias.
        let location = SpecialHost::player_skin(&game.item_host(), profile)
            .filter(|path| path != default)
            .unwrap_or_default();
        (id, name, location)
    });
    for (key, location) in faces {
        let atlas = &mut game.gui.atlas;
        if atlas.object_skins.get(&key) != Some(&location) {
            atlas.set_object_skin(key, location);
        }
    }
    ::core::ops::ControlFlow::Break(())
}
