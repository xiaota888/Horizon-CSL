use crate::horizon::{Identity, server_profiles};
#[test]
fn raw_texture_snapshot_is_bounded_replaced_removed_and_cleared() {
    let mut table = server_profiles::ProfileTable::default();
    let props = |value: &str| {
        vec![server_profiles::Property {
            name: "textures".into(),
            value: value.into(),
            signature: None,
        }]
    };
    table.update(1, 1, "Alice", props("old"));
    assert_eq!(table.get(1).unwrap().property.unwrap().value, "old");
    table.update(1, 1, "Alice", props("new"));
    assert_eq!(table.get(1).unwrap().property.unwrap().value, "new");
    table.update(1, 1, "Alice", vec![]);
    assert!(table.get(1).unwrap().property.is_none());
    table.update(1, 2, "Bob", props(&"x".repeat(65537)));
    assert_eq!(
        table.get(2).unwrap().property.unwrap().value,
        "!oversize-property"
    );
    for id in 0..700 {
        table.update(1, id, "Player", props("value"));
    }
    assert!(table.len() <= 512);
    table.remove(699);
    assert!(table.get(699).is_none());
    table.login();
    assert_eq!(table.len(), 0);
    // 回调只复制原始数据；无效 base64 不在游戏线程解码。
    let id = Identity::new(1, "Alice".into())
        .texture_property(Some("invalid-base64"))
        .unwrap();
    assert_eq!(id.texture_property.as_deref(), Some("invalid-base64"));
}
#[test]
fn multi_entry_player_updates_preserve_independent_signed_properties() {
    use crate::horizon::server_profiles::{ADD_PLAYER, ProfileTable, Property};
    let mut table = ProfileTable::default();
    let signed = |value: &str| Property {
        name: "textures".into(),
        value: value.into(),
        signature: Some("signature".into()),
    };
    table.update(ADD_PLAYER | 8, 1, "Alice", vec![signed("alice")]);
    table.update(ADD_PLAYER, 2, "Bob", vec![signed("bob")]);
    let alice = table.get(1).unwrap();
    let bob = table.get(2).unwrap();
    table.update(ADD_PLAYER, 1, "Alice", vec![signed("alice")]);
    table.update(8, 2, "", vec![]);
    assert_eq!(table.get(1).unwrap(), alice);
    assert_eq!(table.get(2).unwrap(), bob);
    table.update(ADD_PLAYER, 1, "Alice", vec![]);
    assert!(table.get(1).unwrap().property.is_none());
    assert_eq!(table.get(2).unwrap(), bob);
    table.remove(1);
    table.update(ADD_PLAYER, 1, "Alice", vec![signed("alice")]);
    assert_ne!(table.get(1).unwrap().revision, alice.revision);
    table.login();
    assert_eq!(table.len(), 0);
    assert_ne!(table.epoch(), bob.epoch);
}
