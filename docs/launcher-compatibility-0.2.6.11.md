# Horizon CSL 0.2.6.11 平台报告

Minecraft Java 26.3，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`，Mod API 0.2，包格式 6，Rust 1.99.1。成品版本号是 `0.2.6+compat.11`。

| 目标 | 官方构建 | 客户端环境和验证边界 |
|---|---|---|
| Windows x86-64 Native | `native-f1bb66f-592b3446345b`，PE x86-64 | RTX 5070 Ti 硬件 Vulkan。单机和本机三人服 |
| Linux x86-64 Native | `native-f1bb66f-0e3baa9a8cd9`，ELF x86-64 | WSLg llvmpipe 软件 Vulkan，单机、本机三人服及原版在线安全资料服 |
| Linux 硬件 Vulkan | 无对应硬件验证 | 本轮结果只适用于软件 Vulkan |
| NCLR Native | 独立目标，仅暂存 | 缺已验证的 Native SDK/适配清单 |
| NCLR WASM | 独立目标，保留 SDK、WASM std、mod_abi | 未构建，未加载 |
| macOS | 未构建 | 无目标环境 |

Windows 在独立目标的项目目录执行第一条，Linux 将对应项目复制到 WSL 原生文件系统执行第二条。

```text
horizon-launcher.exe native-build . --instance CSL02611 --version nightly-2026-11-22-f1bb66f --trust-native-code
horizon-launcher native-build "$project" --instance CSL02611Linux --version nightly-2026-11-22-f1bb66f --trust-native-code
```

| 文件 | SHA-256 |
|---|---|
| horizon_csl.dll | `caee0abd5fd942e8a255d776831920293d8ded09dd1b1481b3a716e06bb0e4a9` |
| horizon_patch.dll | `94ecd26bf7150f3c232a1c16aecd254e22a6e16ae077776be4c7f4b3c3d1fba9` |
| libhorizon_csl.so | `44e208a30778d616b839e31895613762265016da86affe0f002a38cdc3e4b035` |
| libhorizon_patch.so | `3b8bd781908980c67fe11cebe5be6950ed6bd0deb0d748a3efb8b63a35dd194e` |

两份官方清单的归一化模组内容摘要为 `6f5cf6af98a1fd709c82fae56b02d3887279aea97f4f5bc8533bcd74c2003fb7`。交付 HMOD 为官方原生源码形态。通过官方启动器导入，匹配实例执行 Native Build。
