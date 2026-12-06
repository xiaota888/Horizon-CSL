fn inline_profiles(
    game: &mut Game<'_>,
    profiles: &[std::sync::Arc<serde_json::Value>],
) -> ::core::ops::ControlFlow<()> {
    use horizon_client::{item_render::SpecialHost, skins, tab_list};
    // The HUD indexes object faces only by id or name. Conflicting inline
    // profiles for the same key in a frame must not receive each other's face.
    let mut faces = ::std::collections::HashMap::new();
    for profile in profiles.iter().take(128) {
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
        for key in [
            Some(format!("id:{id:032x}")),
            name.map(|name| format!("name:{}", name.to_ascii_lowercase())),
        ]
        .into_iter()
        .flatten()
        {
            faces
                .entry(key)
                .and_modify(|face: &mut Option<String>| {
                    if face.as_ref() != Some(&location) {
                        *face = None;
                    }
                })
                .or_insert_with(|| Some(location.clone()));
        }
    }
    for (key, location) in faces {
        let location = location.unwrap_or_default();
        let atlas = &mut game.gui.atlas;
        if atlas.object_skins.get(&key) != Some(&location) {
            atlas.set_object_skin(key, location);
        }
    }
    ::core::ops::ControlFlow::Break(())
}
