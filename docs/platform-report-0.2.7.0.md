# Horizon CSL 0.2.7.0 平台报告

| 目标 | 官方 SDK 和原生构建 | 实际运行 |
|---|---|---|
| Windows x86_64 Native | f1bb66f、Mod API 0.2、package format 6、Rust 1.99.1、`native-f1bb66f-5553597c5286`，PE x86-64 | RTX 5070 Ti 硬件 Vulkan。Minecraft 26.3 三连接，协议错误 0。512/1024、旧版翼、现代翼、独立翼、头颅、Tab 和聊天截图 |
| Linux x86_64 Native | 同份源码及 SDK，`native-f1bb66f-067c8c2ead67`，ELF x86-64，动态依赖解析无缺失 | WSLg Mesa llvmpipe 软件 Vulkan。三连接，协议错误 0。同场景、本机正式 Secure Profile 签名及披风画面、GUI 缩放 2 和 4 |
| Linux 硬件 GPU | 同一 Linux Native 产物 | 待验 |
| macOS Native | 未构建 | 待验 |
| Horizon WASM | 官方 SDK WASM 静态检查通过 | 本 HMOD 的渲染能力走 Native。WASM 游戏加载待验 |
| NCLR Native | 独立目标暂存，无已验证适配 manifest | 未构建或加载 |
| NCLR WASM | 独立 SDK、工具链和目标目录，校验了 SDK 文件与历史副本一致 | 未构建或加载 |

本轮权威源在 C 盘项目目录，F 盘 `v0.2.7/targets` 保持 Horizon、NCLR Native、NCLR WASM 三套隔离。构建前确认 0.2.6.11 的 164 个源码条目以及 126 个交付校验。最终审计复算包括历史版本在内的 1754 个历史交付文件，以及 Horizon SDK 1674 项和 NCLR WASM SDK 11358 项。Native 编译与实际运行使用同一份 mod 输入。

两位额外角色是协议测试玩家。登录的正式账号只有一个。固定签名素材的重放、回环原版在线服务器和公网 Provider 下载分别记录。