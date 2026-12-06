use crate::{
    horizon::{
        server_profiles::{ADD_PLAYER, ProfileTable, Property},
        state::{Change, LoadResult, PlayerState},
    },
    security::{HostTrust, Policy, Purpose},
};

#[test]
fn revision_head_return_complete_lifecycle_uses_final_map_and_consumes_snapshot() {
    use crate::horizon::state::{begin_revision, finish_revision};
    let skins = || vec![(1, "a".into()), (2, "b".into())];
    begin_revision(skins(), 10);
    // vanilla 临时清空并递增；CSL 还原同一张表，最终 revision 不变化。
    assert_eq!(
        finish_revision(vec![(2, "b".into()), (1, "a".into())], 11),
        10
    );
    assert_eq!(finish_revision(vec![], 99), 99); // snapshot 已消费
    begin_revision(skins(), 10);
    assert_eq!(
        finish_revision(vec![(1, "changed".into()), (2, "b".into())], 11),
        11
    );
    begin_revision(skins(), 11);
    assert_eq!(finish_revision(vec![(1, "a".into())], 11), 12); // Remove
    begin_revision(vec![(1, "a".into())], 12);
    assert_eq!(finish_revision(skins(), 13), 13); // 重新加入
    begin_revision(skins(), 13);
    assert_eq!(finish_revision(skins(), 13), 13); // 失败 Keep
    begin_revision(skins(), u64::MAX);
    assert_eq!(finish_revision(vec![], 0), 0);
    begin_revision(vec![], 0);
    assert_eq!(finish_revision(skins(), 1), 1); // Login 后新世界
}

#[test]
fn tab_skin_slots_isolate_refresh_failure_remove_and_rejoin_by_uuid() {
    use crate::horizon::{
        Texture,
        state::{begin_revision, finish_revision, update_tab_skin},
    };
    let skin = |location: &str| {
        Change::Set(Texture {
            hd: None,
            animation: None,
            location: location.into(),
            rgba: Default::default(),
            elytra_pixels: false,
        })
    };
    let mut skins = std::collections::HashMap::new();
    let snapshot = |skins: &std::collections::HashMap<u128, String>| {
        skins.iter().map(|(id, key)| (*id, key.clone())).collect()
    };
    begin_revision(snapshot(&skins), 0);
    assert!(update_tab_skin(&mut skins, 1, &skin("a")));
    assert!(update_tab_skin(&mut skins, 2, &skin("b")));
    assert_eq!(finish_revision(snapshot(&skins), 2), 1);
    begin_revision(snapshot(&skins), 1);
    assert!(!update_tab_skin(&mut skins, 1, &Change::Keep));
    assert!(!update_tab_skin(&mut skins, 2, &skin("b")));
    assert_eq!(finish_revision(snapshot(&skins), 1), 1);
    assert!(update_tab_skin(&mut skins, 1, &Change::Clear));
    assert!(!skins.contains_key(&1));
    assert_eq!(skins.get(&2).map(String::as_str), Some("b"));
    assert!(update_tab_skin(&mut skins, 1, &skin("new")));
    assert_eq!(skins.get(&1).map(String::as_str), Some("new"));
}
#[test]
fn failures_retain_confirmed_absence_clears_and_identity_change_invalidates() {
    let mut state = PlayerState::<String>::default();
    state.apply(LoadResult::Textures([
        Change::Set("skin".into()),
        Change::Set("cape".into()),
        Change::Clear,
    ]));
    state.apply(LoadResult::NetworkFailure("offline".into()));
    assert_eq!(state.slots[0].as_ref(), Some(&"skin".into()));
    state.apply(LoadResult::ProfileFailure("bad json".into()));
    assert_eq!(state.slots[1].as_ref(), Some(&"cape".into()));
    state.apply(LoadResult::Textures([
        Change::Keep,
        Change::Clear,
        Change::Keep,
    ]));
    assert!(state.slots[1].is_none());
    state.apply(LoadResult::NoTextures);
    assert!(state.slots.iter().all(Option::is_none));
}
#[test]
fn packet_reducer_retains_signature_observes_add_only_and_handles_rejoin() {
    let mut table = ProfileTable::default();
    let epoch = table.epoch();
    let property = Property {
        name: "textures".into(),
        value: "A".into(),
        signature: Some("signature".into()),
    };
    table.update(ADD_PLAYER, 1, "Alice", vec![property.clone()]);
    let first = table.get(1).unwrap();
    assert_eq!(first.property, Some(property));
    table.update(16, 1, "", vec![]);
    assert_eq!(table.get(1).unwrap(), first);
    table.update(ADD_PLAYER, 1, "Alice", vec![]);
    assert!(table.get(1).unwrap().property.is_none());
    assert_ne!(table.get(1).unwrap().revision, first.revision);
    table.remove(1);
    assert!(table.get(1).is_none());
    table.update(ADD_PLAYER, 1, "Alice", vec![]);
    assert_ne!(table.get(1).unwrap().revision, first.revision);
    table.login();
    assert!(table.get(1).is_none());
    assert_ne!(table.epoch(), epoch);
}
#[test]
fn server_urls_require_exact_trust_and_never_inherit_provider_trust() {
    let p = Policy::default();
    assert!(
        p.validate(
            "https://textures.minecraft.net/texture/abc",
            Purpose::ServerTexture
        )
        .is_ok()
    );
    for url in [
        "http://example.org/a",
        "https://127.0.0.1/a",
        "https://[::1]/a",
        "https://169.254.169.254/a",
        "https://192.168.1.1/a",
        "https://textures.minecraft.net.evil.org/a",
        "https://user:pass@textures.minecraft.net/a",
        "file:///secret",
    ] {
        assert!(p.validate(url, Purpose::ServerTexture).is_err(), "{url}");
    }
    let mut p = p;
    p.trusted_hosts.push(HostTrust {
        host: "skins.example.org".into(),
        ports: vec![443],
        server_textures: true,
        ..Default::default()
    });
    assert!(
        p.validate("https://skins.example.org/skin", Purpose::ServerTexture)
            .is_ok()
    );
    assert!(
        p.validate(
            "https://skins.example.org:8443/skin",
            Purpose::ServerTexture
        )
        .is_err()
    );
    assert!(
        p.validate("https://sub.skins.example.org/skin", Purpose::ServerTexture)
            .is_err()
    );
}
