# 0.2.6.3 皮肤源验证

## 收尾复核

R2 的生产 Resolver 使用独立冷缓存。Mojang 的 Notch 与 LittleSkin 的 jeb_ 均得到 64×64 皮肤，OptiFine 原始用户名模板得到 Notch 的 64×32 披风，三个来源分别写入一条权威资料缓存，达到 L4。修订构建未取得游戏画面，L5 待验。BlessingSkin 与 MinecraftCapes 的 Notch 样本均无可用纹理。Glitchless 本次 TLS 握手收到 alert 80。ElyBy 和 CloakPlus 的 HTTP 默认请求按策略拒绝，独立 ElyBy HTTPS 对照返回 500。TLauncher 资料成功，纹理被明文策略拒绝。其余协议维持下表所列本地验证层级。本轮直接 HTTP 状态见 provider-http.json，生产运行见 providers.log。

## 原候选逐站记录与 v15.1 映射

2026-12-04。对照 Java CSL v15.1 的 GameProfileLoader、MojangAPILoader、LegacyLoader、JsonAPILoader 和 loader/jsonapi。默认配置与上版按字节核对。下表的序号是默认优先级。网络诊断只查询公开样本，未提供任何站点账户。L0 为源码，L1 为单元或夹具，L2 为收到真实成功 HTTP 响应，L3 为下载并解码资源，L4 为生产 Resolver 从身份得到有效资源。本轮游戏实体图像另列为 L5。各等级按实际达到的环节记录，304 或空 JSON 不构成资源成功。

| 顺序与来源 | 协议和请求 | 本轮证据 | 后续复测条件 |
|---|---|---|---|
| 1 GameProfile | 服务器 ADD_PLAYER 原始 textures value 和 signature，非站点 | L4。两份新取的公开签名属性经 f1bb66f 编解码和 RSA/SHA-1 校验，产生不同皮肤地址和像素。独立 sessionserver 和公钥请求均 200 | 正式在线服同账号换肤、重连需分别采证 |
| 2 Mojang | 名称数组 POST api.mojang.com/profiles/minecraft，再 GET sessionserver.mojang.com/session/minecraft/profile/{UUID} | L4。Notch 64×64，独立 ProfileCache 写入 1 项。Rust 日志保留资料内 URL；Mojang 纹理由安全层按官方主机规则处理 | 默认源在游戏内按名命中需单独验收 |
| 3 LittleSkin | GET littleskin.cn/csl/{name}.json，再取同根 textures/{hash} | L4。Notch 200 空对象；jeb_ 200，原模板下载并解码 64×64，磁盘 ProfileCache 1 项；Steve 的直接 JSON 200 | 见实机段 |
| 4 BlessingSkin | GET skin.prinzeugen.net/{name}.json，映射 skins、cape | L2。Notch 200，Resolver 无纹理；jeb_、Steve 404 | 需要有可公开读取资源的用户名 |
| 5 ElyBy | HTTP skinsystem.ely.by/textures/{name} | L1。未授权明文，生产 Resolver 拒绝。独立 HTTPS 对照 204 | 安全源或用户精确授权后的有效样本 |
| 6 TLauncher | HTTPS auth.tlauncher.org/skin/profile/texture/login/{name}，返回 SKIN.url | L2。资料 200，原始纹理 URL 为 HTTP，下载被拒绝；独立改为 HTTPS 的资源 200 | 服务返回 HTTPS 或用户逐主机授权 |
| 7 GlitchlessGames | HTTPS games.glitchless.ru/api/minecraft/users/profiles/textures/?nickname={name} | L1。Windows TLS alert，WSL 另见 DNS 失败，均无有效 HTTP 状态 | 域名和 TLS 恢复后按同一名称复测 |
| 8 LocalSkin | LocalSkin/{skins,capes,elytras}/{USERNAME}.png | 无网络环节；本地运行层自动测试读图、刷新并隔离 UUID | 本轮独立鞘翅和头颅画面另验 |
| 9 MinecraftCapes | GET api.minecraftcapes.net/profile/{compactMojangUUID}，v15.1 读取 cape_url | L2。Notch、jeb_ 资料 200，含 cape_url、animated_cape_url 和 animatedCape 字段，本轮样本未得到可解码披风。解析器未接站点动画扩展 | 需要公开可用静态与动画样本 |
| 10 OptiFine | Legacy GET https://optifine.net/capes/{USERNAME}.png，无资料 JSON | L4。使用原默认模板和独立冷缓存，Notch 请求 200，下载并处理为 64×32，权威资料写入 1 项 | 见实机段 |
| 11 CloakPlus | Legacy HTTP 161.35.130.99/capes/{USERNAME}.png | L1。默认策略拒绝明文，未发公网请求 | 安全端点或用户精确授权 |
| 非默认 CustomSkinAPIPlus | POST {root}{name}.json，包含 modVersion、gameVersion、clientID 和可选 serverAddress | L1。本机 HTTP 合同测试与 CustomSkinAPI 字段解析 | 用户指定可用端点并授权发送协议所需字段 |
| 非默认 UniSkinAPI | GET {root}{name}.json，映射 model_preference、skins、cape | L1。解析器夹具 | 需可用站点及公开样本 |
| 非默认 WynntilsAPI | 按 UUID POST root，读取 user.cosmetics.texture 及披风、鞘翅标志 | L1。解析器夹具；Java 注册中默认项被注释 | 需站点及公开化妆品样本 |

每个生产 Resolver 测试只在新目录启用待测的原始默认条目，并打开磁盘 ProfileCache 以检验写入。优先级与全列表合并由原有回归测试覆盖。直接 HTTP 探针与 Resolver 在不同进程运行，脚本保存了各自的 DNS、TLS、状态和资源结果；未从单独探针推断 Resolver 内每次请求的状态码。逐站原始记录见交付的 provider-probe.json、provider-final.log、roster-probe.log。

**L5 场次**。两名用于精确匹配公开样本名称的本地协议测试玩家已进入回环服务器。配置采用默认的 LittleSkin 和 OptiFine 模板；仅修改专用观察实例的测试列表。截止打包核验，尚无最终观察客户端的实体截图，因此两站均以 L4 结算。
