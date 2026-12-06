fn block_head(game: &Game<'_>, pos: [i32; 3]) -> ::core::ops::ControlFlow<Option<String>> {
    let Some(BlockEntity::Skull(skull)) = game.world.block_entities.get(&(pos[0], pos[1], pos[2]))
    else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let Some(profile) = skull.profile.as_ref() else {
        return ::core::ops::ControlFlow::Continue(());
    };
    let profile = game.skin_profiles.borrow_mut().head_profile_nbt(profile);
    // 和物品头颅共用完整属性、缓存与默认脸，避免失败回到只看签名存在性的分支。
    ::core::ops::ControlFlow::Break(
        horizon_client::item_render::SpecialHost::player_skin(&game.item_host(), &profile),
    )
}
