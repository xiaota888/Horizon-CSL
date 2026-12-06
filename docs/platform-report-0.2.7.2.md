# Horizon CSL 0.2.7.2 平台报告

Cargo 与 Horizon Manifest 使用 `0.2.7+compat.2`。Horizon 为 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Minecraft 26.3，API 0.2，Rust 1.99.1。

| 端 | 构建与实机 |
|---|---|
| Windows x86_64 Native | `native-f1bb66f-a92f81210092`，RTX 5070 Ti 硬件 Vulkan。原图上传、单人、三连接、下发包、重载离场与重入 |
| Linux x86_64 Native | `native-f1bb66f-3720653ea60f`，WSLg llvmpipe 软件 Vulkan。相同场景及本机 Secure Profile |
| Horizon WASM | 官方 SDK 静态检查通过，验收画面使用 Native |
| NCLR Native / WASM | 独立目标与 SDK 审计，未构建或运行第三方适配 |
| Linux 硬件 Vulkan / macOS | 未执行 |

执行入口为官方 `horizon-launcher native-build <source> --instance <instance> --version nightly-2026-11-22-f1bb66f --trust-native-code`。两端 Native 包均含 CSL 库、同一构建需要的 patch 库和 Native 清单。游戏本体由官方启动器安装。