# Horizon CSL 0.2.7.1 测试报告

版本为 `0.2.7+compat.1`。从 0.2.7.0 完整源码快照继续开发，共核对 176 个基线源码文件及 148 项交付校验。基线上游 Java CSL v15.1 为 `5830503dfce07eb272a58754f3d748ba77415107`。

| 检查 | 实际结果 |
|---|---|
| `cargo test --locked --offline --lib -- --test-threads=1` | 142 通过，0 失败，0 跳过 |
| `cargo test --locked --offline --workspace` | 142 通过，0 失败，0 跳过，另有 0 项 doctest |
| 边界并发重复运行 | 使用最终 lib 测试二进制运行 100 次，100 通过，0 失败，0 超时 |
| Python 工作区工具 | 16 通过，0 失败，0 跳过 |
| `cargo horizon-mod check` | Host 和 WASM 均通过，保留 Rust 1.99.1 原子 API 弃用告警 |
| `cargo horizon-mod build` | 官方 HMOD 成功，71 项内容与两端 Native 输入一致 |
| Windows Native | `native-f1bb66f-746bbc1d9c57`，RTX 5070 Ti 硬件 Vulkan |
| Linux Native | `native-f1bb66f-e33eae45e73b`，WSLg llvmpipe 软件 Vulkan |
| 双端三连接实际运行 | 各 0 协议解码错误，各 2 次远端 Tab 清除。8 次资源包重载。观看头颅、披风、鞘翅、512/1024、Tab、聊天内联、旁观与下界往返 |
| Provider 声明式接口 | 两端本机游戏发出实际 Provider GET。坏图槽回退，健康 Cape 和独立翼显示 |
| 服务器资源包 | 两端回环原版服请求 ZIP，HTTP 200。带 SHA-1 的绿色翼压过两层本地包 |
| Java 贴图对照 | 六组 UV 组合，四组可见像素零差异，两组实测存在差异 |
| 单账号本机正式 Secure Profile | 最终 Linux 构建签名验证、Skin/Cape 解码与 Tab 实测通过 |
| 公网远端 Secure Profile | 缺具备当前条件的公网测试服，待验 |
| 公开 Provider | 下载解码、空结果、明文拒绝、DNS 失败和 HTTP 403 的分项结果见 Provider 报告 |

官方 Native 命令为 `horizon-launcher native-build <source> --instance CSL0271[Linux] --version nightly-2026-11-22-f1bb66f --trust-native-code`。构建时的源码和库产物 SHA-256 见 `verification/package-check.json`。

红灯证据在 0.2.7.0 加入逐槽测试后复现 `auto credential` 失败。开发期间修复了一处 Rust Option 被消耗后的借用错误。下发资源包首次脚本在自动接受提示阶段超时，使用隔离实例为指定回环夹具预设资源包接受后，双端复跑完成。
额外独立场景让玩家在新图集应用前离开，两端均保留有效连接和正确重载结果。总计 45 张 1280×720 游戏截图。工作区最终复核了 1903 个历史文件、Horizon SDK 1674 项与 NCLR WASM SDK 11358 项。
