# Java CSL v15.1 与 Horizon CSL 0.2.7.2 完整功能矩阵

上游固定 `5830503dfce07eb272a58754f3d748ba77415107`。表中核心状态与实机证据分别记录。基线和来源可查同包 `docs/csl-feature-matrix-0.2.7.0.md` 与 `docs/csl-feature-matrix-0.2.7.1.md`。

| 核心功能 | 状态 | Java / Rust 入口及证据 |
|---|---|---|
| 基本配置、缺失字段、用户配置保留 | 已实现，存在合理架构差异 | `Config.loadConfig` / `Config::parse`。Rust 保留用户改址与错误备份，Gson 标量回归 |
| 官方 11 项默认 Provider 顺序 | 已完整兼容 | `Config.initConfig` / `config/defaults.rs::sources`，稳定顺序测试。cloudskin.top 只允许用户手动配置 |
| ExtraList、旧目录、本地纹理 | 已实现，存在合理架构差异 | `Config.loadExtraList/initLocalFolder` / `import_extra/safe_create_child`。本地目录受数据根保护，实例双端显示 |
| Mojang 名称和 UUID | 已完整兼容常规流程 | `MojangAPILoader` / `Resolver::mojang_id`，一致性、空结果与异常分离，公网 PNG 解码 |
| Provider 协议与公网来源 | 部分兼容，部分受外部条件限制 | `JsonAPILoader` / `provider.rs`。保留托管站旧地址；现有安全策略拒绝不合规 URL。逐 Provider 证据见公网报告 |
| Profile 逐槽合并和回退 | 已实现，存在合理架构差异 | `CustomSkinLoader.loadProfile0/UserProfile.mix` / `Resolver::resolve_at_target`。双端坏图及有效后续来源。Rust 按可解码结果合并 |
| HTTP 条件缓存、错误恢复与隔离 | 已实现，存在合理架构差异 | `HttpRequestUtil` / `Http::fetch_checked_at`。200/304、DNS/重定向、并发去重和跨作用域隔离 |
| Java 磁盘 ProfileCache | 部分兼容 | `ProfileCache.loadLocalProfile` / `java_cache::load`。独立补三槽、已存 Rust 快照、Authlib 1.5.25/6.0.54/10.0.77、UUID 模板与重试均测试。仅在身份与来源可验证时读取 |
| GameProfile 签名及身份 | 已实现，存在合理架构差异 | `GameProfileLoader` / `validate_property`。本机实时签名与固定测试分别通过。Rust 显式验证 RSA/SHA-1、UUID 和 URL |
| 公网 Secure Profile 远端签名 | 受外部条件限制，缺少实机证据 | 正式账户线上服务连接在本机服务器验证，公网托管服多远端资料待验 |
| Skin、Classic/Slim、透明和高清 | 已实现，存在合理架构差异 | `FakeSkinBuffer` / `texture::skin/slim`、`hd_atlas`。双端 512/1024 实机，64/128/256 自动化及历史实机。尺寸上限与几何策略依宿主 |
| Cape 和独立 Elytra | 已实现，存在合理架构差异 | `FakeCapeBuffer` / `mixins/elytra.rs`。双端实机独立翼、披风内置翼、宿主翼回退 |
| 资源包合成与重载 | 已实现，部分场景仍有边界 | `FakeCapeBuffer.attachElytra` / `pack_wings.rs`。六组像素零差异；双端组合上传、两个本地包、本机下发包、反转与卸载实机。动画组合和大尺寸待补 |
| 头颅及 forceUpdateSkull | 已实现，存在合理架构差异 | `FakeSkinManager.loadSkinFromCache` / `horizon/head.rs`、`mixins/item_head/block_head`。双端放置/手持，自动化覆盖无效属性 |
| 第一/第三人称、Tab、聊天头像、旁观 | 已实现，存在合理架构差异 | Java 由宿主渲染 / Horizon 原生 mixin。双端图形与多人快照，具体验收见测试报告 |
| 跨维度、离场和资源释放 | 已实现，存在合理架构差异 | Java TextureManager / Rust atlas 与服务器代次。两端离场清除、跨维度、延迟旧 HTTP 请求完成后重入未应用旧皮肤；设备长期占用未独立量化 |
| 第三方 Java Loader | 尚未实现 | JVM ServiceLoader 运行依赖与纯 Rust 目标冲突。Horizon Native 的声明式 Provider 接口已实机验证，schema 1 URL 和模板校验已回归 |
| 日志、错误提示、连接生命周期 | 已实现，存在合理架构差异 | Java logger / Horizon 日志及按需 JSONL。原始签名属性值和凭据不写诊断 |

Horizon 3D 外层、PNG 帧表、NCLR、macOS、Linux 硬件 GPU 等单列为扩展事项。完整兼容结论以核心兼容性证据及未完成清单为准。