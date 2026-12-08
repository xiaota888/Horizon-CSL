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
    // SDK 与模组各自编译了 serde_json。只在首次遇到此组件时转换字节。
    ::std::thread_local! {
        static HEADS: ::std::cell::RefCell<::std::collections::HashMap<Value, Option<HeadProfile>>> =
            ::std::cell::RefCell::new(::std::collections::HashMap::new());
    }
    let parsed = HEADS.with_borrow_mut(|heads| {
        if let Some(cached) = heads.get(profile) {
            return cached.clone();
        }
        let raw = profile.to_string();
        if raw.len() > 96 * 1024 {
            return None;
        }
        let head = HeadProfile::parse_json(&raw).ok();
        if heads.len() >= 128 {
            heads.clear();
        }
        heads.insert(profile.clone(), head.clone());
        head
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
