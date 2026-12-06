# Java CSL v15.1 核心兼容性矩阵

Java 基准 `5830503dfce07eb272a58754f3d748ba77415107`，Horizon 基准 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Minecraft 26.3 与 Mod API 0.2。Java 路径从 `Common/src/main/java/customskinloader` 起算。

| 功能 | Java 原始行为与入口 | Horizon 入口及验证 | 状态及影响 |
|---|---|---|---|
| 初始化、配置和用户设置 | `CustomSkinLoader`、`config/Config.java` 加载并补全 Gson 设置 | `lib.rs::Hooks`、`config/mod.rs::ConfigStore`，缺字段、无效值、用户改址、热重载回归 | 行为等价但实现不同。错误配置继续使用上次有效值。 |
| Provider 默认清单 | `Config.initConfig`、`IDefaultProfile` 默认优先级 | `config/defaults.rs::sources`，完整顺序断言及逐来源报告 | 完全兼容，范围为默认表及顺序。 |
| 自定义协议、来源故障和并发 | `loader/ProfileLoader.java`、`JsonAPILoader`、`LegacyLoader` 与各插件加载来源 | `provider.rs`、`profile/resolver.rs`，回环失败恢复、独立下载和公网证据 | 部分兼容。明文或未获信任来源拒绝。遇坏图继续回退，Java 可先采用 Profile 声明。 |
| Profile 逐槽合并 | `CustomSkinLoader.loadProfile0` 与 `profile/UserProfile.java::mix` 按声明数据保留优先槽位 | `Resolver::resolve_for_render`，皮肤、披风、鞘翅各槽有效结果优先，超时和坏图仍可回退 | 行为等价但实现不同，覆盖有效来源时的优先级。错误资源路径见上一行。 |
| 名称、UUID、属性 | `loader/MojangAPILoader.java` / `GameProfileLoader.java` 读取名称、UUID、textures | `Resolver::mojang_id`、`horizon/server_profiles.rs`，公网名称及纹理和固定名册回归 | 行为等价但实现不同。队列及缓存键包含会话和信任上下文。 |
| 签名、Secure Profile | `GameProfileLoader.java` 使用 Authlib 属性 | `mixins/server_profiles.rs`、`provider.rs::validate_property`，同服务器在线账号与正反样本 | 行为等价但实现不同。Rust 显式验证 RSA/SHA-1、UUID 和 URL。 |
| 公网远端签名名册 | Authlib 与游戏 PlayerInfo | 实际接点为 `apply_packet` 的 ADD_PLAYER 和 REMOVE；有本机真实名册 | 外部条件无法验证。缺允许测试且可核实强制 Secure Profile 的公网服。 |
| Java ProfileCache | `profile/ProfileCache.java::loadLocalProfile` 读取落盘 Profile | `profile/java_cache.rs` 逐槽恢复并保持 Rust 有效槽，三代 Authlib 标识、错误和重复回归 | 部分兼容。缺身份或来源的旧记录依显式映射。 |
| HTTP、TTL、重试 | `utils/HttpRequestUtil.java` 进行条件请求和缓存 | `network.rs::Http`、`profile/textures.rs`、`profile/work.rs`，200/304、时钟、损坏、超时、共享下载和信任域回归 | 行为等价但实现不同，安全边界、限额及过期计时有明确差异。 |
| ExtraList、LocalSkin、loadlist | `Config.loadExtraList`、`LegacyLoader` 和用户列表 | `config/mod.rs`、`profile/providers.rs`，本机目录和优先级回归 | 行为等价但实现不同，目录受数据根限制。 |
| 皮肤、透明、Classic/Slim | `fake/FakeSkinBuffer.java` 配置和原版皮肤路径 | `texture::skin/slim`、`hd_atlas.rs`，基础尺寸回归和同版双端 512/1024 上传 | 部分兼容。双端实机验证 2048 原尺寸及共享槽释放后自动恢复。超出当前图集或 CPU 可用容量时回退。 |
| 披风、独立鞘翅、包优先级 | `fake/FakeCapeBuffer.java::loadElytra/attachElytra` 和宿主模型 | `pack_wings.rs`、`mixins/elytra.rs`，原六组可见像素零差异，双端本地包覆盖、反转、上传 | 部分兼容。普通动画披风配非整数比例静态翼的样本已逐帧对齐。动画资源包按 Java 静态整图路径通过逐帧对照。动态资源包翼与混合内嵌翼帧仍为扩展边界。 |
| 头颅、Tab、聊天、旁观 | `FakeSkinManager.loadSkinFromCache` 和宿主渲染 | `horizon/head.rs`，物品、方块、聊天和 Tab mixin，双端实机及状态回归 | 行为等价但实现不同，头颅身份校验与宿主缓存独立。 |
| 跨维度、离场及重入 | 由宿主生命周期和 Java TextureManager 管理 | `horizon/runtime.rs`、`server_profiles.rs`、`hd_atlas.rs`，双端跨维度和延迟响应隔离 | 部分兼容。共享任务在途只能安全丢弃，双端实机同代换手与重载通过。确定性的 CPU 提交探针通过，GPU 实际释放仍待取证。 |
| 原版 JAR/ZIP 扩展 | `PluginLoader` 使用 `URLClassLoader/ServiceLoader` | `profile/extensions.rs` 可执行 schema 1 声明式 Provider，双端回退与配置校验 | 尚未实现第三方 Java Loader 执行。声明式扩展不需要 JVM。 |
| 动画披风 PNG / APNG / GIF | Java CSL v15.1 静态披风入口未定义相应动态接口 | `texture/cape_animation.rs` 与 `animate_capes.rs`，PNG 固定 8 时点对照及双端游戏多帧验证，含独立翼与资源包重载。GIF/APNG 动画未实现 | 部分兼容适用于 Horizon 扩展与 Java 静态翼对照。此项单列，不计入 Java 本身的动画支持。 |

NCLR、macOS、Linux 硬件 Vulkan 和三维几何属于目标适配或扩展。Linux 本轮实机为 WSLg 软件 Vulkan。
