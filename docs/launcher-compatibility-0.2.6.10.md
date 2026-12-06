# Horizon CSL 0.2.6.10 平台报告

Minecraft Java 26.3，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Mod API 0.2，包格式 6。Cargo 与清单版本为 `0.2.6+compat.10`，官方 Native 工具链为 Rust 1.99.1。

| 目标 | 实际构建与运行 | 验收边界 |
|---|---|---|
| Windows Horizon Native x86-64 | `native-f1bb66f-445a1f04047f`，官方启动器退出码 0，单机与本机三人服 | NVIDIA GeForce RTX 5070 Ti，Vulkan，驱动 NVIDIA 616.92 |
| Linux Horizon Native x86-64 | `native-f1bb66f-137871c05f5d`，官方启动器退出码 0，单机与本机三人服 | WSLg，llvmpipe 软件 Vulkan，Mesa 25.2.8 / LLVM 20.1.2；真实 Linux 硬件 GPU 待验 |
| NCLR Native | 仅隔离暂存、检查目标路径 | 已验证 SDK 与适配清单仍缺；未构建、未加载 |
| NCLR WASM | 保留独立 SDK、Cargo、工具链和 ABI | 本轮无 NCLR 模组构建和运行 |
| macOS | 未构建、未运行 | 无可用目标环境 |

官方构建命令如下。在 Windows 独立目标的项目目录中运行第一项。Linux 从独立目标向 WSL 原生文件系统复制同一份输入后运行第二项。

```text
horizon-launcher.exe native-build . --instance CSL02610 --version nightly-2026-11-22-f1bb66f --trust-native-code
horizon-launcher native-build "$project" --instance CSL02610Linux --version nightly-2026-11-22-f1bb66f --trust-native-code
```

| 库 | SHA-256 |
|---|---|
| `horizon_csl.dll` | `67f5ad5bf4fd4cbd8f2a1d3659e921195f5e6a23c22ebc854c41cfe3cd96ea76` |
| `horizon_patch.dll` | `7f40a8ff58436cf6bff4e10ede286eaa45cb8d02fa9d113d52bffaaabf5055a1` |
| `libhorizon_csl.so` | `67400a33232f68f3482e28752bcf6ac9b50d74fb8efb38e693ba812a2e4a1028` |
| `libhorizon_patch.so` | `f41d06d2b2777459005bebc1d31d13c05cf79a02a76618a139d07e694dea6263` |

两平台归一化模组输入 SHA-256 均为 `4a93747284717a5fbc92adc5c757c4075473c15302442031d556b952d2d48b7d`。可通过官方启动器导入 HMOD，并在匹配版本的实例中执行 Native Build。HMOD 中为官方源码形态，构建库的摘要证据单独保存。
