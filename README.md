<h1 align="center">Horizon CSL</h1>

<p align="center"><strong>Horizon 的原生 Rust 客户端纹理加载器</strong></p>

<p align="center">
  <a href="https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1"><img src="https://img.shields.io/badge/Version-0.3.0--alpha.1-b25a7a?style=flat-square&amp;labelColor=4f5152" alt="Version 0.3.0-alpha.1 (pre-release)"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--only-4076a4?style=flat-square&amp;labelColor=4f5152" alt="License GPL-3.0-only"></a>
  <a href="BUILD.md"><img src="https://img.shields.io/badge/Minecraft-26.3-4f806a?style=flat-square&amp;labelColor=4f5152" alt="Minecraft Java 26.3"></a>
  <a href="https://playhorizon.dev/"><img src="https://img.shields.io/badge/Loader-Horizon-9b6e2e?style=flat-square&amp;labelColor=4f5152" alt="Horizon Loader"></a>
  <a href="BUILD.md"><img src="https://img.shields.io/badge/Rust-1.99.1-a76015?style=flat-square&amp;labelColor=4f5152" alt="Build toolchain Rust 1.99.1"></a>
</p>

<p align="center"><strong>简体中文</strong> · <a href="README.en.md">English</a></p>

[安装与升级](#安装与升级) · [功能](#功能概览) · [Provider 与配置](#provider-与配置) · [已知限制](#已知限制) · [构建与验证](#构建与验证) · [反馈](#反馈与联系)

以 Java CustomSkinLoader v15.1 为参考，在 Horizon 中加载玩家皮肤、披风、独立鞘翅和玩家头颅纹理。支持已验证的皮肤站协议与本地 PNG，可沿用兼容的 CSL 配置。

![Windows Horizon 单人世界中，玩家背部显示自定义披风](docs/media/alpha.1-cape.webp)

<sub>固定 Horizon 构建上的实机画面 · Windows 单人世界中的自定义披风</sub>

## 版本与状态

> [!IMPORTANT]
> **0.3.0-alpha.1 已公开发布，属于面向测试者的 Alpha 预发布版。** 通用包整体验收为 **PARTIAL_SUCCESS**：Windows 已有实机通过证据，Linux 尚未完成进入世界及皮肤、披风显示验收。 Horizon LAN 发送端仍可能漏发物品头颅的组件 72，继续阻断 RC。 [下载 Alpha.1](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1) · [预发布说明](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1) · [已知限制](#已知限制)

Alpha.1 修复了两处可复现的问题。已批准且唯一匹配的 Java 自动发现来源，运行中编辑普通 Loader 选项后，会沿用启动时的设置，重启再应用新值。有效动画披风遇到驻留预算上限时以 PNG 的第一物理帧显示，后续刷新可以重新申请预算。 [更新日志](CHANGELOG.md)

## 安装与升级

### 适用环境

使用 **Horizon 官方 Launcher**、**Minecraft Java 26.3**、**Native API 0.2** 和固定 Horizon 构建 **`f1bb66f353cf67f2aa4665293fc75c8d91186fc7`**。Fabric、Forge 与 NeoForge 实例使用 Java CustomSkinLoader 的独立发行件。 [Horizon 官方网站](https://playhorizon.dev/) · [构建说明](BUILD.md)

| 环境 | Alpha 预发布验收范围 |
| --- | --- |
| Windows x64 | 固定 SDK 检查、HMOD 打包、官方 Launcher Native Build 与单人世界实测通过 |
| Ubuntu WSL2 x86_64 | 同一通用 HMOD 的官方 Launcher Native Build 与资源注册通过。Linux 启动遇到宿主原版资源缺失，后续官方资源准备因缺少 `multi-noise biome parameter tables` 退出 1；尚未进入世界，皮肤和披风显示未测试 |
| 原生 Linux 硬件 Vulkan、macOS、移动端和其他启动器 | 同等实机验收待补。NCLR Native 与 WASM 的处理状态见下方 |

### 安装步骤

1. 在官方 Launcher 创建或复制测试实例，选择上述 Minecraft 与 Horizon 版本。
2. 下载 Alpha.1 的 [通用 HMOD：Horizon-CSL-0.3.0-alpha.1.hmod](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/Horizon-CSL-0.3.0-alpha.1.hmod)（Windows 与 Linux 使用同一文件），按 [SHA256SUMS.txt](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/SHA256SUMS.txt) 核对 SHA-256。[源码 ZIP](https://github.com/xiaota888/Horizon-CSL/releases/download/v0.3.0-alpha.1/Horizon-CSL-0.3.0-alpha.1-source.zip) 可用于审阅或自行构建。
3. 打开实例的 **Mods** 页面，导入并启用 `.hmod`。确认来源后，在 Launcher 提示时批准原生代码并运行 **Native Build**。HMOD 包含源代码，Launcher 使用固定 SDK 为当前平台编译。
4. 启动实例，先在单人世界检查皮肤和披风。首次查询会在实例玩家目录创建 `CustomSkinLoader/CustomSkinLoader.json`。 [配置参考](docs/configuration.md)

在游戏中打开 **选项 → 模组 → Horizon CSL → Config**，可为 **披风** 和 **皮肤透明度** 选择 **使用 JSON 配置 / 开启 / 关闭**。所选覆盖值会保存并在运行中应用，原始 JSON 保留；来源顺序和权限仍由配置文件管理。

### 从 Preview.2 升级或回退

1. 关闭游戏。备份实例，或复制一份测试实例。留存旧 HMOD、`CustomSkinLoader/` 和需要保留的 `caches/horizon-csl/`。
2. 在测试实例中禁用旧 CSL 包，导入目标 HMOD 并重新执行 **Native Build**。兼容配置中的来源顺序、禁用项、扩展字段及显式空列表会保留。Java Worker 的安装、版本、依赖和来源选项在重启后应用，运行中禁用、移除或撤回审批可使旧来源失效。
3. 若要回退，关闭实例，恢复备份和旧 HMOD，再对旧版本执行 **Native Build**。 [配置与恢复](docs/configuration.md) · [Java Worker 指南](docs/java-worker.md)

## 功能概览

| 功能 | 行为与已有验证 |
| --- | --- |
| 皮肤与高清纹理 | 处理已支持的 PNG 布局、宽臂与窄臂模型和皮肤透明度。固定 Windows Launcher 记录到 2048 × 2048 纹理上传，驻留与降级受图集预算约束 |
| 披风与 Elytra | 支持已验证的静态披风及受限的 `.mcmeta` 帧布局。Windows 单机观察到两种披风帧。本地自定义独立鞘翅已有实拍，独立翼与披风各有纹理槽 |
| 玩家头颅 | 解析方块与物品的 Profile，兼容旧 Authlib 的 U+0020 单空格名称。物品显示依赖宿主收到完整 `minecraft:profile` |
| 玩家资料与缓存 | 根据 UUID、签名和来源策略逐槽复核纹理，合并可用结果，去重异步请求并隔离迟到结果。支持 HTTP 缓存及可选的可信 Java ProfileCache 导入 |
| 资源包与图集 | 已有资源包叠加、重载和图集清理证据。纹理准备与渲染分开执行，迟到结果按会话、配置代次和玩家纹理修订复核 |
| 扩展来源 | 支持声明式 `ProviderPlugins` schema 1，以及经本地审查和批准、具备相应 SPI 的 Java JAR 或 ZIP。Java Worker 单独安装，使用 Java 21 |

### 纹理加载流程

```mermaid
flowchart TD
  host["Horizon 客户端捕获玩家资料"] --> snapshot["身份与纹理属性快照"]
  snapshot --> resolve["后台解析器按来源顺序查询"]
  inputs["本地 PNG、皮肤站与可选 Java Provider"] --> resolve
  resolve --> prepare["核对 Profile 身份、逐槽校验来源并解码 PNG"]
  prepare --> gate["客户端复核会话、配置代次与纹理修订"]
  gate --> render["图集与玩家、头像及头颅渲染"]
```

[线程与资源生命周期](docs/architecture.md) · [Java v15.1 行为对照](docs/compatibility.md)

## Provider 与配置

编辑实例玩家目录中的 `CustomSkinLoader/CustomSkinLoader.json`。`loadlist` 的数组顺序决定来源优先级，`enabled: false` 可以禁用单项。运行中重新读取失败时，客户端继续使用最后有效的配置。 [完整配置与默认 JSON](docs/configuration.md) · [默认来源文件](docs/CustomSkinLoader.default.json)

<details>
<summary>11 项默认 Provider 与查询顺序</summary>

| 顺序 | Provider | 协议 |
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

- **本地纹理。** 在 `CustomSkinLoader/LocalSkin/` 下的 `skins/`、`capes/` 或 `elytras/` 放入以玩家名称命名的 PNG。按需调整 `LocalSkin` 的优先级。 [本地纹理路径和来源示例](docs/configuration.md#本地纹理与-extralist)
- **皮肤站。** 使用站点公布的 HTTPS API Root，按协议提供资料和 PNG。自定义来源还可使用 `CustomSkinAPIPlus`、`UniSkinAPI`、`WynntilsAPI` 或已注册的 `provider:<id>`。ElyBy 与 CloakPlus 的默认 HTTP 端点各需精确授权。站点 DNS、服务状态和本地访问策略会影响实际结果。 [接入与声明式 Provider](docs/configuration.md#皮肤站接入与缓存)
- **来源导入。** 可将包含单个来源对象的 `.json` 或 `.txt` 放入 `ExtraList/`。配置保存成功后，原文件标记为 `.imported`。受信 Java 扩展使用独立 Worker 和本地审批。 [ExtraList 配置](docs/configuration.md#本地纹理与-extralist) · [可信 Java Provider](docs/java-worker.md)
- **缓存。** HTTP 缓存位于 `caches/horizon-csl/`，POST 请求跳过 HTTP 缓存。启用默认关闭的 `enableLocalProfileCache` 后，可按当前策略回退到可信资料。Java ProfileCache 导入会逐槽检查来源并保留原件。 [缓存位置与清理](docs/configuration.md#皮肤站接入与缓存)

## 已知限制

> [!WARNING]
> **Horizon LAN 发送端可能漏发物品头颅的 `minecraft:profile`（组件 72）。** 玩家可能看到默认头颅。隔离修复的发送端已通过收包、原版 Java 26.3 解码和头颅显示验证。正式 Horizon 发行件仍需纳入修复并通过端到端复验。 [上游修复 !21313](https://gitlab.com/horizon-rust/horizon/-/merge_requests/21313) · [Horizon 官方发行目录](https://dl.playhorizon.dev/catalog.json)

| 范围 | 证据与缺口 |
| --- | --- |
| Secure Profile 与 Tab | 固定 Launcher 已通过真实在线名册的正向签名校验，Tab 已截图显示头像。真实在线拒绝路径缺合法负例。签名皮肤到 Tab 像素的来源归属仍未闭环，追加尝试已停止 |
| 官方签名独立 Elytra | 自定义本地独立翼已实拍。已有两次真实在线名册均缺 Elytra 槽，官方 Mojang 签名正样本仍待取得 |
| Java v15.1 生产兼容 | 受控 JAR/ZIP 和合成缓存已有验证。仍需可追溯的生产历史 ProfileCache 原档、第三方生产 SPI 发行件与授权，以及真实回调证据。当前模型为每个 Provider 使用独立 Worker |
| GPU 显存 | RTX 5070 Ti 对照中，同相位 WDDM 进程专用显存中位数上升 **78.70 MiB**。追踪到的 Vulkan 对象和绑定的设备内存均已释放，增长归因和物理显存回收仍待证。追加尝试已停止 |
| 启动器与 Worker 边界 | NCLR Native/WASM 验证暂停，等待上游回复。Windows 强隔离 AppContainer/LPAC 方案暂停。MXC 隔离副本的同目录硬链接被拒，相关尝试已停止。生产 Worker 按重启应用更改，运行时热迁移保持关闭 |
| 披风预算与侧车组合 | 首次加载时预算耗尽，随后同一 PNG 的 `.mcmeta` 侧车被拒或暂不可用时，整张条带可能替代首帧。此连续场景来自静态审查，尚待复现 |

Linux 游戏内验收因宿主资源准备失败而阻断，现有证据不能将其归因于 HMOD 本身故障；其他启动器实机和多人长时资源压力仍待验。 [Alpha.1 预发布说明](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1) · [完整已知问题](KNOWN_ISSUES.md) · [Worker 平台边界](docs/java-worker-isolation.md)

## 构建与验证

使用 Rust **1.99.1**、项目的 `Cargo.lock` 和固定 Horizon SDK。在已准备工具链的工作区执行以下命令。 [Windows 与 Linux 前置条件](BUILD.md)

```sh
cargo horizon-mod check
cargo test --locked --lib
cargo horizon-mod build
```

普通 Cargo 测试覆盖 Rust 库逻辑。宿主注入点的编译和链接由官方 Launcher **Native Build** 验证。历史 Alpha.1 自动化记录为：Windows Rust 243 项通过、0 失败、23 忽略；另行运行的 Windows Java 21 夹具 23 项通过；Ubuntu WSL2 Rust 245 项通过、0 失败、24 忽略。忽略项不计入通过数，本次 README 审查未重跑这些测试。Windows 已有单人世界中的披风帧切换和高清纹理上传证据；双端构建通过不等于 Linux 游戏内验收通过。 [平台矩阵与验收范围](https://github.com/xiaota888/Horizon-CSL/releases/tag/v0.3.0-alpha.1) · [构建产物](BUILD.md#native-模组和产物)

## 反馈与联系

- **作者与维护者** [xiaota888](https://github.com/xiaota888)
- **项目主页** [xiaota888/Horizon-CSL](https://github.com/xiaota888/Horizon-CSL)
- **缺陷与兼容性反馈** [GitHub Issues](https://github.com/xiaota888/Horizon-CSL/issues)
- **邮箱** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ: 522220599**

反馈时请附 CSL 版本、Horizon 构建、操作系统与渲染环境、Provider 类型、复现步骤和已去除账号凭据的日志。 [贡献指南](CONTRIBUTING.md)

## 许可证与版权

Horizon CSL 以 **GPL-3.0-only** 发布，保留 MCCustomSkinLoader v15.1 的原有版权与许可证。Horizon SDK 由官方渠道单独获取。本项目由 xiaota888 独立维护。 [许可证](LICENSE) · [版权归属](NOTICE) · [第三方说明](THIRD_PARTY_NOTICES.md)
