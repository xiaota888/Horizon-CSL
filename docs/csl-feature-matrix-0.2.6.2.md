# Java CSL v15.1 功能矩阵 0.2.6.2

Java 基准为 `v15.1` 提交 `5830503dfce07eb272a58754f3d748ba77415107`。表中每个状态注明来源，0.2.6.1 的游戏画面属于历史证据。 [Java 源码](https://github.com/xfl03/MCCustomSkinLoader/tree/v15.1)

| Java 功能或 Horizon 扩展 | Java 源码位置 | Horizon 实现 | 状态与缺口 |
| --- | --- | --- | --- |
| JSON 配置、迁移、默认顺序 | `config/Config.java`、各 Provider 默认注册 | `src/config/` | 已实现，自动化通过。默认顺序保留，未知字段存档 |
| ExtraList JSON/TXT | `CustomSkinLoader.java` | `src/config/mod.rs` | 已实现，导入去重及错误恢复自动化通过 |
| GameProfile、Mojang API | `loader/GameProfileLoader.java`、`MojangAPILoader.java` | `src/provider.rs`、`src/profile/resolver.rs`、`src/horizon/server_profiles.rs` | 已实现。公开签名样本用于协议验收，真实账号证据见本轮报告 |
| CustomSkinAPI、Plus、UniSkin、ElyBy、MinecraftCapes、Wynntils、Legacy | `loader/jsonapi/`、`loader/LegacyLoader.java` | `src/provider.rs`、`src/profile/resolver.rs` | 已实现，测试和商业端点限制逐站记录 |
| Profile、离线、HTTP 缓存 | `profile/ProfileCache.java`、`utils/HttpRequestUtil.java` | `src/network.rs`、`src/cache_file.rs`、`src/horizon/runtime.rs` | 已实现，HTTP 200/304/503、连接中断和缓存切换自动化通过 |
| Steve/Alex、旧皮肤 UV、透明、高清 | `fake/FakeSkinBuffer.java`、`profile/ModelManager0.java` | `src/texture/mod.rs`、`src/mixins/store_hd_skin.rs` | 已实现，自动化通过。64/128/256 在本轮 Windows 多人场次渲染；透明像素独立回归证据见 0.2.6.1 |
| 3D 外层 | Horizon 扩展 | `src/horizon/skin_geometry.rs`、`src/mixins/hd_geometry.rs` | 已实现。256×256 纹理以 128×128 几何掩模处理，高分辨率 GPU 像素完整保存 |
| Tab、头颅、内联头像 | JVM SkinManager 接入 | `src/mixins/tab_faces.rs`、`item_head.rs`、`block_head.rs`、`inline_profiles.rs` | 已实现，历史实机有证据。当前独立场次见测试报告 |
| 旁观者菜单 | 客户端扩展 | `src/horizon/spectator.rs` | 目标换披风和旧代次丢弃通过自动化，目标换皮与换披风、Tab 与跨维度已做 Windows 实机验证 |
| PNG 帧表 `.mcmeta` | Horizon 扩展 | `src/texture/cape_animation.rs`、`src/horizon/hd_atlas.rs` | 已实现。本轮含五目标视频、可选性能诊断及本机 HTTP 故障恢复 |
| APNG、GIF、服务商专用动画字段 | v15.1 的 MinecraftCapes 只映射 `cape_url` | 无 | 尚未实现 |
| Java Loader JAR | JVM 插件加载机制 | 无 | 原生 Rust 不支持该 JAR 扩展机制 |
| NCLR 与其他启动器 | 不适用 | `build-targets/` | NCLR Native 加载契约未确认，WASM 受 Host 能力和链接工具限制 |

[本轮 Provider 状态](provider-verification-0.2.6.2.md) · [实际测试](test-report-0.2.6.2.md)
