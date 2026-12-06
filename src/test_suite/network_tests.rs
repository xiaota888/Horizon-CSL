use super::tempfile;

#[test]
fn clock_rollback_cannot_revive_zero_freshness_http_entries() {
    let (address, worker) = responses(vec![
        ("200 OK\r\nCache-Control: no-cache\r\nETag: a", b"old".to_vec()),
        ("304 Not Modified", vec![]),
        ("200 OK\r\nCache-Control: no-store", b"new".to_vec()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/profile");
    for (time, expected) in [(100, b"old"), (95, b"old"), (90, b"new")] {
        assert_eq!(http.fetch_at(&url, None, None, 30, time, false).unwrap(), expected);
    }
    let calls = worker.join().unwrap();
    for call in &calls[1..] {
        assert!(call.to_ascii_lowercase().contains("if-none-match: a"));
    }
}

#[test]
fn checked_png_revalidates_an_unchecked_cached_page_and_recovers() {
    let png = b"\x89PNG\r\n\x1a\nheader probe";
    let (address, worker) = responses(vec![
        ("200 OK", b"cached page".to_vec()),
        ("200 OK", b"still a page".to_vec()),
        ("200 OK", png.to_vec()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/skin");
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 100, false).unwrap(),
        b"cached page"
    );
    let checked = http.with_png_header_check(true);
    assert!(matches!(
        checked.fetch_at(&url, None, None, 60, 101, false),
        Err(crate::error::Error::NotFound)
    ));
    assert_eq!(
        checked.fetch_at(&url, None, None, 60, 102, false).unwrap(),
        png
    );
    assert_eq!(
        checked.fetch_at(&url, None, None, 60, 103, false).unwrap(),
        png
    );
    assert_eq!(worker.join().unwrap().len(), 3);
}
use super::http_fixture::{Server, request};
use crate::network::Http;
use std::{
    io::Write,
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};
pub(crate) fn responses(
    replies: Vec<(&'static str, Vec<u8>)>,
) -> (std::net::SocketAddr, Server<String>) {
    Server::start(replies.len(), move |index, stream| {
        let input = request(stream);
        let (status, body) = &replies[index];
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();
        input
    })
}
fn fixture_http(root: std::path::PathBuf, address: std::net::SocketAddr) -> Http {
    let mut config = crate::config::Config::default();
    super::trust_local(&mut config, address);
    Http::new(root, Arc::new(AtomicBool::new(false)))
        .unwrap()
        .with_policy(
            crate::security::Policy::for_config(&config),
            crate::security::Purpose::Provider,
        )
}

#[test]
fn slow_partial_metadata_preserves_cached_bytes_and_recovery_revalidates() {
    let dir = tempfile::tempdir().unwrap();
    let mut stalled = Vec::new();
    let (address, worker) = Server::start(5, move |attempt, stream| {
        request(stream);
        match attempt {
                0 => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nCache-Control: max-age=0\r\nConnection: close\r\n\r\nold").unwrap(),
                1 => {
                    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 23\r\nConnection: close\r\n\r\npartial").unwrap();
                    stalled.push(stream.try_clone().unwrap());
                }
                2 => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 23\r\nConnection: close\r\n\r\ncut").unwrap(),
                3 => stream.write_all(b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap(),
                _ => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nrestored").unwrap(),
            }
    });
    let http = fixture_http(dir.path().into(), address)
        .with_max_bytes(16 * 1024)
        .with_test_timeout(Duration::from_millis(250));
    let url = format!("http://{address}/cape.png.mcmeta");
    assert_eq!(
        http.fetch_at(&url, None, None, 30, 1, false).unwrap(),
        b"old"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 30, 2, false).unwrap(),
        b"old"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 30, 3, true).unwrap(),
        b"restored"
    );
    worker.join().unwrap();
}

#[test]
fn http_200_png_is_usable_when_cache_path_is_not_a_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("cache-blocked");
    std::fs::write(&root, b"untouched").unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgba8(64, 64)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    let (address, worker) = responses(vec![("200 OK", png.into_inner())]);
    let http = fixture_http(root.clone(), address);
    let result = http.fetch_at(
        &format!("http://{address}/skin"),
        None,
        None,
        60,
        100,
        false,
    );
    worker.join().unwrap();
    assert_eq!(
        crate::texture::decode(&result.unwrap())
            .unwrap()
            .dimensions(),
        (64, 64)
    );
    assert_eq!(std::fs::read(root).unwrap(), b"untouched");
}

#[test]
fn http_does_not_reuse_a_no_store_response() {
    let dir = tempfile::tempdir().unwrap();
    let (address, worker) = responses(vec![
        (
            "200 OK\r\nCache-Control: max-age=0\r\nETag: \"old\"",
            b"old".to_vec(),
        ),
        (
            "200 OK\r\nCache-Control: NO-STORE, max-age=100",
            b"fresh".to_vec(),
        ),
    ]);
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/skin");
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 100, false).unwrap(),
        b"old"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 102, false).unwrap(),
        b"fresh"
    );
    assert!(
        worker.join().unwrap()[1]
            .to_ascii_lowercase()
            .contains("if-none-match")
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(matches!(
        http.fetch_at(&url, None, None, 60, 103, false),
        Err(crate::error::Error::Network(_))
    ));
}

#[test]
fn http_200_and_304_return_body_when_atomic_rename_is_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let (address, worker) = responses(vec![
        (
            "200 OK\r\nCache-Control: no-cache\r\nETag: \"v1\"",
            b"saved".to_vec(),
        ),
        ("304 Not Modified", Vec::new()),
        ("200 OK", b"new".to_vec()),
    ]);
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/skin");
    // 用可识别的旧版本键保留有效 body，将新键变为目录以实际触发 rename 错误。
    let template = "{DEFAULT_USER_AGENT} fixture";
    let agent = "Horizon-CSL/0.2.6+compat.1 (Minecraft/26.3; CSL/15.1; Rust) fixture";
    let normal = crate::network::user_agent(Some(template));
    assert_eq!(
        http.fetch_at(&url, None, Some(agent), 30, 100, false)
            .unwrap(),
        b"saved"
    );
    let mut config = crate::config::Config::default();
    super::trust_local(&mut config, address);
    let policy = serde_json::to_string(&crate::security::Policy::for_config(&config)).unwrap();
    use sha2::{Digest, Sha256};
    let key = format!(
        "{:x}.cache",
        Sha256::digest(format!("{url}\n{normal}\n{policy}\nfalse"))
    );
    let blocked = dir.path().join(key);
    std::fs::create_dir(&blocked).unwrap();
    assert_eq!(
        http.fetch_at(&url, None, Some(template), 30, 101, false)
            .unwrap(),
        b"saved"
    );
    assert_eq!(
        http.fetch_at(&url, None, Some(template), 30, 102, false)
            .unwrap(),
        b"new"
    );
    assert!(blocked.is_dir());
    let requests = worker.join().unwrap();
    assert!(
        requests[1]
            .to_ascii_lowercase()
            .contains("if-none-match: \"v1\"")
    );
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn http_304_without_body_fails_and_no_cache_cannot_be_used_offline() {
    let dir = tempfile::tempdir().unwrap();
    let (address, worker) = responses(vec![
        ("304 Not Modified", Vec::new()),
        (
            "200 OK\r\nCache-Control: private, NO-CACHE\r\nLast-Modified: Wed, 21 Oct 2015 07:28:00 GMT",
            b"body".to_vec(),
        ),
        ("503 Service Unavailable", Vec::new()),
        ("503 Service Unavailable", Vec::new()),
    ]);
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/skin");
    assert!(matches!(
        http.fetch_at(&url, None, None, 30, 100, false),
        Err(crate::error::Error::Network(_))
    ));
    assert_eq!(
        http.fetch_at(&url, None, None, 30, 100, false).unwrap(),
        b"body"
    );
    assert!(matches!(
        http.fetch_at(&url, None, None, 30, 100, false),
        Err(crate::error::Error::Network(_))
    ));
    assert!(
        worker.join().unwrap()[2]
            .to_ascii_lowercase()
            .contains("if-modified-since:")
    );
}

#[test]
fn http_cache_expires_revalidates_and_falls_back_when_server_is_offline() {
    let (address, server) = responses(vec![
        (
            "200 OK\r\nETag: \"one\"\r\nCache-Control: max-age=1",
            b"skin".to_vec(),
        ),
        ("304 Not Modified", Vec::new()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let mut c = crate::config::Config::default();
    super::trust_local(&mut c, address);
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false)))
        .unwrap()
        .with_policy(
            crate::security::Policy::for_config(&c),
            crate::security::Purpose::Provider,
        );
    let url = format!("http://{address}/profile");
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 100, false).unwrap(),
        b"skin"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 100, false).unwrap(),
        b"skin"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 102, false).unwrap(),
        b"skin"
    );
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("GET /profile "));
    assert!(
        requests[1]
            .to_ascii_lowercase()
            .contains("if-none-match: \"one\"")
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 60, 1000, false).unwrap(),
        b"skin"
    );
}
#[test]
fn cancelled_requests_and_unsupported_schemes_do_not_touch_network() {
    let dir = tempfile::tempdir().unwrap();
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(true))).unwrap();
    assert!(
        http.fetch_at("https://example.invalid", None, None, 30, 100, false)
            .is_err()
    );
    assert!(
        http.fetch_at("file:///etc/passwd", None, None, 30, 100, false)
            .is_err()
    );
}

