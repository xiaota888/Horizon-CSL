# Java CSL v15.1 功能审计 · Horizon CSL 0.2.6.8

官方提交 `5830503dfce07eb272a58754f3d748ba77415107`。Java 路径相对 Common/src/main/java/customskinloader，Rust 路径相对 src。表中“基线”指已逐项核对文件校验值的 0.2.6.7 证据。下表保留开发前的观察，并标注本轮修复；本轮网络与游戏证据以同版本 Provider、测试报告和下方明细为准。网络列中的“本机”指回环 HTTP 实验。未有有效玩家样本的站点不作可用性保证。

| 官方功能 | 官方文件及方法 | Rust 文件及方法 | 状态 | 自动化 | 网络 | 游戏 | 差异及后续 |
|---|---|---|---|---|---|---|---|
| 生成默认源与优先级 | config/Config.initConfig；各 IDefaultProfile.getPriority | config/defaults::sources | 完整 | 顺序、默认文件 | 不适用 | 本地配置启动 | 11 项。按用户列表查找，ExtraList 可排在 GameProfile 前 |
| GameProfile | loader/GameProfileLoader.loadProfile | profile/resolver、provider.rs::{property_profile,verify_property,parse_game_profile} | 部分 | 两份公开签名样本 | 本机协议 | 基线多人 | 完整属性、UUID 和信任策略；公网在线服 signed roster 待验 |
| Mojang | loader/MojangAPILoader.loadGameProfile / fillProfile | profile/resolver.rs::Resolver::{mojang_id,source} | 部分 | 本机 POST/GET | 见 Provider 报告 | 未单独验收 | 600 秒 UUID 缓存；Java computeIfAbsent 没有相同的到期规则 |
| LittleSkin | loader/jsonapi/CustomSkinAPI.LittleSkin / toUserProfile | profile/resolver、provider::parse_custom | 部分 | 模型顺序 | 见 Provider 报告 | 未单独验收 | GET 名称.json，skins 后合入 textures |
| BlessingSkin | loader/jsonapi/CustomSkinAPI.BlessingSkin / toUserProfile | profile/resolver、provider::parse_custom | 部分 | 共用解析 | 见 Provider 报告 | 未单独验收 | 同协议，使用该条目自己的 root |
| ElyBy | loader/jsonapi/ElyByAPI.toJsonUrl / toUserProfile | profile/resolver、provider::parse_textures | 部分 | 响应字段 | 默认 HTTP 受限 | 未单独验收 | 保持官方地址及 HTTP 许可条件 |
| TLauncher | loader/jsonapi/ElyByAPI.TLauncher / toUserProfile | profile/resolver、provider::parse_textures | 部分 | 共用解析 | 见 Provider 报告 | 未单独验收 | GET root+名称，识别 SKIN.metadata.model |
| GlitchlessGames | loader/jsonapi/ElyByAPI.GlitchlessGames / toUserProfile | profile/resolver、provider::parse_textures | 部分 | 共用解析 | 见 Provider 报告 | 未单独验收 | 直接拼接 nickname 查询参数，玩家名经校验 |
| LocalSkin | loader/LegacyLoader.LocalSkin / getTextureUrl | profile/resolver.rs::Resolver::{legacy_profile,legacy_texture} | 部分 | 逐槽与本地边界 | 不适用 | 基线双平台 | 三个用户名模板；在数据目录内读取 |
| MinecraftCapes | loader/jsonapi/MinecraftCapesAPI.toJsonUrl / toUserProfile | profile/resolver.rs::Resolver::mojang_id / parse_capes | 部分 | cape_url | 见 Provider 报告 | 未单独验收 | 紧凑 UUID，保留对名称服务的依赖 |
| OptiFine | loader/LegacyLoader.getDefaultProfiles / getTextureUrl | profile/resolver.rs::Resolver::legacy_texture；texture::cape | 部分 | 尺寸转换 | 本轮公网解码 | 早期版本有记录 | HTTPS 用户名披风 |
| CloakPlus | loader/LegacyLoader.getDefaultProfiles | profile/resolver.rs::Resolver::legacy_texture | 部分 | 共用 Legacy | 默认 HTTP 受限 | 未单独验收 | 保持官方 HTTP 地址 |
| CustomSkinAPIPlus | loader/jsonapi/CustomSkinAPIPlus.getPayload | profile/resolver.rs::Resolver::source / parse_custom | 部分 | 请求体与 LAN 隐私 | 本机 | 未单独验收 | POST gameVersion/modVersion/clientID；公网实例待验 |
| UniSkinAPI | loader/jsonapi/UniSkinAPI.toUserProfile | profile/resolver、provider::parse_uni | 部分 | 模型优先表 | 未测公网 | 未单独验收 | 按 model_preference 选首个可用皮肤 |
| WynntilsAPI | loader/jsonapi/WynntilsAPI.getPayload / toUserProfile | profile/resolver.rs::Resolver::source / parse_wynntils | 部分 | 内联数据 | 未测公网 | 未单独验收 | 远程向 root POST 标准 UUID；本版已修复本地资料的多余 UUID 查询 |
| Legacy 自定义模板 | loader/LegacyLoader.expandURL / getTextureUrl | profile/resolver::source、Http::fetch | 部分 | checkPNG / UUID | 本机 | 基线多人 | 本版修复同源失败丢掉其他槽；legacy_profile 保存首个错误并让其余槽继续 |
| 配置字段与默认值 | config/Config 字段、loadConfig0 | config::Config::default / parse | 部分 | 默认值/未知键 | 不适用 | 基线 | version/buildNumber/loadlist；enableTransparentSkin/forceLoadAllTextures/enableCape 均 true；threadPoolSize=8；enableLogStdOut=false；cacheExpiry=30；forceUpdateSkull/enableLocalProfileCache/enableCacheAutoClean/forceDisableCache=false。runtime::announce 将 stdout 选项传给 lib.rs 的日志输出 |
| 配置迁移、缺失和无效配置 | config/Config.loadConfig / updateLoadlist / writeConfig | config::ConfigStore::{open,reload,save} | 部分 | 备份/恢复 | 不适用 | 基线热载 | 本版修复已有配置缺少列表、仅含官方名称、无名称自定义条目语义。补全仅作用于运行配置，保留用户覆盖；不会按 Java 启动即改写版本号 |
| ExtraList、自定义来源 | config/Config.loadExtraList；LegacyLoader.compare | config::import_extra / import_directory / same_endpoint | 部分 | 导入、去重 | 不适用 | 未逐项 | 本版修复 Legacy 模板的大小写比较。Rust 明确排序、保留已导入文件；项目不执行外部 Java Loader JAR |
| Profile 混合及失败回退 | CustomSkinLoader.loadProfile0；profile/UserProfile.mix / isFull | profile::Profile::mix / full；Resolver::resolve_at | 部分 | 优先级、离线旧资料 | 本机 | 基线 | Rust 保留签名、限制 URL，并区分非权威结果；见 Legacy 修复 |
| 玩家身份、重新加入、切服 | CustomSkinLoader.loadProfile；profile/ProfileCache | horizon/server_profiles；mixins/server_profiles / apply_players | 部分 | 真实协议重放 | 本机 | 基线三人 | 按 UUID、属性版本和会话代次隔离；保留更多上下文，公网切服待验 |
| 头颅与 forceUpdateSkull | CustomSkinLoader.loadProfileFromCache | horizon/head、runtime；mixins/{block_head,item_head,resolve_item} | 部分 | 排队/超时/强刷 | 本机 | 基线手持及放置 | 渲染帧不发同步请求；创造栏所有组合仍待验 |
| ProfileCache / 本地副本 | profile/ProfileCache.isReady / updateCache | profile/resolver::resolve_at / clean_profiles | 部分 | 到期、损坏、并发 | 本机故障注入 | 基线 | 内存使用 Instant；磁盘按信任上下文分键，Java 名称文件格式仍有差异 |
| 网络缓存与错误恢复 | utils/HttpRequestUtil.makeHttpRequest | network::Http::fetch_at / checked_call | 部分 | 200/304、ETag、Last-Modified、Cache-Control、no-cache/store、超时和损坏 | 本机 | 断开公网未测 | 有界请求、逐跳 URL/IP/DNS 校验；内存、HTTP 磁盘和纹理缓存生命周期分别管理 |
| 旧版及透明高清皮肤 / Slim 判定 | fake/FakeSkinBuffer.parseUserSkin / judgeType0 | texture::{skin,slim,decode}；horizon/hd_atlas | 部分 | 旧 UV/透明/尺寸 | 不适用 | 基线 64/128/256 | PNG 解码有 4096 边长和资源预算；精确 HD 图集上限与 Java 不同 |
| 披风、翼纹理与回退 | fake/FakeCapeBuffer.parseUserSkin / judgeType / attachElytra | texture::{cape,cape_has_elytra}；mixins/elytra | 部分 | 尺寸/独立纹理 | OptiFine | 基线 | 宿主单独绑定翼资源，资源包更换和多个缩放比组合待验 |
| Tab、第一/第三人称、旁观/维度 | profile/ModelManager0.fromUserProfile；宿主各显示入口 | mixins/{tab_faces,hd_first_arm,apply_players}；horizon/spectator | 部分 | 玩家修订/失效 | 本机 | 基线多人 | 检查最终可见行为；同一 Profile 需跨越多个 Horizon 渲染入口 |
| 几何缓存、高清外层和释放 | Horizon 特有；Java 只提供皮肤数据 | horizon/live_geometry / hd_face；mixins/skin_revision | 不适用（扩展） | 64 模型/回收 | 不适用 | 基线 | 暂存当前模型跨越一次宿主替换；独占显存不可直接计量 |
| 帧表动画、APNG/GIF | fake/FakeCapeBuffer；MinecraftCapesAPI.toUserProfile | texture/cape_animation；mixins/animate_capes | 不适用（扩展） | PNG 帧表 | 未逐站 | 本轮未测动画 | 保留帧表/插值/预算；APNG、GIF、站点私有时间轴未实现 |
| 外部 Loader JAR | plugin/PluginLoader；ICustomSkinLoaderPlugin | 原生内置 Provider 注册 | 不适用（JVM） | 未测 | 不适用 | 不适用 | 无法直接装载 Java 字节码，第三方协议需独立实现 |

