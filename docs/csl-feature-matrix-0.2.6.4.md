# Horizon CSL 0.2.6.4 功能对照

基准为 Java CSL v15.1 的提交 `5830503dfce07eb272a58754f3d748ba77415107`，Horizon 为 `f1bb66f`。读取了该提交的配置生成器、加载器、JSON API、ProfileCache、HTTP 工具和图像处理路径。下面的“实机”均指本版 Windows 构建。

| 项目 | 上游行为与本版实现 | 验证与缺口 |
|---|---|---|
| 配置、ExtraList、优先级 | Java Config 按插件提供的优先级初始化。Rust 保留既有用户列表、额外字段、ExtraList 和热加载 | 来源顺序、损坏恢复、扩展导入和保留用户设置通过自动化测试 |
| GameProfile、Mojang | 完整 textures Property 含签名。Rust 对服务端属性执行签名、身份和 URL 校验。失败可尝试后续可信源 | 拒绝路径有测试，Windows 集成世界实际产生 verified 事件、Skin 和 Cape。公网在线服加入、换服仍待验 |
| JSON API | LittleSkin / BlessingSkin 使用 CustomSkinAPI，Plus 有独立 POST，UniSkin 解释 model_preference，ElyBy 兼容来源解释纹理 URL，另有 Wynntils 的槽位映射 | 本轮以解析与请求夹具回归为主。未将各站点的历史在线状态计作本版结果 |
| Legacy、OptiFine | 本地模板及三个纹理槽继续沿用既有实现。远程设置 checkPNG 时，选源与 HTTP 缓存均检验 PNG 文件头 | 无效 200 页面回退、本地后续源补齐和缓存恢复实测。公网默认 OptiFine 取得 64×32 披风，默认配置的 checkPNG 为 false |
| Profile、缓存与网络 | 按 UUID、属性和信任上下文管理资料。已确认空纹理、网络失败和资料失败分别处理。条件请求沿用 ETag/Last-Modified | 本机 HTTP 200/304、失败保留、缓存过期、签名拒绝和旧缓存策略测试通过。Java 磁盘缓存格式与 Rust 并非逐字节通用。HTTP、DNS、IP、跳转仍受策略约束 |
| Skin | Classic、Slim、旧 UV、透明和高清沿用现有管线。新实现对 256 图集的标准玩家外层逐纹素取 alpha | 两种真实模型共 72 面经过 CPU 检查；Windows 实机检查了 Classic 前后视角。Slim 的 GPU 画面仍待单独复测 |
| Cape、Elytra | Java 槽位分别解析。Horizon 保留独立鞘翅和披风，PNG 帧表及 .png.mcmeta 是已有动画路径 | 实机取得静态披风。动画次序、时长、插值、缓存失效、释放与预算通过自动化测试。独立鞘翅、透明动画逐帧画面未在本轮复测 |
| Player Head、Tab、旁观者 | 物品或方块 Profile、forceUpdateSkull、Tab 最终状态 revision、旁观目标隔离沿用 r2 | 头颅刷新、删除重入及旁观目标切换通过测试。本轮单玩家集成世界实测 Tab 头像。手持/放置头颅及多人旁观画面待复测 |
| APNG、GIF、Provider 动画元数据 | Java 的 FakeNativeImage、FakeBufferedImage 走单图读取。MinecraftCapesAPI 读取 cape_url。在所审计的 v15.1 代码中未找到对应的多帧调度或站点动画字段消费机制 | Rust 当前只启用 image 的 PNG 特性。APNG 帧时序、GIF 解码播放及站点专有动画元数据仍未实现，本版没有为此添加编解码依赖 |
| 第三方 Java 插件 | Java PluginLoader 可加载站点插件；Rust 已实现内置协议 | 第三方 Java Loader JAR 无原生执行层。需逐个确认实际协议后评估原生适配 |

默认 `loadlist` 依次为 GameProfile、Mojang、LittleSkin、BlessingSkin、ElyBy、TLauncher、GlitchlessGames、LocalSkin、MinecraftCapes、OptiFine、CloakPlus。可选的 CustomSkinAPIPlus、UniSkinAPI 和 WynntilsAPI 不加入默认列表。精确模板在 [默认配置](CustomSkinLoader.default.json)。

Java LegacyLoader 把本地文件存在性与远程 checkPNG 分开。HttpRequestUtil 对响应第 2–4 字节做 PNG 标志检查，然后才写缓存。本版按完整 8 字节 PNG 签名检查；通过文件头仍需通过后续受限解码。Horizon 的 HD 图集、皮肤外层挤出及元数据动画属于宿主渲染能力。原始模组功能与这些增强分别验收。[Java v15.1 源码](https://github.com/xfl03/MCCustomSkinLoader/tree/5830503dfce07eb272a58754f3d748ba77415107/Common/src/main/java/customskinloader) · [Horizon 外层面实现](https://github.com/horizon-rust/horizon/blob/f1bb66f353cf67f2aa4665293fc75c8d91186fc7/crates/horizon-client/src/mobs/skin_layers.rs)
