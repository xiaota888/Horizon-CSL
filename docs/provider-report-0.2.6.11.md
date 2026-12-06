# Horizon CSL 0.2.6.11 Provider 报告

前 11 行按官方默认来源顺序。公网探针使用本轮 Rust 源码及独立空缓存。图形客户端的回环 HTTP 场景反复返回畸形元数据、404、损坏 PNG，有效后续来源用于验证回退。

| 来源 | 公网/现场证据 | 自动化、回环及待验 |
|---|---|---|
| GameProfile | 原版 26.3 安全资料回环服已用真实 Microsoft/Mojang 服务登录。PlayerInfo 属性 RSA/SHA-1 验证成功并解码 Skin、Cape | 两个固定公开样本与四种拒绝另行重放；公网托管服远端玩家待验 |
| Mojang | Notch 64×64 Skin 下载解码通过 | 回环合法空名单、畸形会话封套、UUID 不符和合法空会话分别验证 |
| LittleSkin | xfl03 的 Skin 64×64、Cape 512×256 下载解码通过 | printempw 无纹理；0.2.6.10 之前的头颅画面为历史证据 |
| BlessingSkin | Notch、Steve、jeb_ 未取得纹理 | 仍需正样本 |
| ElyBy | 默认 HTTP 未有明确授权 | 两平台回环实机验证法定 Cape/Elytra 与坏 Skin 组合；公网正样本待验 |
| TLauncher | 返回的 HTTP 纹理被安全策略拒绝 | 待具备合规 HTTPS 纹理 |
| GlitchlessGames | TLS 握手返回 alert 80 | 待服务可用 |
| LocalSkin | 本地不适用公网探针 | 两平台以本地皮肤补位，并在实体、Tab 和聊天内联对象中分别显示 |
| MinecraftCapes | james090500 的 64×32 Cape 在仅测试用的 CDN 443 授信下解码 | 默认拒绝该 CDN。此次未在游戏上身 |
| OptiFine | Notch 64×32 Cape 下载解码通过 | OptiFine 补边回归通过 |
| CloakPlus | 原版 HTTP 需要用户授权，未向该地址请求 | 待合规正样本 |
| CustomSkinAPI/Plus | LittleSkin 使用 CustomSkinAPI | 顶层/模型纹理数字标量、errno、容器类型、Plus 请求体及客户端 ID 回归 |
| UniSkinAPI | 无当前公网正样本 | 模型偏好顺序、Gson 标量及错误结构自动化 |
| WynntilsAPI | 无当前公网正样本 | 本地内联与无 padding Base64、字符串布尔专项通过 |
| 自定义 Legacy | 无共同公网站点 | 本机 PNG 检查、模板、404/503/坏图逐槽回退 |

ZIP 中的 `verification/provider.log` 和 `more-samples.log` 记录公网探针，`win-http.log`、`linux-http.log` 记录游戏实际回环请求。`online-signature-evidence.json` 记录在线服实际验证。`roster.log` 是固定样本协议重放。
