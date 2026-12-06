# 0.2.6.9 平台与安装

Minecraft Java 26.3，Mod API 0.2，package format 6，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`，Rust 1.99.1。模组 ID 为 horizon_csl，Cargo 和模组清单版本同为 `0.2.6+compat.9`。通过官方启动器导入 HMOD，在匹配实例启用，然后执行 Native Build。

| 目标 | 构建标识 / ABI | 游戏与限制 |
|---|---|---|
| Windows x86-64，Horizon 官方 Native | `native-f1bb66f-84504c78de02`，PE x86-64 | RTX 5070 Ti，Vulkan；单机世界及本机三人服；新配置回退、头颅与聊天、Tab、披风、独立翼、移除及释放均有本轮证据 |
| Linux x86-64，Horizon 官方 Native | `native-f1bb66f-5fc7a5c31a33`，ELF x86-64 | WSLg，llvmpipe LLVM 20.1.2，Mesa 25.2.8，软件 Vulkan；实际进入单人及三人服，新配置回退、256 模型、双玩家实体、内联头像、Tab 与单人清理。本轮无 Linux 硬件 GPU 数据 |
| NCLR Native | 独立 SDK、ABI 与 Cargo 目标目录 | 只暂存共享 Core；缺已验证的 Native SDK、目标工具链和原生适配清单 |
| NCLR WASM | 独立 SDK 锁、WASM std、mod_abi=1 | 本轮未构建、未加载；预检缺本地已验证的构建工具及适配清单 |
| macOS、其他启动器 | 未构建 | 未验 |

Windows 命令为 `horizon-launcher.exe native-build . --instance CSL0269 --version nightly-2026-11-22-f1bb66f --trust-native-code`。Linux 在原生文件系统复制相同编译输入，执行 `horizon-launcher native-build "$project" --instance CSL0269Linux --version nightly-2026-11-22-f1bb66f --trust-native-code`。复用已授权启动器环境；各目标的 SDK 与产物独立。

| 最终库 | SHA-256 |
|---|---|
| horizon_csl.dll | f41c552d0a53b8db0ced769f391d6e41bf3060d558c3bbd7dca95067dacd9cf1 |
| horizon_patch.dll | cc3fd62085d8f24559a7f1cd6a6e2e612162005e09c525c43d6055776e7e6220 |
| libhorizon_csl.so | a7ad0673f790a473c1abe396a7b3a2a671dc2eb846d3dc6e8ddb0dd1854a8895 |
| libhorizon_patch.so | d8ab157c849a657c164fad84ecd37cacb1263ae13f6ef9c930a46349f2f353d9 |

两份最终 Native 清单记录相同的模组内容摘要 `1590ae932453f2b2a0eea52a9e4148c38e602f56ad36c4cf405d381167fdaac7`。它覆盖归一化包条目。用户下载的 ZIP/HMOD 文件按原始压缩字节计算的 SHA-256 列在交付清单。
