# Horizon CSL 0.2.7.2 Provider 公网验证

以下为 Java v15.1 默认清单及顺序。探针使用独立空缓存。状态探针保留响应代码、内容类型及重定向字段。未降低 Core 的 DNS/IP、TLS、信任域和纹理解码限制。

| 来源 | 最终状态与复测条件 |
|---|---|
| GameProfile | 本机原版在线服正式签名、Skin/Cape 诊断与 Tab 实机通过。公网远端名册待验 |
| Mojang | Notch，DNS/TLS 正常、HTTP 200、64×64 Skin 下载解码成功 |
| LittleSkin | xfl03，DNS/TLS 正常、HTTP 200、64×64 Skin 与 512×256 Cape 下载解码成功 |
| BlessingSkin | Steve，DNS/TLS 正常，HTTP 404，JSON 两字节，无可渲染资料。需要当前有效的有纹理用户名 |
| ElyBy | 原默认 HTTP 由策略拦截。额外测试 HTTPS 同路径，DNS/TLS 正常、204 无正文、无重定向。需 HTTPS 有效纹理 Profile |
| TLauncher | HTTPS 200 JSON，82 字节、无重定向。Rust 解析后发现纹理 URL 为未授权 HTTP，下载拒绝。需返回合规 HTTPS 样本 |
| GlitchlessGames | 本轮两套探针 DNS 失败，TLS/HTTP 未发生。需可解析域名和当前端点 |
| LocalSkin | 不涉及公网传输。双端实体、头像和头颅场景已验 |
| MinecraftCapes | 公网 DNS/TLS 正常，API 200。james090500 的 64×32 Cape 在独立测试 CDN 授信下下载解码。默认配置没有新增信任 |
| OptiFine | DNS/TLS 正常、HTTP 200、Notch 64×32 Cape 下载解码成功 |
| CloakPlus | 原默认直接使用 HTTP IP，当前规则先行拒绝。没有域名解析、TLS 或公网数据；需要现有策略下的授权样本 |

正样本下载解码与图形画面分别记录。0.2.7.2 双端用回环 HTTP 验证 Provider 与裸图渲染回退。公网探针未作为图形穿戴证据。未列入默认清单的 Wynntils Athena 路径实际 DNS/TLS 正常、POST 403。UniSkinAPI 与 CustomSkinAPIPlus 仍缺可核验公网端点及正样本。