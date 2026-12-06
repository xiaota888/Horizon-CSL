# Horizon CSL 0.2.7.1 Java ProfileCache 逐槽迁移

Java v15.1 的 `ProfileCache.saveLocalProfile/loadLocalProfile` 使用 `MinecraftUtil.getCredential` 产生的文件名。目标版本的 Authlib 10.0.77 实际运行输出为 `GameProfile[id=00000000-0000-0000-0000-00000000002a, name=Alice, properties={}]`。JSON 的 `UserProfile` 保存 Skin、Cape、Elytra 与模型，缺少独立信任元数据。

- 自动模式只读当前 UUID 与名称的空 PropertyMap 凭据文件，兼容 Java 小写读法。每槽还必须唯一匹配已启用的 Legacy 模板，而且模板包含 `{USERNAME}`。既有 `ImportJavaProfiles/<32位UUID>.json` 映射优先，继续支持 Legacy 和有明确来源的 CustomSkinAPI、CustomSkinAPIPlus、UniSkinAPI 纹理。
- 优先使用当前来源和通过验证的 Rust 缓存。首源模式仍保留首个有结果的来源。启用全纹理合并时 Java 缓存补缺失槽，只有迁移的 Skin 决定其模型。头颅只补 Skin。失败的槽独立保留错误，成功的槽可继续绘制。
- `enableLocalProfileCache` 启用才走迁移。当前 Server Profile 验证拒绝时不读取缓存。Java 值不写进 Rust Profile 快照，原 Java 文件不改写，下一次加载仍重新验证当前来源和纹理。纹理按 Core 规则缓存。
- BASE64 假地址、歧义来源、路径越界和来源不匹配都被拒绝。自动模式缺少可核对的玩家信息、非空 PropertyMap、未知凭据格式或只有哈希的记录时保留原件，可用人工验证的显式映射补齐。拒绝远程明文或未授权主机的规则继续适用。

| 场景 | 证据 |
|---|---|
| 单槽 Skin、Cape、Elytra | `each_java_slot_is_independent_and_requires_the_current_explicit_source` |
| 三槽、坏 Elytra、已存在有效 Rust Skin、重试 | `java_slots_fill_both_live_and_rust_disk_without_persisting_java_values` |
| 旧记录坏图与部分恢复、UUID/名称隔离 | `mapped_java_cache_recovers_independent_local_slots_and_can_retry` |
| 远程变更、失信 URL、来源改名 | `remote_bindings_need_an_exact_source_and_cannot_treat_markers_as_urls`、单槽测试 |
| 上线、内存、磁盘顺序 | 上述合并测试覆盖相同 Resolver 及新 Resolver。先在 0.2.7.0 复现，具体见 `verification/red.log` |

远程迁移的验证分为单元测试与沿用的 Core HTTP 审核。本轮缺真实旧 Java 缓存中远程数据的公网端到端正样本。