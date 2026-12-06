# Horizon CSL 0.2.6.9 Provider 验证报告

依据 Java CSL v15.1 的 Config.initConfig 和各 IDefaultProfile.getPriority。下表按默认顺序排列；额外协议列在末尾。探针用同一份最终 Rust 库、为每个样本新建缓存目录。真实游戏的回环服务有意模拟不同响应，公网列仅记真实站点。用户名型来源无需用户具有 Mojang 账号；非 Mojang 探针可用零作本地缓存标识，既不发给该站，也不作为已验证账号。

| 来源 | 请求与合并 | 本轮公网结果 | 本轮真实游戏 |
|---|---|---|---|
| GameProfile | 使用 roster 的属性值和签名，检查 UUID、域名、RSA/SHA-1 | 固定公开样本重放 2 个成功、4 项拒绝；无公开在线服现场 | 本机离线服，不含实时签名 |
| Mojang | 名称数组 POST → UUID → GET session → properties.textures，Skin/Cape/Elytra 各槽解析 | Notch 成功，Skin 64×64；官方 HTTP 纹理链接按主机规则升级 HTTPS | 回环实际测到名称查询为空后继续；官方样本未单独上屏 |
| LittleSkin | GET 名称.json；skins 然后 textures，同名模型覆盖；取 root/textures/hash | **xfl03 的 Skin 64×64、Cape 512×256 已下载解码**。Notch、printempw 查询无纹理 | Windows 切换为单一 LittleSkin 来源，读取 xfl03 资料，放置头颅从金色变成灰白色；实际游戏 Profile 与独立探针纹理哈希相符。披风尚未用该玩家实体单验 |
| BlessingSkin | 与 LittleSkin 共用 CustomSkinAPI，独立根和 HTTP 缓存 | Notch、Steve、jeb_ 均未取得纹理 | 未单验 |
| ElyBy | HTTP 根加名称，解析 SKIN.url 与模型、CAPE/ELYTRA | 默认 HTTP 未获逐主机授权，未发出 | 回环 ElyBy 协议的合法 Cape 与非法 Skin 测试通过 |
| TLauncher | HTTPS 根加名称，ElyBy 字段 | Notch 资料中的 HTTP 纹理被策略拒绝；无解码 | 未单验 |
| GlitchlessGames | 根地址附 nickname 查询，ElyBy 字段 | Notch 的最终请求 DNS 失败 | 未单验 |
| LocalSkin | Legacy 用户名模板，皮肤/披风/翼独立路径 | 不适用 | 两个平台本地皮肤补齐均有画面，Windows 独立翼 |
| MinecraftCapes | 先取 Mojang UUID，按 compact UUID 查 cape_url | Notch 无纹理。james090500 资料返回 CDN，默认策略拒绝。在专用探针仅信任 textures.minecraftcapes.net:443 后成功解码 64×32 Cape；禁止 HTTP 和私网仍生效 | 未单验 |
| OptiFine | HTTPS 用户名.png，按比例补齐披风 | Notch 64×32，下载并解码 | 本轮未单验该站 |
| CloakPlus | Legacy 官方 HTTP 披风模板 | 默认 HTTP 未获许可，未发出 | 未单验 |
| CustomSkinAPIPlus | POST 名称.json，clientID、gameVersion、modVersion；服务端地址有隐私限制 | 本机请求体通过；公网未测 | 未单验 |
| UniSkinAPI | GET 名称.json，model_preference、skins、cape | 解析回归通过；公网未测 | 未单验 |
| WynntilsAPI | 远端向 root POST 标准 UUID，本地 JSON 直接读取；按 hasCape/hasElytra 选槽 | 本地内联解析通过；公网未测 | 未单验 |
| 自定义 Legacy | 支持 USERNAME、UUID、STANDARD_UUID、checkPNG | 本机 404/503/HTML 回退与 PNG 检查通过 | 本地模板用于双平台场景 |

**缓存与顺序。** 新版把 Mojang 名称查询绑定到已校验端点、名称、实际 User-Agent 和当前信任配置。合法空数组给后续来源留下权威结果，坏 JSON/UUID 和网络失败仍区分。默认 11 项、ExtraList 优先级和用户自定顺序无改动。Java 的来源并发提交时机与 Rust 的单身份顺序请求仍不同。

**归档证据。** verification/provider.log、公共补充样本日志、roster.log、littleskin-game-profile.json、win-http.log 与 linux-http.log。公共测试未修改项目默认信任域名、未设置代理为运行时默认值。
