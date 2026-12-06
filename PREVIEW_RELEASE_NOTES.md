# Horizon CSL 0.2.9 Preview

> [!NOTE]
> **READY WITH LIMITATIONS** · Minecraft Java 26.3 · Horizon `f1bb66f`
>
> 本地预览测试包。完整 Java CSL v15.1 移植仍在推进。

## 主要功能与改动

- 继承 0.2.9 已验收的皮肤、披风、Elytra、缓存、Provider 和旧 Authlib 兼容功能。
- 高清图集像素预算改用固定 Rust 工具链的 `try_update`，保留比较更新、预算和释放语义。
- 中文 README 与完整英文 README 同步安装、配置、Provider、宿主限制及反馈入口。

[变更记录](CHANGELOG.md) · [下载与安装](README.md#安装与下载)

## 实机与限制

Windows RTX 5070 Ti 硬件 Vulkan 和 Linux WSLg llvmpipe 软件 Vulkan 均重新构建 Native，并在本地世界显示测试皮肤和静态披风。Linux 硬件 Vulkan、macOS、NCLR 实际加载和公网 Secure Profile 名册尚未验证。

> [!WARNING]
> 固定官方 Horizon 发送端可能漏发头颅物品的 `minecraft:profile`（组件 72）。专项发送端修复已通过双平台实机验收，尚未进入官方发行端。请在独立测试实例中试用 Preview。

[完整已知限制](KNOWN_ISSUES.md) · [测试报告](docs/test-report.md)

## 反馈与联系 / Feedback and contact

- **反馈邮箱 / Feedback email** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ** 522220599

欢迎反馈 Bug、提出功能建议，以及交流兼容性、皮肤站接入、使用帮助和其他项目相关问题。

Use these contacts for bug reports, feature suggestions, compatibility, skin-server integration, help using the mod, and other project-related discussions.
