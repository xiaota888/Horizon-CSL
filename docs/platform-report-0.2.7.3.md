# Windows 与 Linux 验收

| 环境 | 构建与运行 |
|---|---|
| Windows RTX 5070 Ti，硬件 Vulkan | 官方 Native `native-f1bb66f-af3a6ca9fb55`。《Minecraft 26.3》单人、三连接、双本地资源包反转、回环服下发资源包、离场重入和强制 Secure Profile 均运行。 |
| Linux WSLg llvmpipe，软件 Vulkan | 官方 Native `native-f1bb66f-819fbc90c939`。执行同类单人、多人、包覆盖、并发和签名场景，保留 ELF 依赖检查。 |
| Linux 硬件 Vulkan、macOS、NCLR Native/WASM | 本轮无相应实机证据。目标 SDK 和工具链继续隔离。 |

两平台 Native DLL/SO 的输入与官方 HMOD 的 71 个文件逐项一致。规范化 SHA-256 为 `fe317ffea1e984e5da895d12c99a60670a87d3cfe4ece2a78e2cbf29b6f93462`。Linux 运行官方 SDK 的 Host/WASM 检查并生成 HMOD。Windows 用同一官方 SDK 源码和同 commit Rust 工具链执行原生 Host 和 WASM Cargo check，官方 Cargo 扩展的 Windows 下载地址返回 404，交付包采用 Linux 官方构建。Native 在对应渲染设备实跑。

运行证据包括单人、多人和签名截图，资源包初次自动化等待未完成，经两端写入仅限本轮回环实例的测试服资源包接受项重跑，服务器包下载及反转通过。Linux 首次复用的场景脚本选中了 0.2.7.2，已单独保留为基线记录；本报告采用确认 `client_setup` 版本为 `0.2.7+compat.3` 的重跑证据。
