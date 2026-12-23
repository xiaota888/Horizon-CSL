use super::tempfile;
use crate::{
    config::Config,
    error::Error,
    horizon::{head::HeadProfile, state::LoadResult},
    profile::resolver::Resolver,
};
use serde_json::json;
use std::sync::{Arc, atomic::AtomicBool};

#[test]
fn stage3_head_authlib_blank_retains_the_inline_property_and_safety_checks() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let root = tempfile::tempdir().unwrap();
    let resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let config = Config::default();
    let url = "https://textures.minecraft.net/texture/fixture";
    let payload = |id: u32, url: &str| {
        STANDARD.encode(
            json!({"profileId":format!("{id:032x}"),"textures":{"SKIN":{"url":url}}}).to_string(),
        )
    };
    let doc = |name: &str, value: &str| json!({"name":name,"id":[0,0,0,1],"properties":[{"name":"textures","value":value}]});
    let value = payload(1, url);
    for (input, expected) in [("Alice", "Alice"), ("", ""), (" ", "")] {
        let doc = doc(input, &value);
        let parsed = HeadProfile::parse_json(&doc.to_string());
        println!(
            "Authlib name {input:?}: inline profile parse = {}",
            parsed.is_ok()
        );
        let parsed = parsed.unwrap();
        let id = parsed.clone().identity().unwrap();
        assert_eq!((id.uuid, id.name.as_str()), (1, expected));
        assert_eq!(id.texture_property.as_deref(), Some(value.as_str()));
        let checked = resolver
            .validate_property(&config, Some(id.uuid), &parsed.property.unwrap(), || {
                panic!("unsigned property does not consult the key service")
            })
            .unwrap();
        assert_eq!(checked.skin.as_deref(), Some(url));
    }
    for name in ["  ", "\t", " Alice", "Alice ", "　"] {
        assert!(HeadProfile::parse(&doc(name, &value)).is_err(), "{name:?}");
    }
    for properties in [json!([]), json!([{"name":"other","value":"ignored"}])] {
        let parsed =
            HeadProfile::parse(&json!({"name":" ","id":[0,0,0,1],"properties":properties}))
                .unwrap();
        assert!(parsed.property.is_none() && parsed.identity().is_none());
    }
    assert!(
        HeadProfile::parse(&json!({"name":" "}))
            .unwrap()
            .identity()
            .is_none()
    );
    for invalid in [
        json!({"name":" ","id":[0,0,0]}),
        json!({"name":" ","properties":{}}),
        json!({"name":" ","properties":[{"name":"textures","value":42}]}),
        json!({"name":" ","properties":[{"name":"textures","value":"e30=","signature":null}]}),
    ] {
        assert!(HeadProfile::parse(&invalid).is_err());
    }
    let check = |doc| {
        let parsed = HeadProfile::parse(&doc).unwrap();
        resolver.server_property(&config, parsed.id, &parsed.property.unwrap())
    };
    assert!(matches!(
        check(doc(" ", "!not base64!")),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        check(doc(" ", &STANDARD.encode(b"{broken"))),
        Err(Error::Json(_))
    ));
    let mut signed = doc(" ", &value);
    signed["properties"][0]["signature"] = json!("invalid signature");
    assert!(matches!(check(signed), Err(Error::Security(_))));
    assert!(matches!(
        check(doc(" ", &payload(2, url))),
        Err(Error::Security(_))
    ));
    assert!(matches!(
        check(doc(" ", &payload(1, "https://untrusted.invalid/skin"))),
        Err(Error::Security(_))
    ));
    assert!(HeadProfile::parse(&json!(" ")).is_err());
}

