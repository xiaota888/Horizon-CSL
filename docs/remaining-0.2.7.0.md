# Horizon CSL 0.2.7.0 未完成事项

Java CSL v15.1 核心行为尚有差异。以下条目需要独立的实现或证据。

| 边界 | 当前结果和后续验证 |
|---|---|
| Java 磁盘 ProfileCache | 已实现显式映射的安全只读恢复。上线逐槽迁移、旧身份自动推断及远程迁移端到端证据仍缺 |
| Java PluginLoader | Java 使用 URLClassLoader 与 ServiceLoader 载入 `ICustomSkinLoaderPlugin`。JAR/ZIP 依赖 JVM ABI，纯 Rust 环境无法直接运行。Horizon 原生扩展可以映射受类型约束的解析、请求、结果接口，最终 URL、下载、合并及缓存由 Core 控制，回调错误仅影响该来源。现阶段仍是固定协议分派 |
| 与 Java 完全相同的渲染行为 | 当前实现独立渲染资源包兜底翼。缺同帧资源重载和离场、服务器资源包、逐像素对照及设备资源释放采样 |
| 高清与覆盖面 | 1024 原纹理已验证。更大纹理仍可回退，512/1024 原纹素外层几何与跨组合展示未覆盖。创造菜单全部头颅子场景、Linux 硬件 Vulkan 未验 |
| 公网 Provider | BlessingSkin 缺正样本。ElyBy、CloakPlus 的默认 HTTP 需用户显式授权。TLauncher 的返回纹理需合规 HTTPS。GlitchlessGames 本轮 DNS 与 TLS 均遇到阻塞。UniSkinAPI、CustomSkinAPIPlus、WynntilsAPI 缺可核验的公网正样本 |
| Secure Profile | 单账号、本机原版在线服、真实签名通过。公网强制 Secure Profile 托管服、多名真实远端玩家 ADD_PLAYER 名册和现场 Skin/Cape 仍缺 |
| 平台与格式扩展 | APNG/GIF 和第三方动画、NCLR Native/WASM、macOS、Linux 硬件 GPU 未交付。本版 Windows Vulkan 为硬件，Linux llvmpipe 为软件 |

具体源码入口和历史行为对照见完整功能矩阵。