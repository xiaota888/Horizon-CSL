// SPDX-License-Identifier: GPL-3.0-only
//! Run with the same Horizon protocol crate as the f1bb66f client.
use base64::{Engine, engine::general_purpose::STANDARD};
use horizon_csl::{
    config::Config,
    error::Error,
    horizon::{server_profiles as roster, state::LoadResult},
    profile::resolver::Resolver,
    provider,
    security::Purpose,
    texture,
};
use horizon_protocol::{
    buf::{Codec, Reader, Writer},
    packets::{
        login::Property,
        play::{PlayerInfo, PlayerInfoRemove, PlayerInfoUpdate},
    },
    rsa::{RsaPublicKey, SignatureHash},
};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

fn profile(path: &Path) -> PlayerInfo {
    let input: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let property = input["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "textures")
        .unwrap();
    PlayerInfo {
        uuid: provider::uuid(input["id"].as_str().unwrap()).unwrap(),
        name: Some(input["name"].as_str().unwrap().into()),
        properties: vec![Property {
            name: "textures".into(),
            value: property["value"].as_str().unwrap().into(),
            signature: Some(property["signature"].as_str().unwrap().into()),
        }],
        latency: Some(5),
        ..Default::default()
    }
}

fn update(table: &mut roster::ProfileTable, actions: u8, entries: Vec<PlayerInfo>) {
    let mut writer = Writer::new();
    PlayerInfoUpdate::write(&PlayerInfoUpdate { actions, entries }, &mut writer);
    let decoded = PlayerInfoUpdate::read(&mut Reader::new(&writer.data)).unwrap();
    for row in decoded.entries {
        table.update(
            decoded.actions,
            row.uuid,
            row.name.as_deref().unwrap_or_default(),
            row.properties
                .into_iter()
                .map(|property| roster::Property {
                    name: property.name,
                    value: property.value,
                    signature: property.signature,
                })
                .collect(),
        );
    }
}

fn remove(table: &mut roster::ProfileTable, id: u128) {
    let mut writer = Writer::new();
    PlayerInfoRemove::write(&PlayerInfoRemove { uuids: vec![id] }, &mut writer);
    for uuid in PlayerInfoRemove::read(&mut Reader::new(&writer.data))
        .unwrap()
        .uuids
    {
        table.remove(uuid);
    }
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(
        args.len(),
        3,
        "pass two public Mojang profile JSON files and a private cache path"
    );
    let a = profile(Path::new(&args[0]));
    let b = profile(Path::new(&args[1]));
    assert_ne!(a.uuid, b.uuid);
    assert_ne!(a.name, b.name);
    provider::install_signature_verifier(|der, value, signature| {
        RsaPublicKey::from_der(der)
            .is_ok_and(|key| key.verify(SignatureHash::Sha1, value, signature))
    });
    let cancel = Arc::new(AtomicBool::new(false));
    let mut resolver = Resolver::new((&args[2]).into(), cancel.clone()).unwrap();
    let config = Config::parse(r#"{"enableLocalProfileCache":true,"loadlist":[{"name":"GameProfile","type":"GameProfile"}]}"#).unwrap();
    let mut table = roster::ProfileTable::default();
    update(&mut table, roster::ADD_PLAYER | 16, vec![a.clone()]);
    let first = table.get(a.uuid).unwrap();
    update(&mut table, roster::ADD_PLAYER | 16, vec![b.clone()]);
    let other = table.get(b.uuid).unwrap();
    assert_eq!(table.get(a.uuid).unwrap(), first);
    let resolve = |resolver: &mut Resolver, player: &PlayerInfo, snapshot: &roster::Snapshot| {
        let announced = snapshot.property.as_ref().unwrap();
        assert_eq!(announced.signature, player.properties[0].signature);
        let parsed = resolver
            .server_property(&config, Some(player.uuid), announced)
            .unwrap();
        let name = player.name.as_deref().unwrap();
        let LoadResult::Textures(answer) =
            resolver.resolve_server_result(&config, name, player.uuid, Ok(&parsed), None)
        else {
            panic!("validated property should resolve");
        };
        let url = answer.profile.skin.unwrap();
        let png = resolver
            .bytes_for(&url, &config, None, Purpose::ServerTexture)
            .unwrap();
        let rgba = texture::skin(texture::decode(&png).unwrap(), true).unwrap();
        (url, rgba, parsed.cape.is_some())
    };
    let skin_a = resolve(&mut resolver, &a, &first);
    let skin_b = resolve(&mut resolver, &b, &other);
    assert_ne!(skin_a.0, skin_b.0);
    assert_ne!(skin_a.1, skin_b.1);
    assert_eq!(resolve(&mut resolver, &a, &first), skin_a);

    let property = first.property.clone().unwrap();
    let mut bad_signature = property.clone();
    let mut bytes = STANDARD
        .decode(bad_signature.signature.as_deref().unwrap())
        .unwrap();
    bytes[0] ^= 1;
    bad_signature.signature = Some(STANDARD.encode(bytes));
    let mut bad_value = property.clone();
    bad_value.value.push('A');
    for p in [&bad_signature, &bad_value] {
        assert!(matches!(
            resolver.server_property(&config, Some(a.uuid), p),
            Err(Error::Security(_))
        ));
    }
    assert!(matches!(
        resolver.server_property(&config, Some(b.uuid), &property),
        Err(Error::Security(_))
    ));
    let malicious = roster::Property {
        name: "textures".into(),
        signature: None,
        value: STANDARD
            .encode(br#"{"textures":{"SKIN":{"url":"https://untrusted.invalid/texture"}}}"#),
    };
    assert!(matches!(
        resolver.server_property(&config, None, &malicious),
        Err(Error::Security(_))
    ));
    let mut no_textures = a.clone();
    no_textures.properties.clear();
    update(&mut table, roster::ADD_PLAYER, vec![no_textures]);
    assert!(table.get(a.uuid).unwrap().property.is_none());
    assert_eq!(table.get(b.uuid).unwrap(), other);
    remove(&mut table, a.uuid);
    assert!(table.get(a.uuid).is_none());
    update(&mut table, roster::ADD_PLAYER, vec![a.clone()]);
    assert_ne!(table.get(a.uuid).unwrap().revision, first.revision);
    table.world_changed();
    assert!(table.get(a.uuid).is_some());
    assert_ne!(table.get(a.uuid).unwrap().epoch, first.epoch);
    table.login();
    assert_eq!(table.len(), 0);
    cancel.store(true, Ordering::Release);
    assert!(matches!(
        resolver.server_property(&config, Some(a.uuid), &property),
        Err(Error::Cancelled)
    ));

    println!(
        "{}",
        json!({"profiles":2,"distinct_uuids":2,"valid_mojang_rsa_sha1":2,
        "invalid_rejected":4,"simulated_players":2,"skin_urls_distinct":true,
        "skin_pixels_distinct":true,"profiles_with_cape":usize::from(skin_a.2)+usize::from(skin_b.2),
        "codec":"f1bb66f PlayerInfoUpdate/PlayerInfoRemove", "lifecycle":["join","replace","remove","rejoin","dimension","login","cancel"]})
    );
}
