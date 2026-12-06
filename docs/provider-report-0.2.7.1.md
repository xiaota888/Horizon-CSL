# Horizon CSL 0.2.7.1 Provider 公网验证

默认来源为 GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus。顺序已回归验证。测试使用独立空缓存及允许公开访问的样本。HTTP 状态和 TLS 单独探测，Profile 解析和 PNG 使用 Rust Provider。

| 来源 | DNS / TLS / HTTP | JSON、Profile、URL、下载、解码与画面 |
|---|---|---|
| BlessingSkin | DNS 成功，TLS 通过，Steve HTTPS 404 | 未得到有纹理的 Profile，无下载或渲染 |
| ElyBy | 默认 HTTP 由 Core 拒绝；替代 HTTPS DNS/TLS 通过，Notch 204 | HTTPS 无纹理。回环端验证部分 Profile、逐槽 URL 下载和 Cape/Elytra 实机 |
| TLauncher | DNS/TLS 通过，Notch HTTPS 200 | 解析到的明文纹理由现有策略拒绝，无 PNG 或图形证据 |
| GlitchlessGames | 两类探针均 DNS 失败，TLS/HTTP 未到达 | 无 JSON、纹理或图形证据 |
| CloakPlus | 固定明文 IP 不满足默认策略，无 TLS 或 HTTP 探测 | 保留原版配置项，未进行下载 |
| UniSkinAPI | 缺合规的公网端点和正样本 | 模型优先级和 JSON 回归通过。无公开纹理或图形证据 |
| CustomSkinAPIPlus | 缺公开使用的 Plus 端点和正样本 | 现有回环测试验证 POST 与传入服务器地址规则。无公开纹理或图形证据 |
| WynntilsAPI | 上游 Java 注释记录的 Athena HTTPS 路径 DNS/TLS 通过，POST 返回 403 | Rust 探针同样收到 403，未取得可解析数据。内联 Cape/Elytra 和 Base64 在自动化覆盖 |

Mojang Notch Skin 64×64、LittleSkin xfl03 Skin 64×64 与 Cape 512×256、OptiFine Notch Cape 64×32 完成公网下载及解码。MinecraftCapes 的 james090500 Cape 64×32 在测试探针单独授信 CDN 后完成下载及解码。公网探针结果没有作为本轮实机穿戴证据。声明式 Provider 与 Legacy 共同参与双平台回环场景，实际截图和 HTTP 记录单列。