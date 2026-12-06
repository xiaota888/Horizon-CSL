use crate::{
    profile::{Model, Profile},
    provider,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

#[test]
fn compat11_gson_provider_scalars_preserve_ids_and_wynntils_flags() {
    let custom = provider::parse_custom(
        "local/",
        &json!({"errno":"0.0","skin":42,"textures":{"slim":1234,"cape":987}}),
    )
    .unwrap();
    assert_eq!(custom.skin.as_deref(), Some("local/textures/1234"));
    assert_eq!(custom.model, Model::Slim);
    assert_eq!(custom.cape.as_deref(), Some("local/textures/987"));
    let uni = provider::parse_uni(
        "local/",
        &json!({"skins":{"slim":123},"model_preference":["slim"],"cape":456}),
    )
    .unwrap();
    assert_eq!(uni.skin.as_deref(), Some("local/textures/123"));
    assert_eq!(uni.cape.as_deref(), Some("local/textures/456"));
    let wynntils = provider::parse_wynntils(
        &json!({"user":{"cosmetics":{"hasCape":"TrUe","hasElytra":"false","texture":"aGVsbG8"}}}),
    )
    .unwrap();
    assert_eq!(
        wynntils.cape.as_deref(),
        Some("data:image/png;base64,aGVsbG8")
    );
    assert!(wynntils.elytra.is_none());
}

#[test]
fn compat11_malformed_profile_fields_are_never_authoritative_absence() {
    for value in [
        json!({"errno":"57"}),
        json!({"errno":[]}),
        json!({"skins":[]}),
        json!({"textures":{"slim":[]}}),
        json!({"skin":{}}),
    ] {
        assert!(provider::parse_custom("local/", &value).is_err(), "{value}");
    }
    assert!(provider::parse_uni("local/", &json!({"model_preference":{}})).is_err());
    assert!(provider::parse_textures(&json!({"SKIN":{"url":17}})).is_err());
    assert!(provider::parse_capes(&json!({"cape_url":[]})).is_err());
    assert!(provider::parse_wynntils(&json!({"user":{"cosmetics":[]}})).is_err());
    assert!(provider::parse_game_profile(&json!([{"name":"textures","value":17}])).is_err());
    assert!(
        provider::parse_custom("local/", &json!({"errno":null,"skins":null}))
            .unwrap()
            .empty()
    );
    assert!(
        provider::parse_textures(&json!({"SKIN":null,"CAPE":null}))
            .unwrap()
            .empty()
    );
}

#[test]
fn customskin_merge_order_and_model_preference_are_preserved() {
    let p = provider::parse_custom(
        "https://example.org/csl/",
        &json!({
        "skin":"old","skins":{"slim":"s","default":"d"},
        "textures":{"cape":"c","elytron":"e","slim":"new"}}),
    )
    .unwrap();
    assert_eq!(
        p.skin.as_deref(),
        Some("https://example.org/csl/textures/new")
    );
    assert_eq!(p.model, Model::Slim);
    assert_eq!(
        p.cape.as_deref(),
        Some("https://example.org/csl/textures/c")
    );
    assert_eq!(
        p.elytra.as_deref(),
        Some("https://example.org/csl/textures/e")
    );
}
#[test]
fn uniskin_requires_ordered_model_preference() {
    let json = json!({"skins":{"default":"d","slim":"s"},"model_preference":["unknown","slim","default"],"cape":"c"});
    assert_eq!(
        provider::parse_uni("root/", &json).unwrap().model,
        Model::Slim
    );
    let no_order = json!({"skins":{"default":"d"}});
    assert!(
        provider::parse_uni("root/", &no_order)
            .unwrap()
            .skin
            .is_none()
    );
}
#[test]
fn elyby_and_server_gameprofile_parse_real_payloads() {
    let textures = json!({"SKIN":{"url":"https://example.org/s","metadata":{"model":"slim"}},"CAPE":{"url":"https://example.org/c"},"ELYTRA":{"url":"https://example.org/e"}});
    let p = provider::parse_textures(&textures).unwrap();
    assert_eq!(p.model, Model::Slim);
    let properties = json!([{"name":"unrelated","value":"x"},{"name":"textures","value":STANDARD.encode(json!({"textures":textures}).to_string())}]);
    assert_eq!(provider::parse_game_profile(&properties).unwrap(), p);
    assert!(
        provider::parse_game_profile(&json!([{"name":"textures","value":"@invalid"}])).is_err()
    );
}

#[test]
fn texture_properties_honor_only_explicit_auto_model_detection() {
    let id = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5;
    for (metadata, expected) in [
        (json!(null), Model::Classic),
        (json!({}), Model::Classic),
        (json!({"model":"slim"}), Model::Slim),
        (json!({"model":"auto"}), Model::Auto),
        (json!({"model":"unknown"}), Model::Classic),
    ] {
        let textures = json!({
            "SKIN":{"url":"https://textures.minecraft.net/texture/abc","metadata":metadata},
            "CAPE":{"url":"https://textures.minecraft.net/texture/def"}
        });
        let profile = provider::parse_textures(&textures).unwrap();
        assert_eq!(profile.model, expected, "ElyBy metadata: {metadata}");
        let payload = json!({"profileId":format!("{id:032x}"),"textures":textures});
        let property = crate::profile::Property {
            name: "textures".into(),
            value: STANDARD.encode(payload.to_string()),
            signature: None,
        };
        assert_eq!(provider::property_profile(&property, id).unwrap(), profile);
    }
}
#[test]
fn minecraftcapes_and_wynntils_use_their_distinct_formats() {
    assert_eq!(
        provider::parse_capes(&json!({"cape_url":"https://example.org/cape"}))
            .unwrap()
            .cape
            .as_deref(),
        Some("https://example.org/cape")
    );
    let p = provider::parse_wynntils(
        &json!({"user":{"cosmetics":{"hasCape":false,"hasElytra":true,"texture":"aGVsbG8="}}}),
    )
    .unwrap();
    assert_eq!(p.elytra.as_deref(), Some("data:image/png;base64,aGVsbG8="));
    assert!(p.cape.is_none());
}
#[test]
fn partial_profiles_fill_missing_fields_and_never_override_first_source() {
    let mut first = Profile {
        skin: Some("first".into()),
        model: Model::Slim,
        ..Profile::default()
    };
    first.mix(Profile {
        skin: Some("second".into()),
        cape: Some("c".into()),
        elytra: Some("e".into()),
        ..Profile::default()
    });
    assert_eq!(first.skin.as_deref(), Some("first"));
    assert_eq!(first.model, Model::Slim);
    assert!(first.full());
}
#[test]
fn mojang_uuid_accepts_compact_and_hyphenated_without_replacing_identity() {
    assert_eq!(
        provider::uuid("069a79f444e94726a5befca90e38aaf5").unwrap(),
        provider::uuid("069a79f4-44e9-4726-a5be-fca90e38aaf5").unwrap()
    );
    assert!(provider::uuid("not-an-id").is_err());
}
