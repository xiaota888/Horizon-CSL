# Provider 公网核验 0.2.6.2

2026-12-04 在 Windows 进行 DNS、TLS、HTTP 和响应字段探测，以 WSL 中的实际 Rust Resolver 进行下载与 PNG 解码，以 Windows Horizon 检查游戏显示。HTTP 仍需逐主机授权。Java CSL v15.1 默认顺序为 GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus。默认实现和 JSON 已与 0.2.6.1 基线逐字节比较。 [Java CSL v15.1 源码](https://github.com/xfl03/MCCustomSkinLoader/tree/v15.1)

| 来源 | v15.1 请求及映射 | 本轮公网 / 本机测试 | 本轮游戏结果 |
| --- | --- | --- | --- |
| GameProfile | 从服务器 roster 读取完整 textures 属性。解析 `SKIN/CAPE/ELYTRA` | Mojang 公钥 HTTPS 200，两份真实公开签名样本通过，属性和签名摘要在 roster 和 Resolver 间一致 | 本机在线认证服的正式账号皮肤、披风、Tab 显示，断开后重连恢复 |
| Mojang | `POST https://api.mojang.com/profiles/minecraft` 名称数组，再 GET sessionserver 的 UUID 档案 | Resolver 获取 Notch 64×64。独立探针 `unsigned=false` 返回完整签名属性 | 本轮有签名 roster 实机证据。直接按名查询的 Mojang 源本轮下载解码通过 |
| LittleSkin | GET `https://littleskin.cn/csl/{name}.json`，`skins/default`、`cape` 等 | Notch 200 空对象；jeb_、Steve 200，真实 Resolver 下载并解码两张 64×64 PNG | 隔离实例仅启用 LittleSkin，聊天内联头像实机显示 |
| BlessingSkin | GET `https://skin.prinzeugen.net/{name}.json`，CustomSkinAPI 字段 | Notch 200 有 `username/cape`、无可用纹理。jeb_、Steve 404 | 待可用公开资产 |
| ElyBy | GET `http://skinsystem.ely.by/textures/{name}`，`SKIN/CAPE/ELYTRA.url`、模型元数据 | 默认 HTTP 需授权，未请求。相同路径独立 HTTPS 探针 204；解析有自动测试 | 待授权或有效资产 |
| TLauncher | GET `https://auth.tlauncher.org/skin/profile/texture/login/{name}`，ElyBy 结构 | Notch HTTPS 200，返回明文纹理 URL，真实 Resolver 拒绝。独立探针把该地址的 scheme 改为 HTTPS 后取到 PNG 200，默认 Provider 无改动 | 默认链路未通过，待服务端提供安全 URL 或逐主机授权 |
| GlitchlessGames | GET `https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname={name}`，ElyBy 结构 | 本轮 Windows 和 WSL 均 DNS 解析失败 | 待服务或网络恢复 |
| LocalSkin | `LocalSkin/{skins,capes,elytras}/{USERNAME}.png` | 自动化覆盖路径、尺寸和像素，本轮多人回归本地皮肤 | 64、128、256 多人样本和目标热更新显示 |
| MinecraftCapes | GET `https://api.minecraftcapes.net/profile/{compactUUID}`，v15.1 读取 `cape_url` | Notch、jeb_、Steve JSON 200，未得到有效披风。响应中的独立动画字段未接入 | 待有披风的公开样本 |
| OptiFine | GET `https://optifine.net/capes/{USERNAME}.png` | Notch 200 `image/png`，真实 Resolver 产生 64×32 披风 | 隔离实例用同一 Legacy Provider 指向该公网上的固定 Notch 资产，测试实体显示 OF 披风。默认模板的实名实体链路待验 |
| CloakPlus | GET `http://161.35.130.99/capes/{USERNAME}.png` | 默认明文地址未授权，未请求 | 待安全端点或逐主机授权 |
| CustomSkinAPIPlus | POST `{root}{name}.json`，游戏和模组版本、clientID、适用时 serverAddress，响应同 CustomSkinAPI | 现有本机 HTTP 请求合同测试通过 | 缺已知公开端点及可用资产 |
| UniSkinAPI | GET `{root}{name}.json`，`model_preference/skins/cape` | 现有响应解析自动测试通过 | 缺已知公开端点及可用资产 |
| WynntilsAPI | 按 UUID POST，`user.cosmetics.texture`、`hasCape/hasElytra` | 现有响应解析自动测试通过 | 缺公开化妆品样本 |

ExtraList JSON/TXT、去重和配置热加载仍走现有代码。探针响应、Resolver 输出和游戏截图见交付包。 [功能矩阵](csl-feature-matrix-0.2.6.2.md) · [测试报告](test-report-0.2.6.2.md)
