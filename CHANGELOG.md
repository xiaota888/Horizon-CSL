# 变更记录

[English](CHANGELOG.en.md)

## 1.0.0 · Horizon Nightly c666da0

- 修正头颅空属性、HUD 头像、帧内皮肤覆盖和加载失败后的恢复。玩家与头颅分别限制缓存，优先本机和场景玩家。
- 对齐宿主资源包、鞘翅和图集接口。WSL2 Native Build 通过，双端 LAN 和实机渲染待验。

## 0.3.0-alpha.1

本次预发布从 0.2.9 Preview.2 开发而来，面向使用 Minecraft Java 26.3、固定 Horizon `f1bb66f`（Native API 0.2）的测试者。 [构建说明](BUILD.md)

### Java Provider

- Native 客户端可通过独立 Java 21 Worker 运行本地已审批的 CSL v15.1 SPI JAR/ZIP。手动审批支持锁定归档、运行库和 schema 2 依赖摘要。支持 Profile 查询和受控资源读取，并记录启动、回调、撤权和故障恢复状态。 [Worker 使用说明](docs/java-worker.md) · [依赖锁](docs/java-provider-lock.md)
- 启动时发现 `CustomSkinLoader/Plugins/` 顶层已批准的 schema 1 归档，每个归档限一个 SPI。首次配置按优先级合并默认来源，已有配置原位匹配并保留顺序、显式字段和禁用项。获批来源的诊断能区分缺失归档、撤回审批和未知类型。 [实例配置与发现范围](docs/java-worker.md)
- 安装、重新启用、版本、依赖和来源选项更新均在重启后生效。修复了编辑普通 Loader 选项时唯一匹配的已确认自动来源在重启前提前失效的问题。移除、禁用、撤回审批或收紧隔离仍可在运行期间撤销旧租约。 [生效规则](docs/java-worker.md) · [版本锁](docs/java-provider-lock.md)
- Worker 进程树、暂存目录及退出清理由平台机制管理。Windows 基础模式使用 Job Object 和资源配额，受限模式拒绝启动。Linux 受限模式要求 Landlock ABI 3 或以上及可用 seccomp，当前运行证据来自 WSL。 [平台隔离范围](docs/java-worker-isolation.md)

### 纹理与披风

- 支持带明确帧宽高的单行横向披风条带，以及已支持的纵向条带。动画默认帧时长超界时使用静态回退，即使所选帧已各自指定时长。合法动画遇到驻留预算不足时显示首个物理帧，以该帧判定翼区，并可在后续刷新重试。 [兼容说明](docs/compatibility.md)
- 合法静态高清皮肤经过 UV 处理后，长边超过 2048 时按比例缩到 2048。CPU 预算或图集槽不足时保留可用纹理，空间恢复后可恢复高清。保留皮肤和 64 像素兼容图的 RGBA 数据，保护上一帧仍引用的槽，拒绝资源包重载后迟到的旧图集代次。玩家与物品头颅的高清纹理均采用相应的图集恢复路径。 [兼容说明](docs/compatibility.md)

### 配置与 ProfileCache

- 新增游戏内 Mods → Horizon CSL → Config，可独立设置披风和皮肤透明度，默认沿用 JSON。Mod 详情简化为双语描述和 QQ，项目与问题反馈通过底部原生按钮打开。 [配置说明](docs/configuration.md)

- 主配置及 ExtraList 接受字符串、布尔或数字 `userAgent`，与 Java CSL v15.1 的标量读取行为一致。 [配置说明](docs/configuration.md)
- 新增默认关闭的 `horizonWriteJavaLocalProfileCache`。需同时启用 `enableLocalProfileCache`，且 `forceDisableCache` 优先。仅首次发布已验证并逐槽匹配当前来源的本地 Legacy 纹理，保留已有记录。并发首写只发布一份完整文件。 [配置说明](docs/configuration.md)
- Java ProfileCache 支持顶层 `null`（含 UTF-8 BOM）。同一 UUID 和玩家名的首选记录损坏时可查找受支持的旧档。显式映射中带 UUID 与玩家名的档名须同时符合目标身份，纹理仍逐槽检查来源。 [兼容说明](docs/compatibility.md)

### 构建与当前限制

- 移除生产 Cargo 清单中固定 Launcher 拒绝的测试 feature。保留 Java 21 测试夹具，改由 Rust libtest 显式选跑。 [构建说明](BUILD.md) · [夹具运行方式](docs/java-worker.md)
- 固定 Horizon LAN 发送端仍可能漏发头颅物品的 `minecraft:profile`（组件 72）。隔离修复发送端已有通过记录，等待 Horizon 正式发行包含修复的组合。 [已知限制](README.md#已知限制)
- 实际 Launcher 已验证在线签名 Skin/Cape 正向链路及自定义本地独立鞘翅。真实 Secure Profile 负例、Tab 头像的签名纹理归属、官方签名独立 Elytra、第三方生产 SPI 和历史生产远端 ProfileCache 仍待验收。 [已知问题](KNOWN_ISSUES.md)
- Vulkan 测试捕获到对象及其绑定内存的成对释放，Windows WDDM 进程专用显存增长的原因待查。NCLR Native/WASM、其他启动器支持及生产 Java Worker 热迁移仍待验证。 [已知问题](KNOWN_ISSUES.md)

### 未发行开发阶段

从 Preview.2 基线到开发 HEAD 的五笔提交覆盖开发基线、Java Worker 接入、依赖锁与进程监督、文件系统与迁移生命周期、Linux 隔离及迁移发布加固。迁移候选预检、发布前审批与存活性复核、失败回滚和撤权后的代次保护均有实现和受控测试。Alpha 生产入口按重启生效。 [Worker 隔离](docs/java-worker-isolation.md)

| 变更性质 | 本版对应章节 |
| --- | --- |
| Added、Changed、Security & Permissions | Java Provider、配置与 ProfileCache |
| Fixed、Performance & Reliability | 纹理与披风、Java Provider |
| Compatibility、Build & Tooling、Deferred / Blocked | 构建与当前限制 |


## 0.2.9 Preview.2

独立 Java Worker 夹具及声明式迁移、本地 Java ProfileCache 导出、配置 BOM 兼容、静态披风尺寸与翼合成修复。 [完整发布说明](PREVIEW_RELEASE_NOTES.md)

## 0.2.9 Preview.1

- 中文 README 作为主文档，英文 README 同步版本、功能、环境、配置和构建验证。贡献指南及发布说明使用相同的反馈入口。 [中文 README](README.md) · [English README](README.en.md) · [反馈与联系](CONTRIBUTING.md#反馈与联系--feedback-and-contact)
- 高清纹理像素预算改用固定 Rust 工具链中对应的 `AtomicUsize::try_update`，保留比较更新顺序、预算计算和释放行为。

### 从已验收 0.2.9 基线继承

HTTP 缓存升级连续性、gzip、静态披风与动画识别、单空格 Authlib 头颅，以及 96×48 和 160×80 静态披风已由既有阶段实现。Windows 和 Linux 的历史实机范围、官方发送端限制及本轮复验结果见 [已知限制](KNOWN_ISSUES.md) 和 [测试报告](docs/test-report.md)。

## 0.2.8 FINAL FROZEN

历史交付。来源验证、URL 身份、旧缓存回源、描述符撤销和披风回退等安全边界保留。
