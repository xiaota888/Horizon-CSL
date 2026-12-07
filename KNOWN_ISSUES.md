# Horizon CSL 0.2.9 Preview.2 已知限制

## 正式发行阻断

> [!WARNING]
> **P1 · 玩家头颅物品组件 72。** 固定预构建 `f1bb66f` 和公开镜像发送端 `8c40222` 已复现漏发 `minecraft:profile`。接收物品因缺少 Profile 无法获取内联纹理。已隔离验证的宿主修复尚未纳入官方发送端发行。

复现时分别给予带普通名称和 U+0020 名称的头颅物品，用不同纹理 URL 核对两件物品。原官方发送端的槽位包缺少组件 72。单空格方块头颅可作对照。 [宿主兼容说明](docs/compatibility.md)

## 功能边界与验证缺口

| 优先级 | 项目 | 当前边界 |
| --- | --- | --- |
| P2 | Java Loader JAR / ZIP | 支持声明式 ProviderPlugins schema 1。Java ServiceLoader、动态 Java 插件及 JAR/ZIP 资源加载未达到完整兼容。 |
| P2 | 动画披风 | 支持已验收尺寸的纵向 `.mcmeta` 帧表、帧顺序、时长与受限插值。帧与资源包翼图的通用完整合成、其他帧布局和 GIF/APNG 未承诺。无效或撤销的元数据按当前可信静态路径回退。 |
| P2 | 超过 1024 的纹理 | 存在有界的 2048 高清图集路径。大图依赖尺寸、槽和像素预算，通用缩放与回退尚有缺口。 |
| 验证缺口 | Secure Profile roster | 本机与协议夹具有签名、UUID 和 roster 路径结果。真实公网 Secure Profile 服务器名册未验收。 |
| 验证缺口 | Linux 硬件 Vulkan、macOS | 既有 Linux 实机证据来自 WSLg llvmpipe 软件 Vulkan。Linux 硬件 Vulkan 和 macOS 未验证。 |
| 验证缺口 | NCLR 与其他 Horizon 兼容启动器 | SDK 检查和 HMOD 构建证据有各自的适用范围。真实 NCLR 加载及其他启动器的完整兼容尚未验收。 |
| 验证缺口 | GPU 释放 | 共享纹理、槽位复用和重载已有实机记录。严格同帧释放和每个 Vulkan 对象的销毁时点尚未直接量化。 |
| 外部服务 | 第三方 Provider | BlessingSkin、ElyBy、CloakPlus、GlitchlessGames、TLauncher 等站点的公网可用性会变化。请按日志区分服务响应 404、DNS 异常、地址或 URL 策略拒绝、来源配置和协议解析。默认 URL 和顺序保持 v15.1。 |
| P3 | 格式化和静态检查 | `cargo fmt --check` 仍报告继承的格式差异，Clippy 执行完成并保留警告。 |

[测试报告](docs/test-report.md) · [反馈与联系](README.md#反馈与联系)
