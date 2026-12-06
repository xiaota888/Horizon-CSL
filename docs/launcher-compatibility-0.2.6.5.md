# 0.2.6.5 平台与构建记录

Minecraft Java 26.3，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Api 0.2，包格式 6，Rust 1.99.1，模组版本 `0.2.6+compat.5`。

| 目标 | 环境与构建标识 | 本轮验收 |
|---|---|---|
| Horizon Windows | 官方 Native prebuilt，x86_64-pc-windows-gnu，`native-f1bb66f-1b497a5fffef` | 两份 PE x86-64 模块，Windows 实例 CSL0265Visual 已加载。Slim、Cape、Elytra、头颅和多人 Tab 均有截图 |
| Horizon Linux | 官方 Native prebuilt，WSL Ubuntu x86-64，`native-f1bb66f-89d6fe98096e` | 两份 ELF x86-64 模块，ldd 依赖完整；Linux 游戏启动和图形待验 |
| NCLR Native | 独立 SDK、Cargo、目标目录与 ABI 管理 | 仅共享源码 staging，缺可确认的 Native SDK / 加载契约，功能和高清均未验 |
| NCLR WASM | 单独使用用户提供的 SDK、Rust 工具链及 WASM std，sdk-lock、ABI 1 | SDK 树锁验证通过。缺经验证的适配清单与完整构建入口，未交付模块或实测 |
| macOS 及其他 | 本轮无对应宿主环境 | 未构建、未验收 |

Windows 官方构建在 Horizon 目标项目中执行 `horizon-launcher native-build . --instance CSL0265 --version nightly-2026-11-22-f1bb66f --trust-native-code`。Linux 使用相同子命令，以独立 ext4 源码副本为参数，实例为 CSL0265Linux。两个官方 Native 清单均列出单个兼容版本模组，left_out 为空。HMOD 是官方 SDK 生成的源码格式安装包，mod/patch 动态库由匹配客户端的 Native Build 产生。两个平台归一化输入 SHA-256 均为 `4aedaf554283213e48fea5e93ef81d0beb4ac5c21d99a12f0b3a2048acf89dda`。

| 实际库 | SHA-256 |
|---|---|
| horizon_csl.dll | `f8d3e0107609400d9975d3c60e96c5f5a0c062544d832b0c4bf3505bd8d2962d` |
| horizon_patch.dll | `a71171328aaa626b2ec62ce04449d303c13a0a90ce68d50c8c9b86a36fde7d94` |
| libhorizon_csl.so | `d86e70ec8e01037324e51bdcff3ea269442dfee6fa1abaf48ed46aededc9a335` |
| libhorizon_patch.so | `11f9e27c292d14de54d96a3c81f4a3dfaa0bee58bd4f9e804752e91f7ae28f6c` |

Windows 使用 F 盘既有 sandbox/launcher，构建工具缓存与 NCLR 各自独立。Linux 的 ELF 和依赖清单、两个 Native 清单以及三套 target 审计均随包提供。