## 配置逐项核查

Java 文件位于 config、fake、log、profile、utils 包或 CustomSkinLoader.java。Rust 路径相对 src。网络列指独立验证该开关。

| 官方字段 | 官方方法 | Rust 位置 | 实现 | 自动化 | 网络 | 游戏 | 差异及后续 |
|---|---|---|---|---|---|---|---|
| version / buildNumber | Config.loadConfig0 | config/mod.rs::ConfigStore::save | 部分（见边界） | 往返通过 | 不适用 | 未单验 | 15.1 / 0，保留用户文件；Java 在启动时更新版本并写回。 |
| loadlist | Config.loadConfig / initConfig | config/mod.rs::Config::parse | 部分（见边界） | 三项新增配置测试通过 | 不适用 | 空列表双平台热载 | 新装生成 11 项，现有文件缺字段或 null 则为空；已命名同协议才补缺失字段。 |
| enableTransparentSkin | FakeSkinBuffer.parseUserSkin | texture::skin，runtime::load_inner | 部分（见边界） | 透明区域通过 | 不适用 | 透空外层有画面，未穷举透明度 | 默认 true；解码处理透明层。 |
| forceLoadAllTextures | CustomSkinLoader.loadProfile0 | profile/resolver.rs::resolve_at_target | 部分（见边界） | 头颅/玩家共用身份通过 | 不适用 | Windows 首源披风、次源头像通过 | 默认 true；false 时玩家首个命中结束，头颅等到 skin，按需隔离缓存键。 |
| enableCape | CustomSkinLoader.loadProfile0 | profile/resolver.rs::resolve_at_target | 部分（见边界） | 配置往返；关值未专项 | 不适用 | 开值披风通过 | 默认 true；合并后清除禁用的披风槽，独立翼保留。 |
| threadPoolSize | Config.loadConfig0 / THREAD_POOL | horizon/runtime.rs::Runtime::start | 部分（见边界） | 配置边界通过 | 不适用 | 线程数变化未单验 | 默认 8；最小 2，Rust 上限 64；调大或调小需重启。Java 并发启动每个来源再按序合并，Rust 并发处理身份，单身份按序请求。 |
| enableLogStdOut | CustomSkinLoader.init / Logger | horizon/runtime.rs::announce；lib.rs | 部分（见边界） | JSON 往返；输出未专项 | 不适用 | 未单验 | 默认 false，读取到原子开关供日志输出。 |
| cacheExpiry | ProfileCache.updateCache | profile/resolver.rs::resolve_at_target | 部分（见边界） | 100 轮通过 | 不适用 | 短 TTL 测试配置 | 默认 30 秒；内存单调时钟，0 表示立即过期，Rust 上限 604800 秒。 |
| forceUpdateSkull | CustomSkinLoader.loadProfileFromCache | horizon/runtime.rs::poll / roster_head_skin | 部分（见边界） | 缓存、替换通过 | 不适用 | 两种 Profile 的手持和放置头颅 | 默认 false；true 按 TTL 更新，重复绘制可共享任务。 |
| enableLocalProfileCache | ProfileCache.updateCache / loadLocalProfile | profile/resolver.rs::resolve_at_target | 部分（见边界） | 离线回退通过 | 不适用 | 磁盘故障未在游戏注入 | 默认 false；Java 用小写 credential（MinecraftUtil.getCredential 取 Profile 字符串），Rust 以 UUID、配置、服务器属性/地址等做摘要。未自动导入 Java LocalProfile JSON。 |
| enableCacheAutoClean | Config.loadConfig0 | network.rs::Http::clean_on_start | 部分（见边界） | 启动组合通过 | 不适用 | 未单验 | 默认 false，启用本地 Profile 缓存时保留；清理范围限本实现管理的文件。 |
| forceDisableCache | HttpRequestUtil.makeHttpRequest | profile/resolver.rs::resolve_at_target，network.rs::fetch_at | 部分（见边界） | 禁用路径通过 | 不适用 | 未单验 | 默认 false；Rust 同时控制 Profile 和网络缓存。 |

