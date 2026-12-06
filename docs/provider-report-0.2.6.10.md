# Horizon CSL 0.2.6.10 Provider 验证报告

默认来源按 Java CSL v15.1 的真实顺序排列。默认配置仍有 11 个来源。公网探针用最终 Rust 源码，另用回环环境验证游戏下载和回退。表中的公网结果仅指实际联系公共服务取得的证据。

| 来源 | 本轮实际验证 | 仍待验 |
|---|---|---|
| GameProfile | 固定公开样本验证两份签名并拒绝四种无效组合；f1bb66f roster 包重放 | 公网强制 secure profile 服务器现场签名 |
| Mojang API | Notch 64×64 Skin 已下载、解码；回环 26.3 双端游戏收到合法空名称数组后继续；包含 UUID、UA 隔离回归 | 动态改皮肤的正式账号 |
| LittleSkin | xfl03 的 64×64 Skin 和 512×256 Cape 已公网下载和解码；printempw 无纹理 | 本轮未重做 xfl03 游戏内上身测试，0.2.6.9 已验证放置头颅 |
| BlessingSkin | Notch、Steve、jeb_ 查询无纹理 | 有效公网正样本和实机 |
| ElyBy | 公共默认 HTTP 未授权；回环 Profile 的有效 Cape/Elytra 和无效 Skin 双平台实测 | 真实公网 HTTPS/显式授权 HTTP 正样本 |
| TLauncher | Notch 的 HTTP 纹理被当前安全策略拒绝 | 合规公网纹理正样本 |
| GlitchlessGames | 最终公网请求到达 TLS 握手，收到对端 TLS alert 80 | 服务端 TLS 恢复后继续 |
| LocalSkin | Windows/Linux 实机补齐两个协议玩家的 Skin，Tab 与内联头像区分 | 其他测试中未采用的自定义模板组合 |
| MinecraftCapes | james090500 有效 64×32 Cape，仅专用测试配置显式信任 CDN 的 443 端口后成功解码；默认拒绝同一 CDN | 合规默认途径的正样本及实际游戏上身 |
| OptiFine | Notch 的 64×32 Cape 公网下载并解码 | 本轮游戏实体专项 |
| CloakPlus | 原版默认 HTTP 需授权，本轮未发出公网请求 | 有效公网正样本与实机 |
| 自定义 Legacy、CustomSkinAPI | 本地 / HTTP、checkPNG、Legacy 与 ElyBy 组合逐槽回退；LocalSkin 双端有画面 | 所有合规 URL 和服务器组合 |
| CustomSkinAPIPlus、UniSkinAPI、WynntilsAPI | 请求体、模型映射、本地内联解析、ExtraList 回归 | 公网正样本及实机 |

Provider 元数据阶段允许同一个独立窗口中的远程请求并发，结果按用户配置顺序收集。纹理经过安全验证、实际 HTTP 和解码后才占据槽位。404 或损坏图片局限于明确指定该纹理的槽；对于 Legacy 模板，404/410 仍表示该模板无资源。缓存采用信任作用域与槽角色隔离，敏感 HTTP/DNS/IP/重定向与签名限制继续生效。实际网络记录位于 verification/provider.log、extra-providers.log、more-samples.log、win-http.log、linux-http.log。
