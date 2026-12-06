use super::tempfile;
use horizon_csl::{
    config::Config,
    horizon::{self, Identity},
};
use image::{Rgba, RgbaImage};
#[test]
fn local_skin_is_loaded_off_thread_refreshed_and_isolated_by_uuid() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("CustomSkinLoader");
    std::fs::create_dir_all(root.join("LocalSkin/skins")).unwrap();
    let mut config = Config::default();
    config.loadlist.retain(|s| s.name == "LocalSkin");
    std::fs::write(
        root.join("CustomSkinLoader.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    RgbaImage::from_pixel(64, 64, Rgba([20, 40, 60, 255]))
        .save(root.join("LocalSkin/skins/Alice.png"))
        .unwrap();
    let identity = Identity::new(1, "Alice".into());
    let mut result = Vec::new();
    for _ in 0..200 {
        result = horizon::poll(root.clone(), vec![identity.clone()]);
        if !result.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].uuid, 1);
    assert_eq!(result[0].skin.as_ref().unwrap().rgba.len(), 64 * 64 * 4);
    assert_eq!(
        &result[0].skin.as_ref().unwrap().rgba[..4],
        &[20, 40, 60, 255]
    );
    assert!(horizon::poll(root.clone(), vec![Identity::new(2, "Bob".into())]).is_empty());
    horizon::stop();
    assert!(horizon::cached(1).is_none());
    let identity = Identity::new(1, "Alice".into());
    // 重新建立运行期不能返回上一个实例的纹理。
    RgbaImage::from_pixel(64, 64, Rgba([110, 120, 130, 255]))
        .save(root.join("LocalSkin/skins/Alice.png"))
        .unwrap();
    let mut restarted = Vec::new();
    for _ in 0..200 {
        restarted = horizon::poll(root.clone(), vec![identity.clone()]);
        if !restarted.is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        &restarted[0].skin.as_ref().unwrap().rgba[..4],
        &[110, 120, 130, 255]
    );
    let mut player = Identity::new(1, "Alice".into());
    player.player = true;
    for _ in 0..200 {
        let r = horizon::poll_players(root.clone(), vec![player.clone()]);
        if r.first().and_then(|r| r.skin.as_ref()).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(horizon::cached(1).unwrap().skin.as_ref().is_some());
    // 包已更新而渲染 poll 尚未执行时，独立翼查询也不能看到旧 Profile。
    horizon::server_profiles::update(1, 1, "AliceUpdated", vec![]);
    assert!(horizon::cached(1).is_none());
    // 新属性版本不可继续发布旧图片；离开与重入也不能复用旧回答。
    player.revision = 2;
    let updated = horizon::poll_players(root.clone(), vec![player.clone()]);
    assert!(matches!(updated[0].skin, horizon::state::Change::Clear));
    horizon::forget_player(1);
    assert!(horizon::cached(1).is_none());
    let joined = horizon::poll_players(root.clone(), vec![player]);
    assert!(matches!(joined[0].skin, horizon::state::Change::Clear));
    horizon::poll_players(root.clone(), vec![]);
    assert!(horizon::cached(1).is_none());
    horizon::stop();
    // 皮肤成功而 cape 解码失败时，只保留 cape 槽，不能丢弃成功皮肤。
    config.loadlist[0]
        .options
        .insert("cape".into(), serde_json::json!("broken-cape.png"));
    std::fs::write(root.join("broken-cape.png"), b"not png").unwrap();
    std::fs::write(
        root.join("CustomSkinLoader.json"),
        serde_json::to_vec(&config).unwrap(),
    )
    .unwrap();
    let identity = Identity::new(1, "Alice".into());
    let mut partial = Vec::new();
    for _ in 0..200 {
        partial = horizon::poll(root.clone(), vec![identity.clone()]);
        if partial.first().and_then(|p| p.skin.as_ref()).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(partial[0].skin.as_ref().is_some());
    assert!(matches!(partial[0].cape, horizon::state::Change::Keep));
    assert!(matches!(
        partial[0].failures[1],
        Some(horizon::state::TextureFailure::Profile(_))
    ));
    horizon::stop();
}
