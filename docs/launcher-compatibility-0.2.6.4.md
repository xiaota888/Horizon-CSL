# Horizon CSL 0.2.6.4 平台记录

Minecraft 26.3，Cargo 与模组清单均为 `0.2.6+compat.4`。Horizon SDK 固定到 `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Mod API 0.2，format 6，Rust 1.99.1，mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`。

| 目标 | SDK / ABI 与产物 | 构建、加载、图形状态 |
|---|---|---|
| Horizon Windows x86-64 GNU | 官方预编译 Native SDK；`native-f1bb66f-ce50fb91361b` | 官方构建和 PE 校验通过，Windows 官方 play 进入集成世界，NVIDIA RTX 5070 Ti / Vulkan，实体、披风、Tab 与 256 外层有截图 |
| Horizon Linux x86-64 GNU | 同一上游官方 Linux SDK；`native-f1bb66f-e8bdf3e9c517` | WSL Ubuntu 官方 Native 链接成功，ELF x86-64 与运行库依赖检查通过。Linux 游戏加载与 GPU 帧尚待验证 |
| NCLR Native | 独立目录，尚缺经过确认的 NCLR Native SDK 与装载契约 | 仅同步 Core。未构建 DLL，普通纹理与高清纹理均未实机验证 |
| NCLR WASM | 用户提供的 nclr-sdk-final.zip；ABI 1，wasm32-unknown-unknown，独立 Rust 1.99.1 MSVC、std、锁与 Cargo 目录 | SDK 工具按 ABI 1 校验 std 锁通过。归档无 .git，未独立证明源码提交。缺可用的构建工具及适配清单，未生成可装载模块，高清渲染待验 |
| macOS / 其他启动器 | 本轮未取得对应宿主构建和验证环境 | 尚未构建或加载 |

Windows 在 v0264 的 `targets/horizon/project` 执行 `horizon-launcher native-build . --instance CSL0264 --version nightly-2026-11-22-f1bb66f --trust-native-code`。Linux 执行相同官方命令，以 ext4 的源码路径代替点号，实例名为 CSL0264Linux。预编译 route 均为 prebuilt，left_out 为空。两份 Native 清单与 HMOD 条目共享源码摘要 `75a5b5ff5ef8edcdfb61d4fdefb8654b0fb4521beb63be8529a5b500141f374d`。

| 库 | SHA-256 |
|---|---|
| horizon_csl.dll | b62a46e1f679d3af8c4d11cc6550dcd791e5b19fd41551ac39b9dc3724e518ac |
| horizon_patch.dll | 561787ebe8ecef4befcad3fd23bac690bf80a5f00ef848cd1149ee6cc0e91522 |
| libhorizon_csl.so | 36033caa255e8af1ccc8340a2ba7b43b39b50ebf286dced211b068e5371177ac |
| libhorizon_patch.so | a2b959e753b4f3602a63f46a6ccdb121237c976beb73d4af21bb5b5747187826 |

**Windows 授权路径。** 在当前进程环境中，官方 account list 对 v0264 和旧 v0263 隔离 Home 都报告零个账号，而既有 sandbox/launcher 报告一个已选账号且 owner 为真。为它单独注册 CSL0264Visual、安装新的已编译版本，并使用 `v0264/verify-game` 承载测试世界。官方 play 完成账号与资源检查。旧实例的 accounts.json 错误 5 仍保留原调查结论。本轮没有读取凭据正文、复制账号文件、更改 ACL 或触发登录。

安装时在匹配 f1bb66f 的 Horizon 启动器中使用本版 HMOD 并执行官方 Native Build。HMOD 提供构建输入，两平台的库分别列于 verification 的原生清单。Horizon SDK 的 wasm 检查结果只适用于 Horizon API。
