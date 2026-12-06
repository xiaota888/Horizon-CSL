# 0.2.7.5 Provider 公网复审

2026-12-05（Asia/Shanghai）以 Java CSL v15.1 官方清单和顺序执行独立缓存抽样。公网上的传输、解析、下载和解码记录与游戏内显示证据分开。

| 顺序 | Provider | 结果 |
|---:|---|---|
| 1 | GameProfile | 本机强制 Secure Profile 证据见签名报告。 |
| 2 | Mojang | DNS/TLS 成功，HTTP 200，Rust Resolver 下载解码 Notch 64×64 Skin。 |
| 3 | LittleSkin | DNS/TLS 成功，HTTP 200。Notch 和 printempw 无有效纹理。xfl03 的 64×64 Skin 与 512×256 Cape 已下载解码。 |
| 4 | BlessingSkin | DNS/TLS 成功，Steve HTTP 404，响应为两字节 JSON。无正样本。 |
| 5 | ElyBy | 默认 HTTP 由策略拒绝。单独 HTTPS 样本返回 204，无 PNG。 |
| 6 | TLauncher | HTTPS Profile 200，JSON 返回 HTTP 皮肤 URL，现有策略拒绝下载。 |
| 7 | GlitchlessGames | 探测发生 DNS 失败，Rust 请求另一次到 TLS 层收到 internal error。无可解析 Profile。 |
| 8 | LocalSkin | 本地来源。双端单人和多人已显示，含动画与高清素材。 |
| 9 | MinecraftCapes | API 和专用 CDN 为 HTTPS 200。默认 Notch 无纹理，隔离配置对专属 CDN 显式授信后取得 james090500 的 64×32 Cape 并解码。 |
| 10 | OptiFine | DNS/TLS 成功，200，Notch Cape 解码成 64×32。 |
| 11 | CloakPlus | 默认明文 IP 由策略拒绝，未取得合规正样本。 |

公网复测需要返回有纹理 Profile 的公开用户、稳定 DNS/TLS 及现有规则接受的 HTTPS 纹理源。schema 1 声明式接口、坏图逐槽回退与 Provider 优先级通过既有用例和双端回环实机场景。原版 11 项默认顺序保留，cloudskin.top 由用户手动配置。
