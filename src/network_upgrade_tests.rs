// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::test_suite::{network_tests::responses, tempfile, trust_local};
use std::net::SocketAddr;

const OLD: &str = "Horizon-CSL/0.2.8 (Minecraft/26.3; CSL/15.1; Rust)";
const OLD_AGE_ZERO: &str = "200 OK\r\nCache-Control: max-age=0\r\nETag: \"old\"";
const UNAVAILABLE: &str = "503 Service Unavailable";

fn transport(root: &std::path::Path, endpoint: SocketAddr, purpose: Purpose) -> Http {
    let mut config = crate::config::Config::default();
    trust_local(&mut config, endpoint);
    config.horizon_security.trusted_hosts[0].server_textures = true;
    Http::new(root.into(), Arc::new(AtomicBool::new(false)))
        .unwrap()
        .with_policy(Policy::for_config(&config), purpose)
}

fn png(height: u32, red: u8) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(64, height, image::Rgba([red, 68, 90, 255]))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

fn validate(path: &str, bytes: &[u8]) -> Result<Vec<u8>> {
    if path.ends_with(".png") {
        crate::texture::decode(bytes)?;
    } else {
        serde_json::from_slice::<serde_json::Value>(bytes)?;
    }
    Ok(bytes.to_vec())
}

fn get(http: &Http, path: &str, url: &str, agent: Option<&str>) -> Result<(Vec<u8>, HttpProof)> {
    match path {
        "/profile" => http.fetch_profile(url, None, agent, false, |b| validate(path, b)),
        "/cape.png.mcmeta" => http
            .fetch_metadata(url, agent, false)
            .map(|(b, proof)| (b.to_vec(), proof)),
        _ => http.fetch_texture(url, agent, false, true, |b| validate(path, b)),
    }
}

