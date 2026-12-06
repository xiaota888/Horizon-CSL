# Horizon CSL 0.2.6.11 兼容性差异与未完成事项

| 差异 | 状态 | 源码依据与所需证据 |
|---|---|---|
| Java 第三方 JAR/ZIP Loader | 未实现 | Java `PluginLoader.loadPlugins` 以 URLClassLoader 和 ServiceLoader 执行 JVM 接口。Rust `Resolver::source` 已包含九个内置协议。需要明确第三方协议及样本，才可增加原生实现 |
| Java ProfileCache 现有文件迁移 | 未实现 | `ProfileCache` 以 `GameProfile.toString()` 派生路径，纹理位置可能是 Java 假 URL。Rust 对来源、账号与信任分键。缺少可验证来源的缓存不能直接导入 |
| 原版资源包折叠翼合成与重载 | 部分实现 | Java `FakeCapeBuffer.loadElytra/attachElytra` 先裁切再合成。Rust `mixins/elytra.rs` 以独立纹理、披风翼内容和宿主回退路径绘制。仍需自定义 resource pack 重载与素材比例组合 |
| 文件格式/超大分辨率 | 部分实现 | Rust `texture::decode` 固定 PNG、尺寸与内存限制，`HdImage::from_processed` 以 128/256 整图上传。更大图像会走兼容纹理路径。Java 不同版本依赖各自 NativeImage/BufferedImage，无法从单一入口推断全格式集合 |
| Java Provider 并发范围 | 部分实现 | Java `CustomSkinLoader.loadProfile0` 提交全部请求，再按顺序取结果。Rust 只并发独立远程元数据并限制队列，优先级与 Skin+Cape 停止条件已实测。DNS、已发请求完成时间与 Java 可能不同 |
| 默认升级、ExtraList 与路径 | 部分实现 | Java 为同名来源刷新某些内置字段、导入后删除源文件。Rust 保留显式改址和已导入的原件，拒绝逃离数据根目录。保留这组有意的数据保护差异 |
| Profile 缺失与缓存语义 | 已实现且自动化测试验证，存在有意差异 | Java 最终无任何资料时可以取旧 Profile。Rust 区分权威无资料与瞬态失败，权威清除会退役旧快照，证据见 204/404 回归 |
| 公网安全服远端玩家 roster | 已实现但场景未验证 | 已在原版在线回环服验证单个正式账号自己的签名资料。缺少经授权的公网 26.3 强制安全资料服和远端玩家现场，固定公开样本重放另列 |
| 所有 Provider 的公网正样本和上身 | 部分实现 | 样本与网络失败见 Provider 报告。BlessingSkin、GlitchlessGames、ElyBy 等仍有服务、样本或默认 HTTP 信任条件 |
| 展示与资源释放的完整组合 | 部分实现 | Windows/Linux 单机与本机多人已验。创造物品栏所有入口、复杂聊天组件、所有 GUI 缩放、Linux 独立鞘翅画面和完整资源包重载仍需单独采样 |

NCLR Native/WASM、macOS、Linux 硬件 GPU、APNG/GIF 与额外动画协议在平台和扩展表单列。它们不属于 Java v15.1 核心兼容率。
