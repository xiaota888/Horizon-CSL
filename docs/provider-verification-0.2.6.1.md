# Provider 公网核验 0.2.6.1

2026-12-04 使用公开样本 Notch，维持 Java CSL v15.1 的默认来源和顺序。公网 HTTPS 探针验证证书、DNS 公网地址并固定连接，重定向重新校验。另用实际 Horizon CSL Rust Resolver 解析同样的来源并下载、解码其可用纹理。HTTP 默认源维持未授权状态。游戏内或本机 HTTP 证据单独列出。 [Java CSL v15.1](https://github.com/xfl03/MCCustomSkinLoader/tree/v15.1)

| 来源 | 方法、默认地址和参数 | 响应及字段 | 本轮 Rust 结果和画面 |
| --- | --- | --- | --- |
| Mojang | `POST https://api.mojang.com/profiles/minecraft`，名称数组。`GET https://sessionserver.mojang.com/session/minecraft/profile/{compactUUID}` | 官方 UUID 和 `properties[].textures`。公开签名探针用 `unsigned=false`，属性内含 `SKIN.url`、可选 `CAPE.url` | 真实 Resolver 下载并解码 64×64 皮肤。实例只启用 Mojang 源时，Notch 名称头像在游戏显示。另有两份真实签名头像的游戏画面 |
| LittleSkin | `GET https://littleskin.cn/csl/{name}.json` | 200，样本返回 `{}`。常规字段 `skins`、`textures`、`cape`、`elytra`，令牌拼到 `textures/` | Resolver 无纹理，游戏显示待验 |
| BlessingSkin | `GET https://skin.prinzeugen.net/{name}.json` | 探针 200，见 `username` 与 `cape` 字段。与 CustomSkinAPI 共用字段 | Resolver 本次无纹理。需有有效资产的公开样本复测 |
| ElyBy | `GET http://skinsystem.ely.by/textures/{name}` | `SKIN/CAPE/ELYTRA.url`，`SKIN.metadata.model` | 需要用户逐主机授权 HTTP，本次未发请求。解析有自动测试，画面待验 |
| TLauncher | `GET https://auth.tlauncher.org/skin/profile/texture/login/{name}` | 200，返回 `SKIN.url`，此样本指向明文 HTTP | Resolver 按原策略拒绝 HTTP 纹理下载，画面待验 |
| GlitchlessGames | `GET https://games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname={name}` | ElyBy 类响应。Windows 公网探针报 TLS alert，WSL Resolver 报 DNS 解析失败 | 未取得可验证纹理，游戏画面待验 |
| LocalSkin | `LocalSkin/{skins,capes,elytras}/{USERNAME}.png` | 直接读取 PNG，限制在 CSL 数据目录 | 本机实机验证不同 64/128/256 皮肤，鞘翅历史证据另见 0.2.6 |
| MinecraftCapes | `GET https://api.minecraftcapes.net/profile/{compactUUID}`，UUID 由 Mojang 解析 | HTTP 200。v15.1 读取 `cape_url`，样本无可解码披风，返回也包含服务商独立动画字段 | Resolver 本次无纹理，动画字段与本项目 `.mcmeta` 扩展分别处理 |
| OptiFine | `GET https://optifine.net/capes/{USERNAME}.png` | 200 `image/png` | Resolver 下载并处理成 64×32 披风，未单独在游戏装备该公网披风 |
| CloakPlus | `GET http://161.35.130.99/capes/{USERNAME}.png` | Legacy PNG | 未得到此明文主机授权，未发请求。游戏显示待验 |
| CustomSkinAPIPlus | 用户配置 `POST {root}{name}.json` | `gameVersion`、`modVersion`、`clientID`、适用时 `serverAddress`。响应与 CustomSkinAPI 一致 | 有本机请求断言，缺可用公开端点和游戏画面 |
| UniSkinAPI | 用户配置 `GET {root}{name}.json` | `model_preference`、`skins`、`cape`，纹理引用 `textures/` | 解析有自动测试，公网样本与画面待验 |
| WynntilsAPI | 用户配置按 UUID `POST`，UUID 来源为 Mojang | `user.cosmetics.texture` Base64、`hasCape`、`hasElytra` | 解析有自动测试，缺具有有效化妆品的公网样本 |

非默认来源需要用户配置端点，有效玩家名称或对应的公开化妆品记录。Windows 探针与 WSL Resolver 的原始输出分别保存为 `provider-probe.json` 和 `provider-live.log`。 [功能矩阵](csl-feature-matrix-0.2.6.1.md)
