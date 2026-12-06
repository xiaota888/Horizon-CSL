# Horizon CSL 0.2.7.1 未完成事项与 RC 判断

**建议暂缓将 0.2.7.2 标为 Java CSL v15.1 核心兼容的 Release Candidate。** 当前候选包可用于继续验收。后续判定依据是剩余可复现差异与缺失证据。

| 优先级 | 剩余事项 |
|---|---|
| 实现差异 | 非整数缩放比例下 Java 合成和 Horizon 独立翼 UV 的 RGBA 选样不同。其中两组分别产生 3510/8320 个翼差异，以及 1496/5984 个 Cape 和 2080/8320 个翼差异 |
| 迁移限制 | 逐槽已实现。没有足够 UUID/来源凭据的 Java 记录保留；自动仅支持空 PropertyMap 凭据和唯一 Legacy 用户名模板。远程迁移端到端正样本仍缺 |
| 插件边界 | 声明式 schema 1 可用。动态二进制、Java Loader JAR/ZIP、自定义 POST 与通用第三方运行时尚未实现 |
| 公网验收 | 真实多名远端玩家 ADD_PLAYER 签名、Skin/Cape 以及公网加入/离开/重入待验。当前单账号本机结果和固定样本分开存证 |
| Provider 样本 | BlessingSkin、ElyBy、TLauncher、GlitchlessGames、CloakPlus、UniSkinAPI、CustomSkinAPIPlus、WynntilsAPI 缺各自可验证的公网渲染正样本 |
| 资源生命周期 | 本地与下发包叠层已验。同一个渲染帧里的离场和图集替换仍需要帧序号证据。宿主聚合计数可用于定位，尚缺独立 CSL 显存读数及重复上传优化 |
| 平台/格式 | Linux 硬件 Vulkan、macOS、NCLR、APNG/GIF 和 Java 插件二进制单独追踪 |
