# 平台报告 · 0.2.6.6

Minecraft Java 26.3；Horizon f1bb66f353cf67f2aa4665293fc75c8d91186fc7；Rust 1.99.1；Mod API 0.2；格式 6；Cargo 与模组清单为 0.2.6+compat.6。双平台官方 Native Build 的 route=prebuilt、left_out=[]，归一化模组源码 SHA-256 均为 d084fe03971b67eec8f256a455826e765e6c37b8647b4f9e2fb179aa79af0cbb。

| 平台 | 构建与实际加载 |
|---|---|
| Windows x86_64-pc-windows-gnu | native-f1bb66f-7a4765fcc87a。官方 launcher native-build . --instance CSL0266 --version nightly-2026-11-22-f1bb66f --trust-native-code。沿用 sandbox/launcher 的登录环境，游戏目录位于 v0266/game；最终 on、off、equipment 三个进程均实际加载并以 0 退出 |
| Linux x86-64 | native-f1bb66f-6ac1a08b2ae4。官方 horizon-launcher native-build <ext4项目副本> --instance CSL0266Linux --version nightly-2026-11-22-f1bb66f --trust-native-code。ELF x86-64 及运行依赖通过检查。WSLg 有 DISPLAY=:0、Wayland 和 /dev/dxg。官方 play 在读取登录状态后返回 1，提示此 Linux 环境需登录拥有 Java 版的账号。Skin、Cape、Tab、高清外层及游戏退出清理均待 Linux 实机验证 |
| NCLR Native | 独立 staging，缺已经验证的 Native SDK 与加载契约，本轮未构建或运行 |
| NCLR WASM | 独立 SDK、std 与 ABI 1。SDK 树核验通过，尚无本轮可加载模块 |
| macOS | 无本轮构建或运行证据 |

| 最终动态库 | SHA-256 |
|---|---|
| horizon_csl.dll | d05fb15fbbd7dd6876af38efbe4c8e63e288e89d8fd25d09a6440ca5314dc5eb |
| horizon_patch.dll | 7ae2bb63a2699d5d2d7c43da85a1de53b15612b80b72bd91b17ff5d57def7f6a |
| libhorizon_csl.so | e1642a028b18b51b40c1ad9154519acacff0594ea45082f716bd5fb8b60ac952 |
| libhorizon_patch.so | 10664e4f664ef1bf8d365dd37fba944a6ece7c00f9035dcc4d977a2114a7837e |

Linux 第一次直接调用 launcher 时未找到 libxkbcommon-x11.so.0；后续使用本次目标目录的运行库搜索路径构建并执行。账号检查发生在依赖齐全之后。双平台包清单、ELF/ldd 记录以及官方退出结果随 verification 提供。