#[test]
fn stage3_head_authlib_blank_keeps_two_rendered_heads_isolated() {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use std::io::Cursor;
    let png = |red| {
        let mut out = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(64, 64, image::Rgba([red, 50, 80, 255]))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    };
    let (address, fixture) = super::network_tests::responses(vec![
        ("200 OK\r\nCache-Control: max-age=600", png(21)),
        ("200 OK\r\nCache-Control: max-age=600", png(81)),
    ]);
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let mut config =
        Config::parse(r#"{"loadlist":[{"name":"Server","type":"GameProfile"}]}"#).unwrap();
    super::trust_local(&mut config, address);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    let mut locations = Vec::new();
    for (id, file, red) in [(1, "one", 21), (2, "two", 81), (1, "one", 21)] {
        let value = STANDARD.encode(
            json!({
                "profileId": format!("{id:032x}"),
                "textures": {"SKIN":{"url":format!("http://{address}/{file}.png")}}
            })
            .to_string(),
        );
        let head = HeadProfile::parse(&json!({"name":" ","id":[0,0,0,id],
            "properties":[{"name":"textures","value":value}]
        }))
        .unwrap();
        let identity = head.clone().identity().unwrap();
        let checked = resolver
            .validate_property_slots(
                &config,
                Some(identity.uuid),
                &head.property.unwrap(),
                || panic!("unsigned test head"),
            )
            .unwrap();
        let LoadResult::Textures((_, render)) = resolver.resolve_checked_for_render(
            &config,
            &identity.name,
            identity.uuid,
            Ok(&checked),
            None,
            identity.head,
        ) else {
            panic!("valid inline head {id} must render");
        };
        let texture = &render.slots[0].as_ref().unwrap().0.0;
        assert_eq!(&texture.rgba[..4], &[red, 50, 80, 255]);
        locations.push(texture.location.clone());
    }
    assert_ne!(locations[0], locations[1]);
    assert_eq!(locations[0], locations[2]);
    let requests = fixture.join().unwrap();
    assert!(requests[0].starts_with("GET /one.png ") && requests[1].starts_with("GET /two.png "));
    println!(
        "unnamed inline heads remained distinct after revisiting the first head: {requests:?}"
    );
}

#[test]
fn uuid_only_head_queries_only_public_candidates_and_checks_returned_id() {
    use crate::profile::resolver::parse_public_head;
    let uuid = 0x11111111_1111_4111_8111_111111111111;
    let offline = "11111111-1111-3111-8111-111111111111";
    assert!(
        HeadProfile::parse(&json!({"id":offline}))
            .unwrap()
            .identity()
            .is_none()
    );
    let id = HeadProfile::parse(&json!({"id":format!("{uuid:032x}")}))
        .unwrap()
        .identity()
        .unwrap();
    assert!(id.uuid_only_head());
    assert_eq!(id.uuid, uuid);
    let mut response = json!({"id":format!("{uuid:032x}"),"name":"Alice","properties":[
        {"name":"textures","value":"e30=","signature":"c2ln"}
    ]});
    let data = parse_public_head(response.to_string().as_bytes(), uuid)
        .unwrap()
        .unwrap();
    assert_eq!(data.name, "Alice");
    assert_eq!(data.textures.unwrap().signature.as_deref(), Some("c2ln"));
    assert!(matches!(
        parse_public_head(response.to_string().as_bytes(), uuid + 1),
        Err(Error::Security(_))
    ));
    assert!(parse_public_head(b"", uuid).unwrap().is_none());
    response["properties"] = json!([]);
    assert!(
        parse_public_head(response.to_string().as_bytes(), uuid)
            .unwrap()
            .unwrap()
            .textures
            .is_none()
    );
    response["properties"] = json!([{"name":"textures","value":"e30=","signature":123}]);
    assert!(parse_public_head(response.to_string().as_bytes(), uuid).is_err());
}

#[test]
fn head_profile_retains_identity_and_complete_signed_property() {
    let doc = json!({"name":"Alice","id":[-1,2,3,4],"properties":[
        {"name":"other","value":"x"},
        {"name":"textures","value":"e30=","signature":"c2ln"}
    ]});
    let profile = HeadProfile::parse(&doc).unwrap();
    let id = profile.identity().unwrap();
    assert!(id.head && !id.player);
    assert_eq!(id.name, "Alice");
    assert_eq!(id.uuid, 0xffffffff_00000002_00000003_00000004);
    assert_eq!(id.texture_property.as_deref(), Some("e30="));
    assert_eq!(id.texture_signature.as_deref(), Some("c2ln"));
    assert_eq!(
        HeadProfile::parse(&json!("Alice"))
            .unwrap()
            .identity()
            .unwrap()
            .name,
        "Alice"
    );
    let fixed = HeadProfile::parse(&json!({"id":"00000000000000000000000000000004",
        "properties":[{"name":"textures","value":"e30="}]}))
    .unwrap()
    .identity()
    .unwrap();
    assert_eq!(fixed.uuid, 4);
    assert!(fixed.name.is_empty());
}

#[test]
fn empty_and_malformed_head_components_never_become_unsigned_profiles() {
    assert!(HeadProfile::parse(&json!({})).unwrap().identity().is_none());
    for invalid in [
        json!({"id":[1,2,3,2147483648_i64]}),
        json!({"name":"../Alice"}),
        json!({"properties":{}}),
        json!({"properties":[{"name":"textures","value":"e30=","signature":null}]}),
        json!({"properties":[{"name":"textures","value":"e30="},{"name":"textures","value":"e30="}]}),
    ] {
        assert!(HeadProfile::parse(&invalid).is_err(), "{invalid}");
    }
}

#[test]
fn inline_object_profiles_keep_uuid_property_and_signature_isolated() {
    let parse = |name, uuid, value, signature| {
        let raw = json!({"name":name,"id":uuid,"properties":[
            {"name":"textures","value":value,"signature":signature}
        ]})
        .to_string();
        HeadProfile::parse_json(&raw).unwrap().identity().unwrap()
    };
    let alice = parse(
        "Alice",
        "00000000000000000000000000000001",
        "e30=",
        "YWxpY2U=",
    );
    let repeat = parse(
        "Alice",
        "00000000000000000000000000000001",
        "e30=",
        "YWxpY2U=",
    );
    let updated = parse(
        "Alice",
        "00000000000000000000000000000001",
        "e30=",
        "dXBkYXRlZA==",
    );
    let bob = parse("Bob", "00000000000000000000000000000002", "e30=", "Ym9i");
    assert_eq!(alice, repeat);
    assert_ne!(alice, updated);
    assert_ne!(alice, bob);
}

#[test]
fn head_public_key_failure_reaches_resolver_and_never_accepts_unverified_property() {
    let root = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(root.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let config = Config::parse(r#"{"loadlist":[{"name":"GameProfile","type":"GameProfile"},{"name":"Local","type":"Legacy","skin":"Alice.png"}]}"#).unwrap();
    let doc = json!({"name":"Alice","properties":[{"name":"textures","value":"e30=","signature":"c2ln"}]});
    let property = HeadProfile::parse(&doc).unwrap().property.unwrap();
    let result = resolver.validate_property(&config, Some(1), &property, || {
        Err(Error::Network("fixture key service offline".into()))
    });
    assert!(matches!(result, Err(Error::Network(_))));
    std::fs::write(root.path().join("Alice.png"), b"available").unwrap();
    let LoadResult::Textures(r) =
        resolver.resolve_server_result(&config, "Alice", 1, result.as_ref(), None)
    else {
        panic!("keys failure must fall back");
    };
    assert_eq!(r.profile.skin.as_deref(), Some("Alice.png"));
    assert!(!r.authoritative);
    std::fs::remove_file(root.path().join("Alice.png")).unwrap();
    assert!(matches!(
        resolver.resolve_server_result(&config, "Alice", 1, result.as_ref(), None),
        LoadResult::NetworkFailure(_)
    ));
    let mut invalid = property;
    invalid.signature = Some("bad base64".into());
    assert!(matches!(
        resolver.validate_property(&config, Some(1), &invalid, || panic!(
            "malformed signature must not fetch keys"
        )),
        Err(Error::Security(_))
    ));
}

#[test]
fn head_property_map_matches_unsigned_list_without_losing_identity() {
    let map = json!({"name":" ","id":[-1,2,3,4],"properties":{"other":["a"],"textures":["e30="]}});
    let list =
        json!({"name":" ","id":[-1,2,3,4],"properties":[{"name":"textures","value":"e30="}]});
    let identity = |doc| HeadProfile::parse(&doc).unwrap().identity().unwrap();
    let mapped = identity(map);
    let standard = identity(list);
    assert_eq!(mapped.uuid, standard.uuid);
    assert_eq!(mapped.texture_property, standard.texture_property);
    assert_eq!(mapped.texture_property.as_deref(), Some("e30="));
    assert_eq!(mapped.texture_signature, None);
    assert!(mapped.name.is_empty());
}

#[test]
fn head_property_map_rejects_ambiguous_or_malformed_data() {
    for properties in [
        json!({"textures":["one","two"]}),
        json!({"textures":[]}),
        json!({"textures":[{"value":"x","signature":"sig"}]}),
        json!({"textures":"x"}),
        json!({"textures":["x"],"other":vec!["";64]}),
        json!({"textures":["x".repeat(65537)]}),
    ] {
        assert!(HeadProfile::parse(&json!({"name":"Alex","properties":properties})).is_err());
    }
}

#[test]
fn empty_map_keeps_valid_identity_and_empty_unrelated_lists_do_not_mask_textures() {
    for doc in [
        json!({"name":"Alex","properties":{}}),
        json!({"name":"Alex","properties":{"other":[]}}),
        json!({"name":"Alex","properties":[]}),
    ] {
        let identity = HeadProfile::parse(&doc).unwrap().identity().unwrap();
        assert_eq!(identity.name, "Alex");
        assert!(identity.texture_property.is_none());
    }
    let uuid = HeadProfile::parse(&json!({"id":[0,0,0,7],"properties":{}})).unwrap();
    assert_eq!(uuid.id, Some(7));
    let inline = HeadProfile::parse(&json!({"properties":{"other":[],"textures":["e30="]}})).unwrap();
    assert_eq!(inline.property.unwrap().value, "e30=");
}

#[test]
fn merged_inline_batches_resolve_tail_and_clear_conflicting_aliases() {
    use crate::horizon::head::inline_faces;
    for size in [128, 129, 256, 320] {
        let mut rows: Vec<_> = (0..size).map(|i| (i as u128, format!("Alex{i}"))).collect();
        if size > 128 {
            rows[128] = (0, "aLeX0".to_string());
        }
        for _ in 0..2 {
            let faces = inline_faces(&rows, |(id, name)| (*id, Some(name), format!("skin/{name}")));
            let expected = if size > 128 { "" } else { "skin/Alex0" };
            assert_eq!(faces["name:alex0"], expected);
            assert_eq!(faces[&format!("id:{:032x}", 0)], expected);
            if size > 129 {
                assert_eq!(faces[&format!("name:alex{}", size - 1)], format!("skin/Alex{}", size - 1));
            }
            rows.reverse();
        }
    }
}

#[test]
fn bounded_head_writer_rejects_oversize_without_poisoning_next_parse() {
    use crate::horizon::head::parse_bounded;
    let parse = |doc: serde_json::Value| parse_bounded(|dst| serde_json::to_writer(dst, &doc).is_ok());
    assert!(parse(json!({"name":"Alex","other":"x".repeat(100_000)})).is_none());
    assert_eq!(parse(json!("Alex")).unwrap().name.as_deref(), Some("Alex"));
}

#[test]
fn loader_agent_matches_manifest_target() {
    let manifest = include_str!("../../horizon-mod.toml");
    let target = manifest.lines().find_map(|s| s.strip_prefix("horizon = ")).unwrap().trim_matches('"');
    assert_eq!(crate::network::user_agent(Some("{MOD_LOADER_VERSION}")), &target[..7]);
}

#[test]
fn repeated_oversize_head_skips_conversion_but_updated_value_is_reparsed() {
    let mut cache = crate::horizon::head::RejectedHeads::default();
    let mut doc = json!({"name":"Alex","extra":"x".repeat(100_000)});
    assert!(cache.parse(&doc, |dst| serde_json::to_writer(dst, &doc).is_ok()).is_none());
    assert!(cache.parse(&doc, |_| panic!("repeated conversion")).is_none());
    doc["extra"] = json!("small");
    let parsed = cache.parse(&doc, |dst| serde_json::to_writer(dst, &doc).is_ok()).unwrap();
    assert_eq!(parsed.name.as_deref(), Some("Alex"));
}
