fn apply_players(value: (), game: &mut Game<'_>) {
    let _policy_frame = horizon_csl::horizon::policy_frame();
    let _release_prior_models = horizon_csl::horizon::live_geometry::UpdateFinished;
    let _ = value;
    use horizon_csl::horizon::{diagnostics, hd_atlas, server_profiles, spectator};
    ::std::thread_local! {
        static SPECTATOR_VIEW: ::std::cell::RefCell<Option<spectator::View>> = const {
            ::std::cell::RefCell::new(None)
        };
    }
    horizon_csl::provider::install_signature_verifier(|der, message, signature| {
        horizon_protocol::rsa::RsaPublicKey::from_der(der).is_ok_and(|key| {
            key.verify(
                horizon_protocol::rsa::SignatureHash::Sha1,
                message,
                signature,
            )
        })
    });
    let Some(remote) = game.remote.as_ref() else {
        SPECTATOR_VIEW.with_borrow_mut(|view| spectator::refresh(view, None));
        return;
    };
    // 以 UUID 去重，优先本机和当前世界中的玩家。实体离开与玩家列表移除可能不同步。
    let mut seen = std::collections::HashSet::new();
    let mut players = Vec::new();
    let mut add = |uuid, name: &String| {
        if seen.insert(uuid) && (uuid == remote.profile || !server_profiles::left(uuid)) {
            players.push(horizon_csl::horizon::Identity::new(uuid, name.clone()));
        }
    };
    add(remote.profile, remote.players.get(&remote.profile).unwrap_or(&remote.profile_name));
    for (id, uuid) in &remote.level_players {
        if let Some(name) = remote.players.get(uuid).or_else(|| remote.level_player_names.get(id)) {
            add(*uuid, name);
        }
    }
    for (uuid, name) in &remote.players {
        add(*uuid, name);
    }
    // 建立本次更新的索引，后面的纹理写回不改变 mobs 的排列。
    let mut by_player = std::collections::HashMap::<u128, Vec<usize>>::new();
    for (index, mob) in game.mobs.iter().enumerate() {
        if &*mob.kind.id == "minecraft:player"
            && let Some(uuid) = remote.level_players.get(&(mob.id as i32))
        {
            by_player.entry(*uuid).or_default().push(index);
        }
    }
    // 不从 Horizon 的 signed=存在签名 快照回退；只使用完整原始 Property 验证结果。
    // The live session owns the address. The reconnect target can refer to a previous server.
    // 本地分屏走内存连接，只有外部会话才检查 LAN 发现标记。
    let address = (game.integrated.is_none()
        && remote.external_server
        && !game.last_server.lan()
        && remote.logged_in)
    .then(|| remote.session.address.clone());
    for player in &mut players {
        player.player = true;
        if let Some(snapshot) = horizon_csl::horizon::server_profiles::snapshot(player.uuid) {
            player.server = Default::default();
            player.revision = snapshot.revision;
            player.epoch = snapshot.epoch;
            if let Some(property) = snapshot.property {
                player.texture_property = Some(property.value);
                player.texture_signature = property.signature;
            }
        }
        player.server_address = address.clone();
    }
    let root = horizon_client::logging::player_dir().join("CustomSkinLoader");
    let mut verified = std::collections::HashMap::new();
    let ready = horizon_csl::horizon::poll_players(root, players);
    hd_atlas::keep_live_extra_large(game.gui.atlas.revision, |owner| {
        ready.iter().any(|result| {
            [&result.skin, &result.cape, &result.elytra].into_iter()
                .filter_map(|slot| slot.as_ref())
                .any(|texture| texture.location == owner)
        })
    });
    for result in ready {
        for texture in [
            result.skin.as_ref(),
            result.cape.as_ref(),
            result.elytra.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            hd_atlas::stage(texture);
            let atlas = &game.gui.atlas;
            let atlas_size = (atlas.width, atlas.height);
            let resident = game.skin_slots.contains(&texture.location)
                .then(|| atlas.sprites.get(&texture.location)).flatten();
            let upgrade = resident.zip(texture.hd.as_ref()).is_some_and(|(rect, hd)| {
                hd_atlas::can_promote(
                    atlas.revision, &texture.location, (hd.width, hd.height),
                    rect.texels(atlas_size),
                    |slot| {
                        let side = hd_atlas::slot_size(slot);
                        atlas.sprites.get(&hd_atlas::slot_key(slot))
                            .is_some_and(|rect| rect.texels(atlas_size) == (side, side))
                    },
                )
            });
            if resident.is_some() && !upgrade {
                game.again_skin(&texture.location);
            } else {
                // The bytes are already ready. Do not also queue the host's
                // cached copy for a redundant store on the next frame.
                game.store_skin(texture.location.clone(), texture.rgba.as_ref().clone());
                if diagnostics::enabled()
                    && let Some(hd) = texture.hd.as_ref()
                    && hd.width.max(hd.height) > 1024
                    && let Some(rect) = game.gui.atlas.sprites.get(&texture.location)
                {
                    let shown = rect.texels(atlas_size);
                    if shown.0.max(shown.1) <= 64 {
                        diagnostics::extra_large_compatibility_alias(
                            game.gui.atlas.revision, &texture.location, (hd.width, hd.height), shown,
                        );
                    }
                }
                if upgrade {
                    game.again_skin(&texture.location);
                }
            }
        }
        let Some(remote) = game.remote.as_mut() else {
            continue;
        };
        if horizon_csl::horizon::state::update_tab_skin(
            &mut remote.skins,
            result.uuid,
            &result.skin,
        ) {
            remote.skins_revision = remote.skins_revision.wrapping_add(1);
        }
        if diagnostics::enabled() && result.skin.as_ref().is_some() {
            verified.insert(result.uuid, result.signed_skin);
        }
        let indices = by_player.get(&result.uuid).map_or(&[][..], Vec::as_slice);
        let own = remote.profile == result.uuid;
        let selected_skin = match &result.skin {
            horizon_csl::horizon::state::Change::Set(skin) => {
                Some((skin.location.as_str(), result.slim))
            }
            horizon_csl::horizon::state::Change::Clear => {
                let location = horizon_client::tab_list::default_skin(result.uuid);
                Some((location, location.contains("/slim/")))
            }
            horizon_csl::horizon::state::Change::Keep => None,
        };
        let skin_layers = selected_skin.and_then(|(location, slim)| {
            let kind = indices.first().map(|&i| &game.mobs[i])
                .or_else(|| game.player_model.as_ref().filter(|_| own))?
                .kind
                .clone();
            game.skin_3d_model(&kind, location, slim)
        });
        for &index in indices {
            let mob = &mut game.mobs[index];
            if let Some((location, slim)) = selected_skin {
                mob.skin = Some(location.into());
                mob.slim = slim;
                mob.skin_3d = skin_layers.clone();
            }
            if let Some(cape) = result.cape.as_ref() {
                mob.cape = Some(cape.location.clone());
            }
            if matches!(result.cape, horizon_csl::horizon::state::Change::Clear) {
                mob.cape = None;
            }
        }
        if own {
            if let Some(mob) = game.player_model.as_mut() {
                if let Some((location, slim)) = selected_skin {
                    mob.skin = Some(location.into());
                    mob.slim = slim;
                    mob.skin_3d = skin_layers;
                }
                if game.settings.file.bool("modelPart_cape") {
                    if let Some(cape) = result.cape.as_ref() {
                        mob.cape = Some(cape.location.clone());
                    }
                }
                if matches!(result.cape, horizon_csl::horizon::state::Change::Clear)
                    || !game.settings.file.bool("modelPart_cape")
                {
                    mob.cape = None;
                }
            }
        }
    }
    // 宿主的帧内覆盖优先，刷新还原快照，不重复向其他模组请求皮肤。
    game.reapply_local_player_skin_override();
    if let Some(remote) = game.remote.as_mut() {
        remote.skins_revision = horizon_csl::horizon::state::commit_tab_revision(
            &remote.skins,
            remote.skins_revision,
            |id, location| {
                if diagnostics::enabled() {
                    diagnostics::tab_change(id, server_profiles::epoch(), location, verified.get(&id).copied());
                }
            },
        );
    }
    let view = game
        .remote
        .as_ref()
        .filter(|_| game.spectator())
        .map(|remote| {
            let camera = game.remote_camera_id();
            spectator::View {
                epoch: server_profiles::epoch(),
                observer: remote.profile,
                target: camera.map(|id| (id, remote.level_players.get(&(id as i32)).copied())),
                target_cape: camera
                    .and_then(|id| game.mobs.iter().find(|m| m.id == id))
                    .and_then(|m| m.cape.clone()),
                skins_revision: remote.skins_revision,
                listed: remote.listed.iter().copied().collect(),
            }
        });
    if SPECTATOR_VIEW.with_borrow_mut(|previous| {
        let changed = spectator::refresh(previous, view);
        if changed {
            diagnostics::spectator_view(previous.as_ref());
        }
        changed
    }) && game.spectator_gui.is_menu_active()
    {
        game.spectator_gui = Default::default();
    }
}
