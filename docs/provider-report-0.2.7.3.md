# Provider 公网与 schema 1 验证

2026-12-05（Asia/Shanghai）以空测试缓存、官方默认清单及当前网络策略复测。原版顺序如下。公网下载解码记录均来自原生 Rust Resolver，HTTP 连通、实机显示分别记录。

| 顺序 | Provider | 本轮结果 |
|---:|---|---|
| 1 | GameProfile | 本机强制 Secure Profile 的真实签名 Skin/Cape 下载、解码、签名 Tab。公网多玩家待验。 |
| 2 | Mojang | 名称和 UUID 流程 HTTP 200，Notch 64×64 Skin 成功解码。未在公网多人服取画面。 |
| 3 | LittleSkin | HTTP 200。Notch 和 printempw 无该次有效纹理。xfl03 的 64×64 Skin、512×256 Cape 下载解码成功。 |
| 4 | BlessingSkin | DNS 与 TLS 成功，Steve HTTP 404，返回 JSON 形态的两字节空内容。未获得正样本。 |
| 5 | ElyBy | 官方默认 HTTP 按策略拒绝；另测 HTTPS 本次 500，未解码。 |
| 6 | TLauncher | Profile HTTPS 200，JSON 返回 HTTP 纹理地址，现有策略拒绝纹理 URL。 |
| 7 | GlitchlessGames | 一次 DNS 成功后 TLS 握手收到 internal error，后续探测和 Rust Resolver 发生 DNS 失败。未获得可解析 Profile。 |
| 8 | LocalSkin | 此来源为本地目录。双端测试世界显示，覆盖独立纹理槽。 |
| 9 | MinecraftCapes | Profile 与专用 CDN 传输可达。默认 Notch 无纹理；测试用配置明确授权专属 CDN 后 james090500 Cape 64×32 下载解码。 |
| 10 | OptiFine | HTTPS 200，Notch 披风成功下载解码为 64×32。 |
| 11 | CloakPlus | 默认以明文 IP 提供皮肤，现有策略拒绝请求。缺合规地址和可用样本。 |

各来源保留在默认清单。复测条件为稳定 DNS/TLS、合规 HTTPS 纹理 URL 和确有皮肤或披风的公开资料。cloudskin.top 仍由用户自行添加。

schema 1 自动测试覆盖版本、JSON Pointer、缺失字段、模板、未知字段、优先级、共享安全检查和坏纹理回退。超时、HTTP 状态及缓存恢复由同一 Resolver 路径的回环专项验证。双端 `provider-plugin` 场景验证健康的 Cape 和独立 Elytra，并在坏 Skin 时呈现后续来源。接口功能限于声明式配置，不执行 JVM 或动态二进制插件。