#[test]
fn frozen_028_get_cache_recovers_each_scope_on_503_and_revalidates_on_304() {
    for (path, body) in [
        ("/profile", br#"{"skin": "fixture"}"#.to_vec()),
        ("/skin.png", png(64, 1)),
        ("/cape.png", png(64, 2)),
        ("/elytra.png", png(32, 3)),
        (
            "/cape.png.mcmeta",
            br#"{"animation":{"frames":[1,0]}}"#.to_vec(),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (endpoint, server) = responses(vec![
            (OLD_AGE_ZERO, body.clone()),
            (UNAVAILABLE, vec![]),
            (UNAVAILABLE, vec![]),
            ("304 Not Modified\r\nCache-Control: max-age=600", vec![]),
        ]);
        let url = format!("http://{endpoint}{path}");
        let open = || transport(dir.path(), endpoint, Purpose::Provider);
        let (seed, proof) = get(&open(), path, &url, Some(OLD)).unwrap();
        assert_eq!(seed, body);
        assert!(matches!(proof, HttpProof::Verified { version: 1, .. }));
        let old_file = std::fs::read_dir(dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let original = std::fs::read(&old_file).unwrap();
        let fallback = get(&open(), path, &url, None);
        println!(
            "{path} 0.2.8 cache {:?}; first 0.2.9 recovery: {}",
            old_file.file_name(),
            fallback
                .as_ref()
                .map(|_| "cached body".to_owned())
                .unwrap_or_else(|e| e.to_string())
        );
        let (value, proof) = fallback.unwrap();
        assert_eq!(
            value, body,
            "{path}: 503 should recover the original response after restart"
        );
        assert!(proof.allowed(&open().policy, Purpose::Provider));
        assert_eq!(std::fs::read(&old_file).unwrap(), original);
        assert_eq!(get(&open(), path, &url, None).unwrap().0, body);
        assert_eq!(get(&open(), path, &url, None).unwrap().0, body);
        assert_eq!(std::fs::read(&old_file).unwrap(), original);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        let requests = server.join().unwrap();
        for (i, raw) in requests.iter().enumerate() {
            println!("{path} wire #{i}: {:?}", raw);
        }
        assert!(requests[0].contains(OLD));
        for raw in &requests[1..] {
            assert!(raw.contains(&user_agent(None)));
            assert!(raw.to_ascii_lowercase().contains("if-none-match: \"old\""));
        }
    }
}

#[test]
fn frozen_028_get_cache_respects_custom_agents_and_scope() {
    let dir = tempfile::tempdir().unwrap();
    let (endpoint, server) = responses(vec![
        (OLD_AGE_ZERO, png(64, 1)),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
    ]);
    let url = format!("http://{endpoint}/skin.png");
    let open = || transport(dir.path(), endpoint, Purpose::Provider);
    let literal_old = format!("Site {OLD}");
    let literal_new = format!("Site {}", user_agent(None));
    get(&open(), "/skin.png", &url, Some(&literal_old)).unwrap();
    let custom = get(&open(), "/skin.png", &url, Some(&literal_new));
    let wrong_purpose = get(
        &transport(dir.path(), endpoint, Purpose::ServerTexture),
        "/skin.png",
        &url,
        Some(&literal_old),
    );
    let wrong_scope =
        open().fetch_profile(&url, None, Some(&literal_old), false, |b| Ok(b.to_vec()));
    let requests = server.join().unwrap();
    for raw in &requests {
        println!("isolated request: {:?}", raw);
    }
    assert!(
        matches!(custom, Err(Error::Network(_))),
        "custom literal UA matched another UA"
    );
    assert!(matches!(wrong_purpose, Err(Error::Network(_))));
    assert!(matches!(wrong_scope, Err(Error::Network(_))));
    assert!(
        requests
            .iter()
            .all(|raw| !raw.to_ascii_lowercase().contains("if-none-match"))
    );
}

#[test]
fn frozen_028_candidates_still_require_current_route_proof_and_never_feed_post() {
    for condition in [
        "no-version",
        "no-route",
        "revoked-hop",
        "other-provider",
        "post",
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (endpoint, server) = responses(vec![
            (OLD_AGE_ZERO, br#"{"body":"frozen"}"#.to_vec()),
            (UNAVAILABLE, vec![]),
            (UNAVAILABLE, vec![]),
            (
                "200 OK\r\nCache-Control: max-age=600",
                br#"{"body":"fresh"}"#.to_vec(),
            ),
        ]);
        let open = || transport(dir.path(), endpoint, Purpose::Provider);
        let url = format!("http://{endpoint}/profile");
        get(&open(), "/profile", &url, Some(OLD)).unwrap();
        let path = std::fs::read_dir(dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mut legacy: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let mut upgraded = open();
        if condition == "no-version" {
            legacy.as_object_mut().unwrap().remove("route_rules");
        }
        if condition == "no-route" {
            legacy.as_object_mut().unwrap().remove("route");
        }
        if condition == "revoked-hop" {
            let retired = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            legacy["route"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!({
                    "url":format!("http://{}", retired.local_addr().unwrap()), "private":true,
                }));
        }
        if condition == "other-provider" {
            upgraded
                .policy
                .provider_hosts
                .push("fixture.invalid".into());
        }
        let bytes = serde_json::to_vec(&legacy).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let fetch = || {
            upgraded.fetch_profile(
                &url,
                (condition == "post").then_some(r#"{"name":"Alice"}"#),
                None,
                false,
                |b| validate("/profile", b),
            )
        };
        assert!(matches!(fetch(), Err(Error::Network(_))), "{condition}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(fetch().unwrap().0, br#"{"body":"fresh"}"#);
        let requests = server.join().unwrap();
        for raw in &requests {
            println!("{condition} wire: {:?}", raw);
        }
        if condition == "post" {
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert!(requests[1..].iter().all(|raw| raw.starts_with("POST ")));
        } else {
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        }
        assert!(
            requests[1..]
                .iter()
                .all(|raw| !raw.to_ascii_lowercase().contains("if-none-match"))
        );
    }
}

#[test]
fn frozen_028_default_agent_placeholder_reuses_only_the_same_template() {
    let dir = tempfile::tempdir().unwrap();
    let body = png(64, 9);
    let (endpoint, server) = responses(vec![
        (OLD_AGE_ZERO, body.clone()),
        (UNAVAILABLE, vec![]),
        (UNAVAILABLE, vec![]),
    ]);
    let open = || transport(dir.path(), endpoint, Purpose::Provider);
    let url = format!("http://{endpoint}/skin.png");
    let old = format!("Site {OLD} addon");
    get(&open(), "/skin.png", &url, Some(&old)).unwrap();
    assert_eq!(
        get(
            &open(),
            "/skin.png",
            &url,
            Some("Site {DEFAULT_USER_AGENT} addon")
        )
        .unwrap()
        .0,
        body
    );
    let wire = server.join().unwrap();
    assert!(wire[1].contains(&format!("Site {} addon", user_agent(None))));
    assert!(wire[1].to_ascii_lowercase().contains("if-none-match"));
}
