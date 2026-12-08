fn store_hd_skin(
    game: &mut Game<'_>,
    location: &str,
    fallback: &[u8],
) -> ::core::ops::ControlFlow<()> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use horizon_csl::horizon::{hd_atlas, pack_wings};
    if !location.starts_with("skins/horizon_csl/") && !location.starts_with("capes/horizon_csl/") {
        return Continue(());
    }
    // 原生分配器保护本帧绘制引用。高清区域跟随原生槽回收，不改动普通皮肤的槽结构。
    let atlas = &mut game.gui.atlas;
    let revision = atlas.revision;
    if !hd_atlas::accepts_revision(revision) {
        return Break(());
    }
    let slots = &mut game.skin_slots;
    atlas
        .translucent
        .retain(|key| !key.contains("/horizon_csl/") || slots.contains(key));
    if hd_atlas::has_fractional_alpha(fallback) {
        atlas.translucent.insert(location.into());
    }
    let image = hd_atlas::staged(location);
    let original = image.as_ref().map(|image| (image.width, image.height, image.rgba.as_slice()));
    let extra_large = original.is_some_and(|(w, h, _)| w.max(h) > 1024);
    let atlas_size = (atlas.width, atlas.height);
    let previous_size = atlas.sprites.get(location)
        .filter(|_| slots.contains(location)).map(|rect| rect.texels(atlas_size));
    if extra_large && !horizon_csl::horizon::texture_is_current(location) {
        horizon_csl::horizon::diagnostics::retired_hd_upload(revision, location);
        return Break(());
    }
    let pack_source = || game.pack.source
        .read_limited(pack_wings::COMPOSITE_SOURCE, pack_wings::MAX_PACK_BYTES)
        .unwrap_or_default();
    let animated = location.starts_with(pack_wings::PLAIN_ANIMATED_CAPE_PREFIX);
    let animated_frame = if animated {
        pack_wings::load_atlas_wings(atlas.revision, pack_source);
        hd_atlas::staged_animation(location).and_then(|clip| {
            pack_wings::animated_frame(atlas.revision, &clip, clip.sample(0))
        })
    } else {
        None
    };
    let composed = if !animated && location.starts_with(pack_wings::PLAIN_CAPE_PREFIX) {
        let source = original.or_else(|| fallback.get(..64 * 32 * 4).map(|rgba| (64, 32, rgba)));
        source.and_then(|(w, h, rgba)| {
            pack_wings::compose_in_generation(atlas.revision, location, rgba, (w, h), pack_source)
        })
    } else {
        None
    };
    let mut choose = |w: u32, h: u32| {
        hd_atlas::place_texture_slot(
            atlas.revision, location, w.max(h), slots,
            |slots, key| slots.contains(key),
            |slot| {
                let side = hd_atlas::slot_size(slot);
                atlas.sprites.get(&hd_atlas::slot_key(slot))
                    .is_some_and(|rect| rect.texels((atlas.width, atlas.height)) == (side, side))
            },
            |slots| slots.place(location.into()),
        )
    };
    let prepared = animated_frame.as_ref().or(composed.as_deref())
        .and_then(|image| choose(image.width, image.height)
            .map(|slot| (slot, image.width, image.height, image.rgba.as_slice(), true)))
        .or_else(|| original.and_then(|(w, h, rgba)| choose(w, h).map(|slot| (slot, w, h, rgba, false))));
    let Some(((hd_slot, replaced, (_, evicted)), width, height, rgba, composed)) = prepared else {
        if let Some((w, h, _)) = original && w.max(h) > hd_atlas::SLOT_SIZE {
            horizon_csl::note_atlas_fallback(location, atlas.revision, w, h);
            if extra_large && previous_size.is_none() {
                let slot_exists = atlas.sprites.get(&hd_atlas::slot_key(hd_atlas::EXTRA_LARGE_SLOT))
                    .is_some_and(|rect| rect.texels(atlas_size) == (2048, 2048));
                if horizon_csl::horizon::diagnostics::enabled() {
                    let owner = hd_atlas::extra_large_owner(revision);
                    horizon_csl::horizon::diagnostics::extra_large_fallback(revision, location, (w, h), slot_exists, owner);
                }
            }
        }
        if original.is_some() && previous_size.is_some() {
            // A denied promotion must preserve the resident alias and its pixels.
            return Break(());
        }
        return Continue(());
    };
    // 先解除被回收的别名。原生再次绘制旧图像时会自行重新排队。
    let replaced_slot = replaced.is_some();
    if hd_slot == hd_atlas::EXTRA_LARGE_SLOT {
        horizon_csl::horizon::diagnostics::extra_large_upload(revision, location,
            (width, height), previous_size, replaced.as_deref());
    }
    if let Some(old) = replaced {
        atlas.sprites.remove(&old);
        atlas.translucent.remove(&old);
    }
    let Some(mut rect) = atlas.sprites.get(&hd_atlas::slot_key(hd_slot)).copied() else {
        return Continue(());
    };
    let evicted_slot = evicted.is_some();
    if let Some(old) = evicted {
        atlas.sprites.remove(&old);
        atlas.translucent.remove(&old);
    }
    let (w, h) = (atlas.width as f32, atlas.height as f32);
    let (x, y) = ((rect.u0 * w).round() as u32, (rect.v0 * h).round() as u32);
    rect.u1 = (x + width) as f32 / w;
    rect.v1 = (y + height) as f32 / h;
    rect.w = 64;
    rect.h = if location.starts_with("capes/") {
        32
    } else {
        64
    };
    if hd_atlas::has_fractional_alpha(rgba)
        || image.as_ref().is_some_and(|image| image.fractional_alpha)
    {
        atlas.translucent.insert(location.into());
    }
    game.skin_downloads
        .borrow_mut()
        .remember_image(location, fallback);
    game.map_patches.push(horizon_client::font::Patch {
        x,
        y,
        width,
        height,
        rgba: rgba.to_vec(),
    });
    atlas.sprites.insert(location.into(), rect);
    horizon_csl::horizon::diagnostics::slot_upload(replaced_slot || evicted_slot);
    hd_atlas::mark_composed(atlas.revision, hd_slot, location, composed);
    if composed {
        horizon_csl::note_pack_composite(location, width, height, atlas.revision);
    }
    horizon_csl::note_hd_upload(location, width, height);
    Break(())
}
