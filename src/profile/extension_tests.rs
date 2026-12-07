use super::*;
use crate::{horizon::state::LoadResult, test_suite::{http_fixture::{Server, request}, tempfile::tempdir, trust_local}};
use std::{fs, io::{Cursor, Write}, sync::{Arc, atomic::AtomicBool}};

fn respond(stream: &mut std::net::TcpStream, media: &str, data: &[u8]) {
    write!(stream,"HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: max-age=180\r\nContent-Type: {media}\r\nContent-Length: {}\r\n\r\n",data.len()).unwrap();
    stream.write_all(data).unwrap();
}

#[test]
fn descriptor_registration_uses_core_transport_skin_cape_fallback_and_config_order() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("ProviderPlugins")).unwrap();
    let mut data = Cursor::new(Vec::new());
    image::RgbaImage::new(64,32).write_to(&mut data,image::ImageFormat::Png).unwrap();
    let (addr, join) = Server::start(2, move |index, stream| {
        let line = request(stream);
        if index==0 {
            assert!(line.starts_with("GET /public/Alice.json "));
            let host=stream.local_addr().unwrap();
            let response = serde_json::json!({
                "render":{"skin":"data:image/png;base64,untrusted","cape":format!("http://{host}/cape.png"),
                "model":"slim","alternate":format!("http://{host}/cape.png")}
            });
            respond(stream,"application/json",response.to_string().as_bytes());
        } else {
            assert!(line.starts_with("GET /cape.png "));
            respond(stream,"image/png",data.get_ref());
        }
    });
    let spec = root.join("ProviderPlugins/example.json");
    let manifest = r#"{"schema":1,"name":"Example Provider","priority":700,"requestPath":"public/{USERNAME}.json","textures":{"skin":"/render/skin","cape":"/render/cape"},"model":"/render/model"}"#;
    fs::write(&spec, manifest).unwrap();
    fs::create_dir(root.join("LocalSkin")).unwrap();
    image::RgbaImage::new(64,64).save(root.join("LocalSkin/Alice.png")).unwrap();
    let defaults = Config::default().loadlist.into_iter().map(|s| s.name).collect::<Vec<_>>();
    let mut test_defaults = Config::default();
    let source = format!(r#"{{"name":"Test","type":"provider:example","root":"http://{addr}/"}}"#);
    assert!(test_defaults.import_extra(&source).unwrap());
    assert!(!test_defaults.import_extra(&source).unwrap());
    assert_eq!(test_defaults.loadlist[1..].iter().map(|s| &s.name).collect::<Vec<_>>(),defaults.iter().collect::<Vec<_>>());
    let mut config=Config::parse(&format!(r#"{{"loadlist":[{source},{{"name":"fallback","type":"Legacy","skin":"LocalSkin/{{USERNAME}}.png","model":"classic"}}]}}"#)).unwrap();
    trust_local(&mut config,addr);
    let mut resolver=Resolver::new(root.into(),Arc::new(AtomicBool::new(false))).unwrap();
    let empty=Profile::default();
    let LoadResult::Textures((first, rendered))=resolver.resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else { panic!("plugin plus fallback") };
    assert_eq!(first.profile.skin.as_deref(),Some("LocalSkin/Alice.png"));
    assert_eq!(first.profile.model,Model::Classic);
    assert!(first.profile.cape.is_some());
    assert!(rendered.slots[1].is_some());
    join.join().unwrap();
    fs::write(&spec,manifest.replace("/render/cape","/render/missing").replace("/render/skin","/render/missing")).unwrap();
    let LoadResult::Textures((changed,_))=resolver.resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else { panic!("edited descriptor") };
    assert!(changed.profile.cape.is_none());
    fs::remove_file(spec).unwrap();
    let LoadResult::Textures((removed,_))=resolver.resolve_for_render(&config,"Alice",42,Ok(&empty),None,false) else { panic!("removed descriptor preserves fallback") };
    assert!(removed.profile.cape.is_none());
}

#[test]
fn descriptors_reject_version_pointer_paths_and_unknown_fields() {
    let nested = extensions::Descriptor::from_bytes(
        br#"{"schema":1,"name":"Test","priority":0,"requestPath":"{USERNAME}.json","textures":{"skin":"/result/skin"}}"#,
    )
    .unwrap();
    assert!(nested.parse(&serde_json::json!({"result":3})).is_err());
    assert!(nested.parse(&serde_json::json!({"result":null})).unwrap().empty());
    for root in ["https://name:password@example.com/", "https://example.com/?query", "https://example.com/a", "file:///tmp/"] {
        assert!(nested.endpoint(root, "Alice").is_err(), "{root}");
    }
    assert!(extensions::Descriptor::from_bytes(br#"{"schema":1,"name":"missing textures","priority":0,"requestPath":"{USERNAME}"}"#).is_err());
    let manifest=r#"{"schema":1,"name":"Test","priority":0,"requestPath":"{USERNAME}.json","textures":{"skin":"/a~1b"}}"#;
    let decoded=extensions::Descriptor::from_bytes(manifest.as_bytes()).unwrap();
    assert_eq!(decoded.parse(&serde_json::json!({"a/b":"https://example.org/test.png"})).unwrap().skin.as_deref(),Some("https://example.org/test.png"));
    for bad in [manifest.replace("schema\":1","schema\":2"),manifest.replace("/a~1b","/a~2b"),manifest.replace("{USERNAME}.json","../{USERNAME}.json"),manifest.replace("\"priority\":0","\"priority\":0,\"code\":\"anything\"")] {
        assert!(extensions::Descriptor::from_bytes(bad.as_bytes()).is_err(),"{bad}");
    }
}

#[test]
fn post_preview_exported_java_archive_descriptor_uses_production_registry() {
    let bytes = include_bytes!("fixtures/java-archive-provider.json");
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::create_dir(root.join("ProviderPlugins")).unwrap();
    fs::write(root.join("ProviderPlugins/fixture.json"), bytes).unwrap();
    let cfg = Config::parse(r#"{"loadlist":[{"name":"Fixture","type":"provider:fixture","root":"https://example.org/"}]}"#).unwrap();
    let registry = extensions::Registry::load(root, &cfg);
    let descriptor = registry.get(&cfg.loadlist[0]).unwrap();
    assert_eq!(descriptor.endpoint("https://example.org/", "Alice").unwrap(), "https://example.org/public/Alice.json");
    let parsed = descriptor.parse(&serde_json::json!({"render":{"skin":"https://example.org/skin.png","model":"slim"}})).unwrap();
    assert_eq!(parsed.skin.as_deref(), Some("https://example.org/skin.png"));
    assert_eq!(parsed.model, Model::Slim);
    assert!(registry.fingerprint(&cfg.loadlist[0]).is_some());
    fs::remove_file(root.join("ProviderPlugins/fixture.json")).unwrap();
    let retired = extensions::Registry::load(root, &cfg);
    assert!(retired.fingerprint(&cfg.loadlist[0]).is_none());
}