## 网络与生命周期核查

| 功能 | 官方文件及入口 | Rust 入口 | 实现 | 自动化 | 网络 | 游戏 | 差异与后续 |
|---|---|---|---|---|---|---|---|
| 200、304、过期与离线 | utils/HttpRequestUtil.makeHttpRequest | network.rs Http::fetch_at | 部分 | 通过 | 本机真实 HTTP | 未单测断网 | 304 必须搭配已有有效正文；缓存不可写时返回可用正文 |
| ETag、Last-Modified、Cache-Control、no-cache、no-store | 同上 | network.rs CacheControl 与 Http::fetch_at | 部分 | 通过 | 本机重验证 | 未单验 | 前两项参与条件请求；必须重验的正文禁止离线返回 |
| 超时、截断、非 PNG、错误状态 | 同上；loader/LegacyLoader.getTextureUrl | network.rs checked_call、profile/resolver.rs legacy_texture | 部分 | 通过 | 本机故障、真实 DNS 失败 | 未实机注入 | 签名或网络失败与权威空分别处理；不放宽重定向及逐主机授权 |
| 并发与重复下载 | CustomSkinLoader.loadProfile、PROFILE_THREAD_POOL | runtime.rs poll、profile/resolver.rs mojang_id、network.rs Http | 部分 | 重复头颅请求及元数据缓存通过 | 回环 | 多人更新通过 | 不能保证不同 worker 并发未命中时，所有相同 URL 在进程范围都只下载一次 |
| 自定义本地目录 | Config.initLocalFolder、LegacyLoader.initFolder | config/mod.rs ConfigStore::open、resolver.rs legacy_texture | 部分 | 默认目录通过 | 不适用 | 自定义文件读取通过 | 默认三个 LocalSkin 目录自动创建；任意模板目录不逐条预创建 |
| 未知或缺少类型的条目 | CustomSkinLoader.loadProfile0 | config/mod.rs Config::parse、Source::validate | 部分 | 未逐项 | 不适用 | 未单验 | 未知类型能在解析循环拒绝；无 type 且不匹配内置名可能让整份配置回退，应研究逐条诊断 |
| 头颅首源只有披风 | CustomSkinLoader.loadProfile0(gameProfile,true) | profile/resolver.rs resolve_for_render → resolve_at_target；horizon/runtime.rs load_inner | 完整（该场景） | 红转绿 | 本机服 | Windows 两个身份、放置与手持通过 | 仅在首源模式给头颅缓存键加后缀，普通玩家仍然首个命中即结束 |
| 旁观和维度切换 | Minecraft 的相机及 ModelManager0 | horizon/spectator；mixins/apply_players | 部分 | 会话清理通过 | 本机协议 | Windows 切换两个目标、主世界往返下界 | 公网跨服务器仍待现场验证 |
| 显存及 CPU 回收 | 宿主渲染生命周期 | horizon/live_geometry、hd_atlas | Horizon 扩展 | 64 模型通过 | 不适用 | Windows、Linux 清空后计数归零 | 显存为设备分配器全局统计，不能归属到某个 mod |

下一步优先补有授权的公网 signed roster、多站点有效的皮肤/披风样本、缺失类型条目的隔离和自定义 Legacy 目录兼容。引入并行 Provider 前需验证源优先级、取消、连接预算和去重；外部 JVM Loader 需要独立协议移植。Java v15.1 没有默认启用 Wynntils，自定义条目可选用该协议。
