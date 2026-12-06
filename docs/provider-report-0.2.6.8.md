# 0.2.6.8 Provider 验证

对照 Java CSL v15.1 提交 `5830503dfce07eb272a58754f3d748ba77415107` 的 `Config.initConfig`、`loader/*` 与 `loader/jsonapi/*`。默认顺序见下表。默认 URL 和模板可在源码包 `docs/CustomSkinLoader.default.json` 核对；本次未修改默认来源。探针通过最终版 Resolver、下载策略及 PNG 解码器逐个请求，样本玩家 Notch，开始时使用新的磁盘缓存目录。结果保存在 `verification/provider.log`。未返回纹理不能区分“该用户未上传”和“该服务对其他用户也如此”。

| 顺序 / 来源 | 请求与字段 | 自动化 | 本轮网络结果 | 真实图像 | 本轮游戏 |
|---|---|---|---|---|---|
| 1 GameProfile | 从 roster 读取完整 textures 属性、签名与 UUID，解码 SKIN/CAPE | 2 个公开签名样本通过，4 次篡改拒绝 | 录制样本经 f1bb66f 编解码重放；公网在线服未测 | 两份样本的皮肤像素不同，一份声明披风 | 本机离线服；无实时签名 roster |
| 2 Mojang | POST 名称数组，GET session Profile，解析 Base64 textures | 名称缓存与字段通过 | 公网成功；官方旧 HTTP 纹理链接按现有规则升级 HTTPS | Skin 64×64 | 未单独用该来源验收 |
| 3 LittleSkin | GET 名称.json，skin/cape/elytra 及 skins、textures | CustomSkinAPI 合并顺序通过 | 查询后无纹理 | 未取得 | 未单验 |
| 4 BlessingSkin | 同上，独立根地址 | 共用解析通过 | 查询后无纹理 | 未取得 | 未单验 |
| 5 ElyBy | GET root+名称，SKIN.url、metadata.model、CAPE.url | 共用解析通过 | 默认 HTTP 未获逐主机许可，拒绝发送 | 无 | 未单验 |
| 6 TLauncher | 同 ElyBy，独立 HTTPS 根地址 | 共用解析通过 | 公网资料返回 Skin，纹理地址 HTTP 未获许可 | 取图被拒绝 | 未单验 |
| 7 GlitchlessGames | GET nickname 查询，ElyBy 格式 | 共用解析通过 | 最终探针 DNS 解析失败 | 无 | 未单验 |
| 8 LocalSkin | Legacy 本地用户名三槽模板及模型选项 | 本地路径、各槽、优先级通过 | 不适用 | 受控 PNG | 双平台同一 Legacy 加载路径；场景配置用了自定义本地模板 |
| 9 MinecraftCapes | GET root+无连字符 UUID，取 cape_url | 字段解析通过 | 查询后无纹理 | 未取得 | 未单验 |
| 10 OptiFine | GET 用户名.png；披风尺寸规范化 | UV 填充通过 | 公网成功 | Cape 64×32 | 本轮游戏披风使用本地夹具；站点未单验 |
| 11 CloakPlus | Legacy 披风 URL 模板 | 共用 Legacy 路径通过 | 默认 HTTP 未获逐主机许可，拒绝发送 | 无 | 未单验 |
| 自定义 CustomSkinAPIPlus | 向名称.json POST clientID、gameVersion、modVersion；公开服上下文可带 serverAddress | 请求体、ID 持久化及局域网隐私通过 | 本机 HTTP | 公网未取图 | 未单验 |
| 自定义 UniSkinAPI | GET 名称.json，按 model_preference 从 skins 取模型，另取 cape | 解析通过 | 公网未测 | 公网未取图 | 未单验 |
| 自定义 WynntilsAPI | 远端向 root POST 标准 UUID；本地直接读 JSON，user.cosmetics.texture 映射 cape 或 elytra | 内联数据、本地离线解析通过 | 公网未测 | 本地样本 | 未单验 |
| 自定义 Legacy | USERNAME、UUID、STANDARD_UUID；Skin、Cape、Elytra 独立取值 | HTML 冒充 PNG、失败槽、后续来源补齐通过 | 本机 HTTP | 本地及 OptiFine | Windows 多人和头颅；Linux 多人 |

本版仍按配置顺序合并，普通玩家在非全量模式首个非空结果即止。头颅在取得皮肤前继续。Legacy 保留首次错误分类，成功槽可以更新；发生错误的组合不写成权威磁盘副本。用户对 HTTP 和额外主机的授权仍须按主机与端口配置。
