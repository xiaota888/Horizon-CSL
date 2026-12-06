# Horizon CSL 0.2.7.1 Windows / Linux 平台报告

目标 Minecraft 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、Mod API 0.2、package format 6、Rust 1.99.1。

| 平台 | 结果 |
|---|---|
| Windows Native | `native-f1bb66f-746bbc1d9c57`，PE x86-64，RTX 5070 Ti 硬件 Vulkan。三连接画面和服务器下发包通过 |
| Linux Native | `native-f1bb66f-e33eae45e73b`，ELF x86-64，WSLg Mesa llvmpipe 软件 Vulkan。三连接、下发包和单账号正式 Secure Profile 现场通过 |
| Linux 硬件 GPU / macOS | 本轮没有实机证据 |
| Horizon WASM | 官方 SDK 静态检查通过，游戏实测使用 Native |
| NCLR Native | 独立暂存，没有已验证的适配 manifest 和实机 |
| NCLR WASM | 独立 SDK、ABI 和工具链，比较历史 SDK 树，运行和适配待验 |

标准签名运行只使用已有正式账号。三连接实机另有两位协议测试玩家。两端 Native 使用同份模组输入。两套系统的 Vulkan 类型在 `verification/pack-evidence.json` 中独立记录。