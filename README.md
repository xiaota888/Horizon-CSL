<h1 align="center">Horizon CSL</h1>

<p align="center"><strong>Horizon 上的 Rust 原生皮肤加载器，兼容 CustomSkinLoader 的核心功能。</strong></p>

<p align="center">
  <a href="#版本与状态"><img src="https://img.shields.io/badge/Version-0.2.9%20Preview-2f6feb" alt="Version 0.2.9 Preview"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-57606a" alt="License GPL-3.0-only"></a>
  <a href="#适用环境"><img src="https://img.shields.io/badge/Minecraft-26.3-238636" alt="Minecraft 26.3"></a>
  <a href="#适用环境"><img src="https://img.shields.io/badge/Horizon-f1bb66f-8250df" alt="Horizon f1bb66f"></a>
  <a href="#构建与测试"><img src="https://img.shields.io/badge/Language-Rust-a23b14" alt="Language Rust"></a>
</p>

<p align="center"><a href="README.en.md">English</a></p>

[功能](#功能概览) · [安装](#安装与下载) · [Provider](#provider-与皮肤站) · [配置](#配置与本地皮肤) · [已知限制](#已知限制) · [构建](#构建与测试) · [贡献](#开发与贡献) · [联系](#反馈与联系)

## 版本与状态

> [!NOTE]
> **Horizon CSL 0.2.9 Preview** · `READY WITH LIMITATIONS`
>
> 适用于 Minecraft Java 26.3 与 Horizon `f1bb66f`（Native API 0.2）。当前已通过 GitHub Pre-release 提供预览测试包，完整移植仍在推进。

Horizon CSL 是独立的客户端模组，以 Java CustomSkinLoader v15.1 为参考，加载玩家皮肤、披风、独立 Elytra 翼纹理及玩家头颅纹理，并兼容已验证的 CSL 配置和皮肤站接口。

## 功能概览

| 功能 | 实现情况 | 验证范围 |
| --- | --- | --- |
| 玩家皮肤、披风 | 支持已验收的 PNG 布局、模型和 UV（纹理坐标），支持受限的 `.mcmeta` 动画帧表 | 本轮实机复验皮肤和静态披风。动画播放与回退有既有实机证据 |
| 独立 Elytra 翼纹理 | 与皮肤、披风分槽加载、缓存和回退 | 固定 Horizon 的既有双平台实机证据 |
| 玩家头颅 | 处理方块和物品的 Profile，兼容旧 Authlib 的 U+0020 单空格名称 | 方块有既有实机证据。物品通过范围限于含组件 72 修复的专项发送端 |
| Profile 与签名 | 获取资料并验证纹理属性、签名、UUID 和每个纹理槽的来源 | 两端回归通过。公网 Secure Profile 玩家名册尚未验收 |
| 缓存与异步 | HTTP 缓存、可信 Java ProfileCache 导入、请求去重及晚到结果隔离 | 两端回归覆盖缓存连续性、逐槽撤权和会话代次 / 纹理修订检查 |
| 资源包与图集 | 纹理覆盖、动态分配与重载 | 既有实机覆盖资源包叠加和多身份共享。严格同帧 Vulkan 销毁尚未量化 |
| ProviderPlugins 与配置 | schema 1 声明式 Provider、默认列表、自定义来源和 ExtraList | 两端配置与协议测试。第三方站点公网可用性单独记录 |

## 适用环境

| 环境 | 构建验证 | 本轮实机 |
| --- | --- | --- |
| Windows x64 | SDK、HMOD、Native 通过 | RTX 5070 Ti 硬件 Vulkan，本地皮肤和静态披风 |
| Linux x86_64（WSL） | SDK、HMOD、Native 通过 | WSLg llvmpipe 软件 Vulkan，本地皮肤和静态披风 |
| Linux 硬件 Vulkan、macOS 原生 | 本轮无相应平台验收 | 尚未验证 |
| NCLR 与其他 Horizon 兼容启动器 | 仅有已记录的特定构建检查 | 实际加载及完整兼容范围尚未验收 |

Fabric、Forge 和 NeoForge 属于 Java CustomSkinLoader 的加载环境。安装此模组需使用上述 Horizon Native 环境。

## 安装与下载

在 [GitHub Pre-release](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.2.9-preview.1) 下载 Horizon CSL 0.2.9 Preview.1。

| 文件 | 用途 |
| --- | --- |
| [Horizon-CSL-0.2.9-Preview.hmod](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/Horizon-CSL-0.2.9-Preview.hmod) | 导入 Horizon Launcher 的模组包 |
| [Horizon-CSL-0.2.9-Preview-source.zip](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/Horizon-CSL-0.2.9-Preview-source.zip) | 与本次构建对应的封存源码 |
| [SHA256SUMS.txt](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/SHA256SUMS.txt) | SHA-256 校验清单 |
| [RELEASE_NOTES.md](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.2.9-preview.1/RELEASE_NOTES.md) | 发布说明 |

1. 在 Horizon 官方 Launcher 中准备 Minecraft Java 26.3 与固定 Horizon 构建 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`。
2. 在测试实例的 **Mods** 页面导入并启用 `.hmod`。确认来源后按 Launcher 提示信任原生代码，执行 **Native Build**。
3. 启动实例。Launcher 使用固定 SDK 为当前平台编译原生模组。 [构建说明](BUILD.md) · [Preview 发布说明](PREVIEW_RELEASE_NOTES.md)

## Provider 与皮肤站

首次生成配置时使用以下顺序。每个纹理槽采用配置中优先的可用且通过校验的结果。

<details>
<summary>11 项默认 Provider 与查询顺序</summary>

| 顺序 | 来源 | 协议 |
| --- | --- | --- |
| 1 | GameProfile | GameProfile |
| 2 | Mojang | MojangAPI |
| 3 | LittleSkin | CustomSkinAPI |
| 4 | BlessingSkin | CustomSkinAPI |
| 5 | ElyBy | ElyByAPI |
| 6 | TLauncher | ElyByAPI |
| 7 | GlitchlessGames | ElyByAPI |
| 8 | LocalSkin | Legacy |
| 9 | MinecraftCapes | MinecraftCapesAPI |
| 10 | OptiFine | Legacy |
| 11 | CloakPlus | Legacy |

</details>

自定义来源还可使用 `CustomSkinAPIPlus`、`UniSkinAPI`、`WynntilsAPI` 或已注册的 `provider:<id>`。接入皮肤站时，请按站点文档填写 API Root，使用 HTTPS，并确保资料响应和 PNG 可按所选协议获取。ElyBy 和 CloakPlus 的默认明文 HTTP 地址需分别精确授权。

第三方站点可能返回服务端错误或出现 DNS 失败，请结合日志判断访问策略拒绝、来源配置和协议解析情况。 [配置与 schema 1 示例](docs/configuration.md) · [完整默认 JSON](docs/CustomSkinLoader.default.json)

## 配置与本地皮肤

首次查询会在**实例玩家目录**下生成 UTF-8 文件 `CustomSkinLoader/CustomSkinLoader.json`。可使用原有 Java CSL 配置作为起点。扩展字段、来源顺序、禁用项及显式空列表会保留。运行中无法读取有效新配置时保留上一份有效配置。

| 常用字段 | 默认值 |
| --- | --- |
| `enableTransparentSkin`、`enableCape`、`forceLoadAllTextures` | `true` |
| `threadPoolSize` | `8` |
| `cacheExpiry` | `30` 秒 |
| `enableLocalProfileCache` | `false` |

在 `CustomSkinLoader/LocalSkin/` 下的 `skins/`、`capes/` 或 `elytras/` 放置以玩家名称命名的 PNG。`LocalSkin` 默认排第八，可在 `loadlist` 中调整。将含单个来源对象的 `.json` 或 `.txt` 放入 `ExtraList/`，配置保存成功后原文件会标记为 `.imported`。 [完整字段、生效方式与恢复说明](docs/configuration.md)

## Profile Cache

`ProfileCache/` 用于可选磁盘资料缓存，默认关闭。启用 `enableLocalProfileCache` 后可在当前策略允许时回退到可信资料，导入 Java ProfileCache 时会逐槽检查来源并保留原件。

HTTP 缓存位于 `caches/horizon-csl/`。GET 可按策略重验证缓存，POST 禁用 HTTP 缓存。离线命中取决于实际缓存、用途、来源证明和当前配置。 [缓存清理](docs/configuration.md#皮肤站接入与缓存) · [Java v15.1 对照](docs/compatibility.md)

## 已知限制

> [!WARNING]
> **玩家头颅物品仍受官方 Horizon 发送端限制。** 固定官方发送端可能漏发 `minecraft:profile`（组件 72），使头颅物品缺少内联纹理资料。独立修复发送端已经过双平台实机验收，修复尚未进入官方发行端。此项仍阻断正式发行。

- **平台与公网。** Linux 实机使用 WSLg 软件 Vulkan。Linux 硬件 Vulkan、macOS 原生环境、NCLR 实际加载和其他 Horizon 兼容启动器尚未完整验收。公网 Secure Profile 多人服务器名册也待验证。
- **兼容与资源。** Java Loader JAR/ZIP 与 Java SPI 尚未完整兼容。动画披风帧和资源包翼图的通用合成、超过 1024 的纹理通用回退仍有缺口。严格同帧 GPU 释放尚未量化。
- **第三方来源。** 部分 Provider 的公网结果受服务端状态、DNS 和本地访问策略影响。

[已知限制及复现提示](KNOWN_ISSUES.md)

## 构建与测试

使用 Rust `1.99.1`、交付的 `Cargo.lock` 和固定 Horizon SDK。构建入口包括 `cargo horizon-mod check` 与 `cargo horizon-mod build`。Windows 和 Linux 的依赖、完整命令及产物路径见 [构建说明](BUILD.md)。

| 检查 | Windows | Linux WSL |
| --- | --- | --- |
| Rust 测试 | 210 通过 | 210 通过 |
| 构建工具测试 | 16 通过 | 16 通过 |
| SDK 检查、HMOD 和 Native 构建 | 通过 | 通过 |
| `cargo fmt --check` | 有基线格式差异 | 有基线格式差异 |
| Clippy | 完成，有警告 | 完成，有警告 |

lib 与 Workspace 跑的是同一组 210 项 Rust 测试。双端 HMOD 解包后的 **77 项**内容逐字节一致。原 Preview 交付已复算 **1,782 项**历史清单记录和 **114 项**交付摘要。两端本轮实机均在本地世界显示了测试皮肤和静态披风。 [测试报告](docs/test-report.md)

## 开发与贡献

欢迎提交可复现的改进。请说明涉及的配置、默认来源、缓存授权或宿主接口，以及影响范围和验证结果。 [贡献指南](CONTRIBUTING.md)

## 反馈与联系

- **反馈邮箱** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ** 522220599

欢迎反馈 Bug、功能建议、兼容性或皮肤站接入问题，也可以交流使用帮助及其他项目事项。反馈时请附版本、Horizon 构建、Provider 类型、复现步骤及相关日志片段。

## 许可证与版权

Horizon CSL 使用 GPL-3.0-only，保留 CustomSkinLoader 的原有版权及许可证。Horizon SDK 按其许可证单独获取。本项目独立维护，与 CustomSkinLoader 上游团队、Horizon 上游、Mojang 和 Microsoft 均无官方隶属关系。 [许可证](LICENSE) · [版权归属](NOTICE) · [第三方说明](THIRD_PARTY_NOTICES.md)
