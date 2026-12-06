# 0.2.6.8 平台与构建

目标为 Minecraft Java 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、Mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`、Rust 1.99.1、Mod API 0.2、package format 6。官方 Native HMOD 携带固定 SDK 的模组源码；安装时由对应平台的启动器 Native Build。Windows DLL 和 Linux SO 分别与最终 HMOD 的归一化内容摘要核对。

| 平台与隔离目标 | SDK / ABI | Native 构建、加载 | 游戏、高清与限制 |
|---|---|---|---|
| Horizon / Windows x86-64 | 官方 f1bb66f 原生接口 | `native-f1bb66f-898d333ac5ab`；实际 play 退出 0 | RTX 5070 Ti，NVIDIA 616.92，Vulkan，64/128/256、Tab、头颅、旁观和翼 |
| Horizon / Linux x86-64 | 同提交 Linux SDK | `native-f1bb66f-a3b548bb39e8`；实际 play 退出 0 | WSLg Mesa 25.2.8，llvmpipe LLVM 20.1.2，软件 Vulkan，256 Classic/Slim、披风和三人 Tab；Linux 硬件驱动待验 |
| NCLR Native | NCLR 独立 Native 目标，缺可验证的 Native SDK | 未构建、未加载 | 无高清或其他功能结论 |
| NCLR WASM | 用户提供的 NCLR SDK，锁定 b6a0203，wasm32-unknown-unknown，mod_abi=1 | 独立锁文件和 SDK；本轮未构建或加载 | 缺本轮 Host 渲染验证，WASM ABI 不用于 Native |
| macOS / 其他启动器 | 需相应 SDK 和目标机器 | 未构建、未加载 | 未验 |

在 Horizon 的独立 staged project 中运行 `cargo horizon-mod check` 和 `cargo horizon-mod build`。Windows 使用 `horizon-launcher.exe native-build . --instance CSL0268 --version nightly-2026-11-22-f1bb66f --trust-native-code`。Linux 从 staged project 将相同的编译输入复制到启动器临时项目，再运行 `horizon-launcher native-build "$project" --instance CSL0268Linux --version nightly-2026-11-22-f1bb66f --trust-native-code`。工作区审计检查三个目标的独立 SDK、配置及输出目录，并核对受保护历史文件。Horizon 编译无需 NCLR 工具链。

| 本次原生文件 | SHA-256 |
|---|---|
| horizon_csl.dll | 78b90abcefae5ca6ca90588aa866a158c24c798e621c91bc5500efd96f9802c6 |
| horizon_patch.dll | cc7d02413237339da7987b9c3fdf90bb6d2e8ec24a98d60c6ef6564f8806a70d |
| libhorizon_csl.so | d93c5fdc57cb52d07ec190456c77fb4e0ee76d53444d0fc8ce7442ec063d60b0 |
| libhorizon_patch.so | 52ce7a69e4c8494c4f49ddff28485463ddcff1280d80a0dad5f63286fea362ae |

最终发行文件的压缩字节哈希另见同目录 SHA256SUMS.txt，验证记录中包含两份官方 Native 清单。
