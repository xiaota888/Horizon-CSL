fn pack_sprites(
    vanilla: &Path,
    selected: &[String],
    server: &[Pack],
    mod_sources: &super::mods::ModsState,
) -> horizon_client::Result<horizon_assets::resource_source::ResourceRoot> {
    use horizon_assets::resource_source::Resource;
    use horizon_csl::horizon::pack_wings;
    // 此接点与 f1bb66f 的资源包选择和数据层同步。完成宿主合并后再添加 CSL 纹理。
    let mut all = packs::discover(vanilla, &packs_dir());
    all.extend(super::pack_finders::discover(
        mod_api::PackType::ClientResources,
        mod_sources,
    ));
    let mut enabled = packs::enabled(&all, selected);
    enabled.extend_from_slice(server);
    let base = super::mods::content_root(vanilla, mod_sources)?;
    let source = packs::resources(base.source().clone(), &enabled)?;
    let root = horizon_assets::resource_source::ResourceRoot::new(
        base.prepared().to_path_buf(),
        cache_dir(),
        source,
    )
    .with_data(base.data().clone(), base.data_changes().clone());
    let mut sprites = std::collections::BTreeMap::new();
    for size in horizon_csl::horizon::hd_atlas::LARGE_SLOT_SIDES {
        sprites.insert(
            format!("assets/horizon_csl/textures/runtime/hd_blank_{size}.png"),
            Resource::bytes(pack_wings::large_slot_png(size).to_vec()),
        );
    }
    sprites.insert(
        "assets/horizon_csl/atlases/runtime_hd_slots.json".into(),
        Resource::bytes(pack_wings::large_slot_atlas()),
    );
    let source = root.source();
    let legacy = source.contains(pack_wings::LEGACY_ASSET);
    let asset = if legacy { pack_wings::LEGACY_ASSET } else { pack_wings::MODERN_ASSET };
    let mut composite_source = Vec::new();
    if source.contains(asset) {
        match source
            .read_limited(asset, 8 * 1024 * 1024)
            .map_err(|e| e.to_string())
            .and_then(|png| pack_wings::decode_pack_wings_for_composite(&png).map_err(|e| e.to_string()))
        {
            Ok(mut image) => {
                composite_source = pack_wings::pack_wing_bytes(&image);
                if legacy {
                    pack_wings::mask_legacy_wings(&mut image);
                    if let Ok(png) = pack_wings::encode(image) {
                        sprites.insert(pack_wings::LEGACY_SPRITE_ASSET.into(), Resource::bytes(png));
                    }
                }
            }
            Err(error) => horizon_csl::note_invalid_pack_wings(&error),
        }
    }
    sprites.insert(pack_wings::COMPOSITE_SOURCE.into(), Resource::bytes(composite_source));
    let blocks = root.runtime_block_sprites().to_vec();
    Ok(root.with_runtime_textures(sprites, blocks))
}
