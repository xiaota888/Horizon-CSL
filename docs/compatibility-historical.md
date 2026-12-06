# Horizon CSL 0.2.6.2 兼容状态

当前目标为 Minecraft Java Edition 26.3、Horizon `f1bb66f`、Mod API 0.2、Rust 1.99.1。Java 兼容基准为 CustomSkinLoader v15.1，提交 `5830503dfce07eb272a58754f3d748ba77415107`。

- 保留 Java CSL 的默认来源顺序、配置字段、未知字段以及 ExtraList 文件。现有策略需要为 HTTP 端点明确授权，第三方服务器纹理域名也独立授权。
- 支持 64×64、128×128、256×256 的 GPU 皮肤、高清披风与独立鞘翅。3D 几何的高清采样最高为 128 网格。
- 远程与本地 `.png.mcmeta` 披风属于 Horizon 扩展。MinecraftCapes Provider 的 v15.1 映射仍读取 `cape_url`。
- 签名 GameProfile、Tab、模型、头颅及内联头像复用异步解析与有界纹理缓存。Horizon f1bb66f 专用服的 Profile 出站协议修正仍见 0.2.4 独立交付。
- Java 第三方插件 JAR 仅由 Java 客户端执行。Horizon CSL 接收对应的 JSON 来源配置。

[逐项功能矩阵](csl-feature-matrix-0.2.6.2.md) · [Provider 端到端状态](provider-verification-0.2.6.2.md) · [各平台与启动器](launcher-compatibility-0.2.6.2.md) · [实机和自动化证据](test-report-0.2.6.2.md)