#[test]
fn server_errors_retry_then_recover_with_new_bytes() {
    let (addr, server) = responses(vec![
        ("200 OK", b"old".to_vec()),
        ("500 Internal Server Error", vec![]),
        ("503 Service Unavailable", vec![]),
        ("200 OK", b"new".to_vec()),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let http = fixture_http(dir.path().into(), addr);
    let url = format!("http://{addr}/texture");
    assert_eq!(
        http.fetch_at(&url, None, None, 1, 10, false).unwrap(),
        b"old"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 1, 100, false).unwrap(),
        b"old"
    );
    assert_eq!(
        http.fetch_at(&url, None, None, 1, 1000, false).unwrap(),
        b"new"
    );
    assert_eq!(server.join().unwrap().len(), 4);
}

#[test]
fn missing_dns_record_is_a_retryable_network_failure() {
    let dir = tempfile::tempdir().unwrap();
    // 只允许夹具的 HTTPS 主机，让请求实际到达 DNS 边界。
    let mut policy = crate::security::Policy::default();
    policy
        .provider_hosts
        .push("csl-resolver-test.invalid".into());
    let http = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false)))
        .unwrap()
        .with_policy(policy, crate::security::Purpose::Provider);
    assert!(matches!(
        http.fetch_at(
            "https://csl-resolver-test.invalid/skin",
            None,
            None,
            1,
            10,
            false
        ),
        Err(crate::error::Error::Network(_))
    ));
}

