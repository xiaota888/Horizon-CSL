# 0.2.6 3D 皮肤外层

开启 Horizon 的 `threeDSkinLayers` 后，Native Hook 从 f1bb66f 的 `Game::skin_3d_model_body` 接入原生 `mobs::skin_layers::extrude`。普通 64×64 皮肤沿用 Horizon 自身的生成和缓存逻辑。高清皮肤须已经上传完整图集区域，缺少高清槽时继续使用原生回退路径。

- 128×128 皮肤使用原始 RGBA 作为几何采样，保留原生裁切阈值。
- 256×256 皮肤的每组 2×2 像素取最大 alpha，得到 128×128 的几何掩模。图集保留 256×256 RGBA，表面颜色和透明度仍由高清像素决定。只有几何轮廓受采样上限影响。
- f1bb66f 原生代码每个 UV 面最多处理 32×32 个采样点。128 网格使标准 Steve/Alex 最长的 12 像素面为 24 格。Alex 走 `player_slim#main`，Steve 走 `main`，复用各自的原生 UV 和骨骼。
- 高清模型缓存以皮肤内容位置、实体类型及 Slim 标志为键，最多 24 个条目。连接或维度 epoch、图集资源代次变化时，在下一次高清几何查询前清理缓存。普通退出换皮会解除实体引用，未引用的历史模型从有界缓存淘汰。

可见的外层、正反面、手臂及多人证据见 [0.2.6 测试记录](test-report-0.2.6.md)。原生几何依据为官方 `crates/horizon-client/src/mobs/skin_layers.rs` 与 `game/network/remote/skins.rs`。 [Horizon f1bb66f 源码](https://github.com/horizon-rust/horizon/tree/f1bb66f353cf67f2aa4665293fc75c8d91186fc7)
