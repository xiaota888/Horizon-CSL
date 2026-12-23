fn item_head(host: &Host<'_>, profile: &Value) -> ::core::ops::ControlFlow<Option<String>> {
    use ::core::ops::ControlFlow::Break;
    use horizon_client::skins;
    use horizon_csl::horizon::{self, hd_atlas, head::HeadProfile};

    horizon_csl::provider::install_signature_verifier(|der, message, signature| {
        horizon_protocol::rsa::RsaPublicKey::from_der(der).is_ok_and(|key| {
            key.verify(
                horizon_protocol::rsa::SignatureHash::Sha1,
                message,
                signature,
            )
        })
    });
    // 资源包的纹理标识走 Horizon 自己的本地资源入口。
    if let Some(asset) = profile.get("texture").and_then(Value::as_str)
        && let Some(location) = skins::patch_skin(asset, &mut host.skins.borrow_mut(), |key| {
            host.sprites.contains_key(key)
        })
    {
        return Break(Some(location));
    }
    // 只缓存成功解析的有界资料；逐项淘汰，避免大批头像导致整表反复失效。
    ::std::thread_local! {
        static HEADS: ::std::cell::RefCell<::std::collections::HashMap<Value, (HeadProfile, u64)>> =
            ::std::cell::RefCell::new(::std::collections::HashMap::new());
        static REJECTED: ::std::cell::RefCell<horizon::head::RejectedHeads> =
            ::std::cell::RefCell::new(horizon::head::RejectedHeads::default());
        static CLOCK: ::std::cell::Cell<u64> = const { ::std::cell::Cell::new(0) };
    }
    let parsed = HEADS.with_borrow_mut(|heads| {
        let now = CLOCK.with(|clock| {
            clock.set(clock.get().wrapping_add(1));
            clock.get()
        });
        if let Some((head, seen)) = heads.get_mut(profile) {
            *seen = now;
            return Some(head.clone());
        }
        let head = REJECTED.with_borrow_mut(|cache| {
            cache.parse(profile, |dst| serde_json::to_writer(dst, profile).is_ok())
        })?;
        if heads.len() >= 256 {
            let oldest = heads.values().map(|(_, seen)| *seen).min();
            heads.retain(|_, (_, seen)| Some(*seen) != oldest);
        }
        heads.insert(profile.clone(), (head.clone(), now));
        Some(head)
    });
    let Some(head) = parsed else {
        return Break(Some(horizon_client::tab_list::default_skin(0).into()));
    };
    let default_id = head
        .id
        .or_else(|| {
            head.name
                .as_deref()
                .map(horizon_protocol::crypto::offline_uuid)
        })
        .unwrap_or(0);
    let default = || {
        Break(Some(
            horizon_client::tab_list::default_skin(default_id).into(),
        ))
    };
    let mut texture = None;
    if head.property.is_none() && (head.id.is_some() || head.name.is_some()) {
        texture = horizon::roster_head_skin(head.id, head.name.as_deref());
    }
    if texture.is_none()
        && let Some(identity) = head.identity()
    {
        let root = horizon_client::logging::player_dir().join("CustomSkinLoader");
        texture = horizon::poll(root, vec![identity])
            .into_iter()
            .next()
            .and_then(|result| result.skin.into_texture());
    }
    let Some(texture) = texture else {
        return default();
    };
    hd_atlas::stage(&texture);
    let mut downloads = host.skins.borrow_mut();
    if host.sprites.contains_key(&texture.location) {
        if hd_atlas::can_promote_head_alias(&texture, |slot| {
            host.sprites.contains_key(&hd_atlas::slot_key(slot))
        }) && !downloads.again(&texture.location) {
            downloads.remember_image(&texture.location, texture.rgba.as_ref());
            downloads.again(&texture.location);
        }
        downloads.drawn(&texture.location);
        horizon::note_item_head(true);
        return Break(Some(texture.location));
    }
    if !downloads.again(&texture.location) {
        downloads.remember_image(&texture.location, texture.rgba.as_ref());
        downloads.again(&texture.location);
    }
    // 未收到 CSL 结果时画原版默认脸，避免把未验证属性交给旧下载路径。
    default()
}
