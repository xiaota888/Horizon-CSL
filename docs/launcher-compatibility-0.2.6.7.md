# 平台与启动器 · 0.2.6.7

正式目标为 26.3 / f1bb66f353cf67f2aa4665293fc75c8d91186fc7，Rust 1.99.1，Mod API 0.2，HMOD 格式 6。两套模组在实际 Native 清单内的源码摘要均为 12eb381465fb04d09b81782a4ce3ab77b54c8ac33b1546f271cbea6079ddd45d。各动态库及补丁库摘要见 verification 下的平台清单。

| 平台 | SDK、ABI 和构建 | 本轮加载与图形验证 |
|---|---|---|
| Windows x86-64 | 官方 SDK，prebuilt Native，native-f1bb66f-f6d902a613d0 | sandbox/launcher 登录环境，CSL0267，RTX 5070 Ti。集成世界与 127.0.0.1:27157 三人测试 |
| Linux x86-64 | 官方 SDK，prebuilt Native，native-f1bb66f-10b5adee4b9a，ELF/ldd 检查 | Ubuntu 用户 xiaota，本轮独立 Launcher Home，官方 account list 数量 1。CSL0267Linux 实际进入两个世界。WSLg + Mesa llvmpipe，未验证 Linux 硬件 Vulkan |
| NCLR Native | 独立 Core staging，缺可验证的 Native 构建契约 | 未构建、未加载 |
| NCLR WASM | 独立 SDK 与 WASM ABI，staging 及隔离路径见 workspace-audit.json | 未交付对应模块，高清 GPU 与加载待验 |
| macOS | 无本轮环境 | 待验 |

官方命令为 horizon-launcher native-build <project> --instance CSL0267 --version nightly-2026-11-22-f1bb66f --trust-native-code。Linux 实例为 CSL0267Linux。官方 play 通过 --version 选择上表各自的最终版本。Linux 多人连接使用仅在 WSL loopback 监听的临时转发，以访问 Windows 只绑定 127.0.0.1 的隔离原版服务。应用层仍使用正式 Horizon 客户端，与两个协议玩家处于同一服务器。