fn stage4_gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

#[test]
fn stage4_gzip_200_304_503_and_restart_keep_validated_cache_semantics() {
    let original = br#"{"skin":"first"}"#;
    let updated = br#"{"skin":"second"}"#;
    let (address, worker) = responses(vec![
        ("200 OK\r\nContent-Encoding: gzip\r\nETag: \"wire\"\r\nCache-Control: max-age=2", stage4_gzip(original)),
        ("304 Not Modified\r\nContent-Encoding: gzip\r\nCache-Control: max-age=0", vec![]),
        ("503 Service Unavailable\r\nContent-Encoding: gzip", vec![]),
        ("503 Service Unavailable\r\nContent-Encoding: gzip", vec![]),
        ("200 OK\r\nContent-Encoding: GZip\r\nCache-Control: max-age=8", stage4_gzip(updated)),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let open = || fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/profile");
    let http = open();
    let get = |http: &Http, time| http.fetch_at(&url, None, None, 90, time, false).unwrap();
    assert_eq!(get(&http, 100), original, "gzip 200 must return decoded JSON");
    assert_eq!(get(&open(), 101), original);
    assert_eq!(get(&open(), 103), original);
    assert_eq!(get(&open(), 104), original);
    assert_eq!(get(&open(), 105), updated);
    let requests = worker.join().unwrap();
    assert_eq!(get(&open(), 106), updated);
    for wire in &requests {
        assert!(wire.to_ascii_lowercase().contains("accept-encoding: gzip"));
    }
    for wire in &requests[1..] {
        assert!(wire.to_ascii_lowercase().contains("if-none-match: \"wire\""));
    }
    println!("200 gzip, fresh cache, bodyless 304, two 503s, replacement 200 and restart verified");
}

#[test]
fn stage4_gzip_rejects_invalid_bodies_and_encodings_without_writing_cache() {
    let mut corrupt = stage4_gzip(b"{}");
    let trailer = corrupt.len() - 8;
    corrupt[trailer] ^= 1;
    let mut truncated = stage4_gzip(b"{}");
    truncated.pop();
    let dir = tempfile::tempdir().unwrap();
    for (encoding, wire, limit, reason) in [
        ("Content-Encoding: gzip", corrupt, 64, "gzip 响应无效"),
        ("Content-Encoding: gzip", truncated, 64, "gzip 响应无效"),
        ("Content-Encoding: gzip", b"not gzip".to_vec(), 64, "gzip 响应无效"),
        ("Content-Encoding: gzip", vec![], 64, "gzip 响应无效"),
        ("Content-Encoding: gzip", stage4_gzip(&[b'x'; 1024]), 64, "gzip 解压超过 64 字节"),
        ("Content-Encoding: gzip", stage4_gzip(b"{}"), 8, "下载超过 8 字节"),
        ("Content-Encoding: deflate", b"{}".to_vec(), 64, "Content-Encoding"),
        ("Content-Encoding: gzip, identity", b"{}".to_vec(), 64, "Content-Encoding"),
        ("Content-Encoding: gzip\r\nContent-Encoding: gzip", stage4_gzip(b"{}"), 64, "Content-Encoding"),
    ] {
        let (address, worker) = Server::start(1, move |_, stream| {
            let request = request(stream);
            write!(stream, "HTTP/1.1 200 OK\r\n{encoding}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", wire.len()).unwrap();
            stream.write_all(&wire).unwrap();
            request
        });
        let response = fixture_http(dir.path().into(), address).with_max_bytes(limit)
            .fetch_at(&format!("http://{address}/body"), None, None, 90, 10, false);
        assert!(matches!(response, Err(crate::error::Error::Invalid(ref msg)) if msg.contains(reason)), "{encoding}: {response:?}");
        assert_eq!(worker.join().unwrap().len(), 1);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
        println!("{encoding}: {reason}");
    }
}

#[test]
fn stage4_gzip_distinguishes_identity_empty_entities_and_bodyless_statuses() {
    use crate::error::Error;
    let dir = tempfile::tempdir().unwrap();
    let (address, worker) = responses(vec![
        ("200 OK\r\nContent-Encoding: identity", b"{}".to_vec()),
        ("200 OK", b"{}".to_vec()),
        ("200 OK", vec![]),
        ("200 OK\r\nContent-Encoding: gzip", stage4_gzip(b"")),
        ("204 No Content\r\nContent-Encoding: gzip", vec![]),
        ("205 Reset Content\r\nContent-Encoding: gzip", vec![]),
        ("304 Not Modified\r\nContent-Encoding: gzip", vec![]),
        ("204 No Content\r\nContent-Encoding: gzip", vec![]),
    ]);
    let http = fixture_http(dir.path().into(), address);
    let url = format!("http://{address}/entity");
    for expected in [b"{}".as_slice(), b"{}", b"", b"", b"", b""] {
        assert_eq!(http.fetch_at(&url, None, None, 90, 10, true).unwrap(), expected);
    }
    let no_cache = http.fetch_at(&url, None, None, 90, 10, true);
    assert!(matches!(no_cache, Err(Error::Network(ref msg)) if msg.contains("304")), "{no_cache:?}");
    assert!(matches!(
        http.fetch_profile(&url, None, None, true, |bytes| Ok(bytes.to_vec())),
        Err(Error::NotFound)
    ));
    assert_eq!(worker.join().unwrap().len(), 8);
    println!("identity and gzip empty member accepted; 204/205/304 retain original status behavior");
}

#[test]
fn stage4_gzip_keeps_redirect_proof_scope_purpose_and_post_separate() {
    use crate::{config::Config, error::Error, security::{Policy, Purpose}};
    let dir = tempfile::tempdir().unwrap();
    let json = br#"{"skin":"verified"}"#;
    let (target, target_worker) = responses(vec![
        ("200 OK\r\nContent-Encoding: gzip\r\nETag: \"route\"", stage4_gzip(json)),
        ("200 OK\r\nContent-Encoding: gzip", stage4_gzip(json)),
        ("200 OK\r\nContent-Encoding: gzip", stage4_gzip(json)),
    ]);
    let (entry, entry_worker) = Server::start(4, move |i, stream| {
        let req = request(stream);
        if i == 3 {
            let bytes = stage4_gzip(br#"{"skin":"post"}"#);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
            stream.write_all(&bytes).unwrap();
        } else {
            write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{target}/profile\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        }
        req
    });
    let mut config = Config::default();
    super::trust_local(&mut config, entry);
    super::trust_local(&mut config, target);
    for host in &mut config.horizon_security.trusted_hosts {
        host.server_textures = true;
    }
    let policy = Policy::for_config(&config);
    let base = Http::new(dir.path().into(), Arc::new(AtomicBool::new(false))).unwrap();
    let provider = base.with_policy(policy.clone(), Purpose::Provider);
    let url = format!("http://{entry}/start");
    let parse = |bytes: &[u8]| Ok(serde_json::from_slice::<serde_json::Value>(bytes)?);
    let (first, proof) = provider.fetch_profile(&url, None, None, false, parse).unwrap();
    assert_eq!(first["skin"], "verified");
    assert!(proof.allowed(&policy, Purpose::Provider));
    assert_eq!(provider.fetch_profile(&url, None, None, false, parse).unwrap().0, first);

    let mut other_source = policy.clone();
    other_source.provider_hosts.push("other-fixture.invalid".into());
    assert_eq!(base.with_policy(other_source, Purpose::Provider)
        .fetch_profile(&url, None, None, false, parse).unwrap().0, first);
    assert_eq!(base.with_policy(policy.clone(), Purpose::ServerTexture)
        .fetch_profile(&url, None, None, false, parse).unwrap().0, first);

    let files = std::fs::read_dir(dir.path()).unwrap().count();
    let post = provider.fetch_profile(&url, Some("{}"), None, false, parse).unwrap().0;
    assert_eq!(post["skin"], "post");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), files);

    let mut revoked = policy;
    revoked.trusted_hosts.retain(|host| !host.ports.contains(&target.port()));
    assert!(!proof.allowed(&revoked, Purpose::Provider));
    assert_eq!(target_worker.join().unwrap().len(), 3);
    let reached = entry_worker.join().unwrap();
    assert!(reached[3].starts_with("POST /start "));
    assert!(!reached[3].to_ascii_lowercase().contains("if-none-match:"));

    let (gate, blocked) = Server::start(1, move |_, stream| {
        let req = request(stream);
        write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{target}/profile\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        req
    });
    super::trust_local(&mut config, gate);
    revoked.trusted_hosts.push(config.horizon_security.trusted_hosts.pop().unwrap());
    let denied = base.with_policy(revoked, Purpose::Provider)
        .fetch_profile(&format!("http://{gate}/blocked"), None, None, false, parse);
    assert!(matches!(denied, Err(Error::Security(_))), "{denied:?}");
    assert_eq!(blocked.join().unwrap().len(), 1);
    println!("gzip route proof, provider and purpose separation, disabled POST cache and denied hop verified");
}

#[test]
fn stage4_gzip_does_not_cache_a_response_from_a_cancelled_task() {
    use crate::error::Error;
    use std::{sync::{atomic::Ordering, mpsc}, thread};
    let (started, wait) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let (address, worker) = Server::start(1, move |_, stream| {
        let req = request(stream);
        started.send(()).unwrap();
        proceed.recv_timeout(Duration::from_secs(5)).unwrap();
        let body = stage4_gzip(b"{}");
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
        let _ = stream.write_all(&body);
        req
    });
    let dir = tempfile::tempdir().unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let http = fixture_http(dir.path().into(), address).with_task_cancel(cancel.clone());
    let pending = thread::spawn(move || http.fetch_at(&format!("http://{address}/late"), None, None, 90, 10, false));
    wait.recv_timeout(Duration::from_secs(5)).unwrap();
    cancel.store(true, Ordering::Release);
    release.send(()).unwrap();
    assert!(matches!(pending.join().unwrap(), Err(Error::Cancelled)));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert_eq!(worker.join().unwrap().len(), 1);
}
