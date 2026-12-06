# Horizon CSL 0.2.7.2 Java ProfileCache

上游使用 `MinecraftUtil.getCredential` 的 GameProfile 字符串和 `ProfileCache.loadLocalProfile`。本轮使用 Mojang 官方 Authlib JAR 运行测试，得到三个格式样本。

| Authlib | 空 PropertyMap 凭据形态 |
|---|---|
| 10.0.77 | `GameProfile[id=…, name=Alice, properties={}]` |
| 6.0.54 | `com.mojang.authlib.GameProfile@<hex>[id=…,name=Alice,properties={}]` |
| 1.5.25 | 同上，增加 `,legacy=false` |

现代记录优先使用精确文件名及原版小写读法。没有现代记录时，在缓存目录有界枚举旧凭据。身份哈希不作为身份证明，匹配当前 UUID、名称及空 PropertyMap 后还须有唯一候选。最多检查 4096 项，多记录命中或达到边界时保留原件，交由用户显式映射。Java 记录中的非空属性、未核实格式和 BASE64 假地址仍不自动读取。

自动迁移每槽独立匹配当前唯一已启用的 Legacy 模板，支持 `{USERNAME}`、`{UUID}`、`{STANDARD_UUID}`。自动模式允许来源显示名变更，前提是当前模板仍精确命中。显式映射继续按用户指定来源名校验，改名后需要更新映射。远程 URL 重新应用现有 Core 校验；模板即使只改变地址也不能继承旧引用。已有 Rust 权威槽始终优先，Java 恢复值不写进权威快照。各槽解码失败各自回退，原 Java 文件保持字节不变。

本轮旧凭据和 UUID 模板新测试覆盖源改名、ID/名称不符、多候选、安全跳过及原件保存。单槽、三槽、坏图、局部缓存、URL 变化和补齐后重试的基线测试全部保留。公网旧 Java 远程记录的端到端正样本仍缺。