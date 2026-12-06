# Horizon CSL 0.2.7.0 Provider 报告

前 11 项按 Java CSL v15.1 默认优先级排列。公网 Rust 探针以每个来源及测试用户独立空缓存运行。 `provider-transport.log` 另以公开 HTTPS 做 DNS、TLS、HTTP 诊断。公网采样、回环服务和固定样本各有独立日志。

| 来源 | 本轮实际结果 |
|---|---|
| GameProfile | 正式账号加入本机原版 26.3 服，`online-mode` 和 `enforce-secure-profile` 同时开启。RSA/SHA-1 验证并解码 Skin、Cape。固定样本另有 2 个合法、4 个拒绝。公网托管名册待验 |
| Mojang | Notch 元数据 HTTPS 200，64×64 Skin 已下载解码 |
| LittleSkin | xfl03 HTTPS 200，64×64 Skin 和 512×256 Cape 已下载解码。printempw 无纹理 |
| BlessingSkin | Steve HTTPS 404。本轮 Notch、Steve 无有效纹理 |
| ElyBy | 默认 HTTP 由逐主机信任规则拒绝。独立三槽解析与下载回退在回环游戏验证 |
| TLauncher | 公开 HTTPS 元数据 200。Notch 响应内的 HTTP 纹理被现有策略拒绝，待合规样本 |
| GlitchlessGames | Rust 探针遇 DNS 失败。独立 HTTPS 探针解析成功，TLS 返回 internal error，未收到 HTTP 响应 |
| LocalSkin | 本地两模型 512/1024、多纹理槽随配置切换在双平台游戏测试 |
| MinecraftCapes | 原版 API HTTPS 200。james090500 64×32 Cape 使用单独测试配置给 `textures.minecraftcapes.net:443` 信任后下载解码。默认配置无额外 CDN 授信 |
| OptiFine | Notch HTTPS 200，64×32 Cape 已下载解码 |
| CloakPlus | 默认 HTTP 需显式信任，公网待验 |
| CustomSkinAPI / Plus | LittleSkin 公网正样本覆盖 CustomSkinAPI。Plus 客户端 ID、限定服务器地址传递、JSON 与缓存回归在自动化中有证据 |
| UniSkinAPI | 自动化覆盖模型优先级、标量和错误响应。缺公网正样本 |
| WynntilsAPI | 自动化覆盖本地内联、缺 padding Base64、字符串布尔、图像验证。缺公网正样本 |
| 自定义 Legacy | 双端游戏测试实际读取本地及后续来源。HTTP 回环还覆盖坏图、404 和成功的 Cape/Elytra |

`verification/roster.log` 是不同公开 Profile 的固定协议重放，`online-signature-evidence.json` 是本机原版服现场属性。