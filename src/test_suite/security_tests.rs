use super::tempfile;
use crate::{
    config::Config,
    error::Error,
    horizon::state::{LoadResult, revision_for},
    network::Http,
    profile::{Profile, resolver::Resolver},
    security::{HostTrust, Policy, Purpose, public_ip},
};
use std::{
    io::Write,
    net::TcpListener,
    sync::{Arc, atomic::AtomicBool},
};
#[test]
fn redirects_are_validated_before_target_socket_is_opened() {
    let target = TcpListener::bind("127.0.0.1:0").unwrap();
    target.set_nonblocking(true).unwrap();
    let destination = target.local_addr().unwrap();
    let (address, server) = super::http_fixture::Server::start(1, move |_, s| {
        super::http_fixture::request(s);
        write!(s,"HTTP/1.1 302 Found\r\nLocation: http://{destination}/secret\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    let dir = tempfile::tempdir().unwrap();
    let mut c = Config::default();
    super::trust_local(&mut c, address);
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false)))
        .unwrap()
        .with_policy(Policy::for_config(&c), Purpose::Provider);
    assert!(matches!(
        http.fetch(&format!("http://{address}/start"), None, None, 30, false),
        Err(crate::error::Error::Security(_))
    ));
    server.join().unwrap();
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
#[test]
fn unsafe_ip_families_and_dns_answers_are_denied_unless_exactly_trusted() {
    for ip in [
        "127.0.0.1",
        "10.0.0.1",
        "172.16.0.1",
        "192.168.1.1",
        "100.64.0.1",
        "169.254.169.254",
        "0.0.0.0",
        "224.0.0.1",
        "192.0.2.1",
        "198.51.100.1",
        "203.0.113.1",
        "::1",
        "::ffff:127.0.0.1",
        "fc00::1",
        "fe80::1",
        "64:ff9b::7f00:1",
        "2002:7f00:1::1",
        "2001:db8::1",
    ] {
        assert!(!public_ip(ip.parse().unwrap()), "{ip}");
    }
    assert!(public_ip("1.1.1.1".parse().unwrap()));
    assert!(public_ip("2606:4700:4700::1111".parse().unwrap()));
    assert!(
        Policy::default()
            .validate_ip("10.1.1.1".parse().unwrap(), false)
            .is_err()
    );
    let mut p = Policy::default();
    p.trusted_hosts.push(HostTrust {
        host: "127.0.0.1".into(),
        ports: vec![8080],
        allow_http: true,
        allow_private: true,
        server_textures: false,
    });
    assert!(
        p.validate("http://127.0.0.1:8080/skin", Purpose::Provider)
            .is_ok()
    );
    assert!(
        p.validate("http://127.0.0.1:8080/skin", Purpose::ServerTexture)
            .is_err()
    );
}

#[test]
fn iana_ipv6_special_ranges_and_documentation_prefix_boundaries() {
    for ip in [
        "::",
        "::1",
        "::ffff:8.8.8.8",
        "64:ff9b::808:808",
        "64:ff9b:1::1",
        "100::1",
        "100:0:0:1::1",
        "2001::1",
        "2001:1ff:ffff::1",
        "2001:2::1",
        "2001:10::1",
        "2001:db8::1",
        "2002::1",
        "3fff::",
        "3fff:fff:ffff:ffff:ffff:ffff:ffff:ffff",
        "5f00::1",
        "fc00::1",
        "fe80::1",
        "ff02::1",
    ] {
        assert!(!public_ip(ip.parse().unwrap()), "must reject {ip}");
    }
    for ip in [
        "2001:200::1",
        "2001:db7::1",
        "2001:db9::1",
        "2620:4f:8000::1",
        "2606:4700:4700::1111",
        "3ffe:ffff:ffff::1",
        "3fff:1000::",
        "3fff:ffff::1",
    ] {
        assert!(
            public_ip(ip.parse().unwrap()),
            "prefix filter should allow {ip}"
        );
    }
    // 既有策略保守拒绝整个 IETF /23，包括注册表内可全局访问的子项。
    for ip in [
        "2001:1::1",
        "2001:1::2",
        "2001:1::3",
        "2001:3::1",
        "2001:4:112::1",
        "2001:20::1",
        "2001:30::1",
    ] {
        assert!(
            !public_ip(ip.parse().unwrap()),
            "conservative IETF block {ip}"
        );
    }
}
#[test]
fn empty_profile_network_failure_and_invalid_json_have_distinct_results() {
    let dir = tempfile::tempdir().unwrap();
    let mut resolver = Resolver::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let c = Config::parse(r#"{"loadlist":[{"name":"Server","type":"GameProfile"}]}"#).unwrap();
    assert!(matches!(
        resolver.resolve_result(&c, "Alice", 1, &Profile::default(), None),
        LoadResult::NoTextures
    ));
    std::fs::write(dir.path().join("Alice.json"), b"broken").unwrap();
    let c = Config::parse(r#"{"loadlist":[{"name":"Local","type":"CustomSkinAPI","root":"./"}]}"#)
        .unwrap();
    assert!(matches!(
        resolver.resolve_result(&c, "Alice", 1, &Profile::default(), None),
        LoadResult::ProfileFailure(_)
    ));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let mut c=Config::parse(&serde_json::json!({"loadlist":[{"name":"offline","type":"CustomSkinAPI","root":format!("http://{address}/")}]}).to_string()).unwrap();
    super::trust_local(&mut c, address);
    assert!(matches!(
        resolver.resolve_result(&c, "Alice", 1, &Profile::default(), None),
        LoadResult::NetworkFailure(_)
    ));
}
#[test]
fn skins_revision_changes_once_for_final_map_and_never_for_temporary_vanilla_reset() {
    let before = vec![(1, "csl")];
    assert_eq!(revision_for(&before, &before, 12), 12);
    assert_eq!(revision_for(&before, &vec![], 12), 13);
    assert_eq!(revision_for(&before, &vec![(1, "new")], u64::MAX), 0);
}
#[test]
fn bad_or_missing_signatures_are_never_reported_verified() {
    use crate::{
        horizon::server_profiles::Property,
        provider::{SignatureStatus, verify_property},
    };
    let mut p = Property {
        name: "textures".into(),
        value: "abc".into(),
        signature: None,
    };
    assert_eq!(verify_property(&p, &[]), SignatureStatus::Unsigned);
    p.signature = Some("not base64".into());
    assert_eq!(verify_property(&p, &[]), SignatureStatus::Invalid);
    p.signature = Some("c2ln".into());
    assert_eq!(verify_property(&p, &[]), SignatureStatus::Unavailable);
}

#[test]
fn malformed_server_profile_is_failure_not_confirmed_absence() {
    use base64::Engine;
    for payload in [
        serde_json::json!(null),
        serde_json::json!({"textures":null}),
        serde_json::json!({"textures":{"SKIN":{"url":42}}}),
        serde_json::json!({"profileId":"00000000000000000000000000000002","textures":{}}),
    ] {
        let p = crate::horizon::server_profiles::Property {
            name: "textures".into(),
            value: base64::engine::general_purpose::STANDARD.encode(payload.to_string()),
            signature: None,
        };
        assert!(crate::provider::property_profile(&p, 1).is_err());
    }
}

#[test]
fn legacy_network_cache_is_preserved_but_cannot_bypass_new_policy() {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let url = format!("http://{address}/skin");
    let agent = crate::network::user_agent(None).replace(
        &format!("Horizon-CSL/{}", env!("CARGO_PKG_VERSION")),
        "Horizon-CSL/0.2.0",
    );
    let file = dir.path().join(format!(
        "{:x}.cache",
        Sha256::digest(format!("{url}\n{agent}"))
    ));
    std::fs::write(&file,serde_json::json!({"body":base64::engine::general_purpose::STANDARD.encode(b"old-cached-skin"),"expiry":500,"etag":null,"last_modified":null}).to_string()).unwrap();
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    assert!(http.fetch_at(&url, None, None, 30, 100, false).is_err());
    let mut c = Config::default();
    super::trust_local(&mut c, address);
    let trusted = http.with_policy(Policy::for_config(&c), Purpose::Provider);
    let old = std::fs::read(&file).unwrap();
    assert!(matches!(trusted.fetch_at(&url, None, None, 30, 100, false), Err(Error::Network(_))));
    assert_eq!(std::fs::read(file).unwrap(), old);
}

#[test]
fn previous_021_cache_is_read_only_after_current_policy_and_purpose_validation() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let url = format!("http://{address}/skin");
    let mut c = Config::default();
    super::trust_local(&mut c, address);
    let policy = Policy::for_config(&c);
    let old_agent = crate::network::user_agent(None).replace(
        &format!("Horizon-CSL/{}", env!("CARGO_PKG_VERSION")),
        "Horizon-CSL/0.2.1",
    );
    let file = dir.path().join(format!(
        "{:x}.cache",
        Sha256::digest(format!(
            "{url}\n{old_agent}\n{}\nfalse",
            serde_json::to_string(&policy).unwrap()
        ))
    ));
    std::fs::write(&file, serde_json::json!({"body":STANDARD.encode(b"021-cache"),"expiry":500,"etag":null,"last_modified":null}).to_string()).unwrap();
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    assert!(http.fetch_at(&url, None, None, 30, 100, false).is_err());
    assert!(
        http.clone()
            .with_policy(policy.clone(), Purpose::ServerTexture)
            .fetch_at(&url, None, None, 30, 100, false)
            .is_err()
    );
    let old = std::fs::read(&file).unwrap();
    assert!(matches!(http.with_policy(policy, Purpose::Provider)
        .fetch_at(&url, None, None, 30, 100, false), Err(Error::Network(_))));
    assert_eq!(std::fs::read(file).unwrap(), old);
}

#[test]
fn round3_iana_ipv4_special_use_boundaries() {
    // IANA IPv4 Special-Purpose Address Registry, updated 2025-10-09,
    // checked 2026-12-06. The terminated 6to4 block has no positive reachability.
    let cases = [
        ("0.0.0.0", "0.255.255.255", "1.0.0.0"),
        ("10.0.0.0", "10.255.255.255", "11.0.0.0"),
        ("100.64.0.0", "100.127.255.255", "100.128.0.0"),
        ("127.0.0.0", "127.255.255.255", "128.0.0.0"),
        ("169.254.0.0", "169.254.255.255", "169.255.0.0"),
        ("172.16.0.0", "172.31.255.255", "172.32.0.0"),
        ("192.0.0.0", "192.0.0.255", "192.0.1.0"),
        ("192.0.2.0", "192.0.2.255", "192.0.3.0"),
        ("192.88.99.0", "192.88.99.255", "192.88.100.0"),
        ("192.168.0.0", "192.168.255.255", "192.169.0.0"),
        ("198.18.0.0", "198.19.255.255", "198.20.0.0"),
        ("198.51.100.0", "198.51.100.255", "198.51.101.0"),
        ("203.0.113.0", "203.0.113.255", "203.0.114.0"),
    ];
    for (start, end, after) in cases {
        for ip in [start, end] {
            assert!(!public_ip(ip.parse().unwrap()), "special prefix includes {ip}");
        }
        assert!(public_ip(after.parse().unwrap()), "adjacent allocation {after}");
        let first = u32::from(start.parse::<std::net::Ipv4Addr>().unwrap());
        if first != 0 {
            let before = std::net::Ipv4Addr::from(first - 1);
            assert!(public_ip(before.into()), "adjacent allocation {before}");
        }
    }
    for ip in ["192.88.99.2", "192.0.0.8", "192.0.0.11", "192.0.0.170", "192.0.0.171",
        "224.0.0.0", "239.255.255.255", "240.0.0.0", "255.255.255.255",
        "::ffff:192.88.99.2", "::ffff:8.8.8.8"] {
        assert!(!public_ip(ip.parse().unwrap()), "must reject {ip}");
    }
    for ip in ["192.0.0.9", "192.0.0.10", "192.0.43.8", "192.2.1.1", "192.31.196.0",
        "192.52.193.0", "192.175.48.0", "223.255.255.255", "8.8.8.8"] {
        assert!(public_ip(ip.parse().unwrap()), "must accept {ip}");
    }
}

#[test]
fn final_fixes_url_identity_respects_the_actual_request_target() {
    use crate::security::http_identity;
    let same = [
        ("HTTPS://EXAMPLE.ORG:443/a/../Skin.png?q=1", "https://example.org/Skin.png?q=1"),
        ("http://Example.org:80", "http://example.org/"),
        ("http://textures.minecraft.net:80/a", "https://textures.minecraft.net/a"),
        ("https://example.org/a/%2e%2e/b", "https://example.org/b"),
    ];
    for (a,b) in same { assert_eq!(http_identity(a).unwrap(), http_identity(b).unwrap()); }
    for (a,b) in [
        ("/a%2Fb", "/a/b"), ("/%41", "/A"), ("/a", "/a/"),
        ("/a?x=1&y=2", "/a?y=2&x=1"), ("/a?q=1", "/a?q=2"), ("/a", "/a?"),
    ] {
        assert_ne!(http_identity(&format!("https://example.org{a}")).unwrap(),
                   http_identity(&format!("https://example.org{b}")).unwrap());
    }
    for invalid in ["https://example.org/a#frame", "http://user:token@example.org/x", "file:///tmp/x"] {
        assert!(matches!(http_identity(invalid), Err(Error::Security(_))));
    }
}
