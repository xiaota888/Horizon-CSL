# Horizon CSL 0.2.7.0 Java ProfileCache 兼容读取

Java v15.1 的 `profile/ProfileCache.java::saveLocalProfile/loadLocalProfile` 把 `UserProfile` 序列化为 `ProfileCache/<credential>.json`。凭据名由 `MinecraftUtil.getCredential` 决定。JSON 只存字符串形式的 Skin、Cape、Elytra 路径和模型。 `HttpTextureUtil.toHttpTextureInfo` 还会解释 `(LOCAL)`、`(LOCAL_LEGACY)`、`(LEGACY)` 和 `(BASE64)`。这些记录缺少逐槽来源信任与当前连接身份。

## 使用方式

在本次使用的 `CustomSkinLoader` 数据目录启用 `enableLocalProfileCache`，保留原 `ProfileCache` 文件。为确认身份及三个来源槽的玩家创建 `ImportJavaProfiles/<32位小写UUID>.json`。来源名使用配置中唯一的已启用名称，槽位顺序为 Skin、Cape、Elytra。无法确认来源的槽使用 `null`。

```json
{"player":"Alice","record":"GameProfile Alice.json","sources":["LocalSkin","MyProvider",null]}
```

`record` 填原缓存的实际文件名。Legacy 来源必须与当前用户名展开后的对应模板完全匹配。CustomSkinAPI、CustomSkinAPIPlus 和 UniSkinAPI 检查当前根下的 `textures/` 与单个受限 ID。网络纹理重新经过当前 Provider 的 URL、主机、DNS、重定向和解码策略。图形资料加载仅在当前来源出错且全部槽都没有可用资料时读入 Java 映射，现有 Rust 离线快照优先。恢复结果只用于非权威显示。Java 旧缓存和映射原件保留，重复读取不写新的 Profile 记录。

| 验证 | 实际证据 |
|---|---|
| 有效本地 Skin/Cape、损坏图片、缺失文件、部分恢复 | `mapped_java_cache_recovers_independent_local_slots_and_can_retry` |
| Java 标记、来源匹配、局域网 URL、错玩家或 UUID | `remote_bindings_need_an_exact_source_and_cannot_treat_markers_as_urls` 及上述集成测试 |
| 重复执行、首次失败后修复重试、原件字节和文件数 | 同一集成测试重复读入 |
| 远程记录 | 单元测试验证精确来源与拒绝条件，下载使用现有 HTTP 管线。Java 迁移专用的公网端到端记录待验 |

还没有自动推断旧 credential 的 UUID 或来源、对线上已部分成功的资料逐槽补迁移、导入无来源或仅存 Base64 哈希的记录。Java ProfileCache 源码在 `5830503dfce07eb272a58754f3d748ba77415107`，Rust 实现见 `src/profile/java_cache.rs`、`src/profile/resolver.rs::resolve_at_target`。