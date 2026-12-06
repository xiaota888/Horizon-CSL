fn hd_geometry(
    game: &Game<'_>,
    kind: &std::sync::Arc<horizon_client::mobs::MobType>,
    skin: &str,
    slim: bool,
) -> ::core::ops::ControlFlow<Option<std::sync::Arc<horizon_client::mobs::Part>>> {
    use ::core::ops::ControlFlow::{Break, Continue};
    use horizon_client::mobs::{Part, skin_layers};
    use horizon_csl::horizon::{hd_atlas, live_geometry, server_profiles};
    fn extrude_256(part: &mut Part, pixels: &[u8]) -> bool {
        let mut changed = false;
        if skin_layers::OUTER_PARTS.contains(&part.name.as_str()) {
            let plans: Vec<_> = part
                .polygons
                .iter()
                .map(|face| {
                    horizon_csl::horizon::hd_face::FacePlan::new(
                        &face.vertices,
                        face.normal,
                        pixels,
                        skin_layers::DEPTH,
                    )
                })
                .collect();
            let count = plans
                .iter()
                .map(|p| p.as_ref().map_or(1, |p| p.polygon_count()))
                .sum();
            let mut mesh = Vec::with_capacity(count);
            for (face, plan) in part.polygons.iter().zip(plans) {
                if let Some(plan) = plan {
                    changed = true;
                    plan.emit(|normal, vertices| {
                        mesh.push(horizon_client::mobs::Polygon {
                            normal,
                            vertices,
                            cull_back: false,
                        })
                    });
                } else {
                    mesh.push(face.clone());
                }
            }
            part.polygons = mesh;
        }
        for child in &mut part.children {
            changed |= extrude_256(child, pixels);
        }
        changed
    }
    if !game.settings.extras.three_d_skin_layers || !skin.starts_with("skins/horizon_csl/") {
        return Continue(());
    }
    let Some(image) = hd_atlas::staged(skin) else {
        return Continue(());
    };
    // 大图继续用宿主的 64px 外层网格和高清 UV，避免将每面纹素数平方放大。
    if !matches!(image.width, 128 | 256) {
        return Continue(());
    }
    let atlas = &game.gui.atlas;
    if !atlas
        .sprites
        .get(skin)
        .is_some_and(|rect| rect.texels((atlas.width, atlas.height)) == (image.width, image.height))
    {
        return Continue(());
    }
    ::std::thread_local! {
        static MODELS: ::std::cell::RefCell<live_geometry::LiveModels<Part>> =
            ::std::cell::RefCell::new(live_geometry::LiveModels::default());
    }
    fn capacity(part: &Part) -> usize {
        part.polygons.capacity() * ::std::mem::size_of::<horizon_client::mobs::Polygon>()
            + part.children.iter().map(capacity).sum::<usize>()
    }
    live_geometry::register(|| MODELS.with_borrow_mut(|cache| cache.snapshot()));
    let key = (skin, kind.id.as_str(), slim);
    let model = MODELS.with_borrow_mut(|cache| {
        cache.get_or_build(
            (server_profiles::epoch(), atlas.revision),
            key,
            || {
                let model_key = if slim { "player_slim#main" } else { "main" };
                let base = kind.layer(model_key).unwrap_or(&kind.model);
                let (size, pixels) = image.geometry_pixels();
                if size == 256 {
                    let mut model = base.as_ref().clone();
                    return extrude_256(&mut model, pixels).then(|| ::std::sync::Arc::new(model));
                }
                skin_layers::extrude(base, pixels, size, skin_layers::DEPTH)
                    .map(::std::sync::Arc::new)
            },
            capacity,
        )
    });
    match model {
        Some(model) => Break(Some(model)),
        None => Continue(()),
    }
}
