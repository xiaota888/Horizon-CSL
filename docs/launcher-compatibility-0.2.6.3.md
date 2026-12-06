# 0.2.6.3 平台构建

收尾修订 R2 的 Windows ID 为 native-f1bb66f-cbee35db1578，Linux ID 为 native-f1bb66f-257a7748b01e。两份 Native manifest 的源码摘要与 HMOD 均为 7717979b1f31d2379ec50218c5d1553de568c7e65817a5095c87245f516c793d（规范化条目摘要）。Windows 官方 Play 返回 1，Linux 完成 ELF 与依赖检查，两个平台的修订版游戏画面均待验。NCLR SDK 锁检查与 Horizon SDK 检查分别记录，本轮未生成 NCLR 或 macOS 模组。

## 原候选版本记录

版本 0.2.6+compat.3，游戏 26.3，官方 Horizon f1bb66f353cf67f2aa4665293fc75c8d91186fc7，Mod API 0.2、format 6，mixins e59da9094f0c2fdda6c627fe9eff22dec6a906f0。以下两套官方 Native 的归一化源码 SHA-256 均为 1f6bbfad50b76d92a2777795300209b3f26b2e0377c29994d031a86a6408396f。HMOD 携带供启动器构建的源码。

| 目标 | SDK / ABI / 工具链 | 构建与加载 | 图形验收 |
|---|---|---|---|
| Horizon Windows | 官方 f1bb66f，Rust 1.99.1，x86_64-pc-windows-gnu | 最终 Native 成功 native-f1bb66f-6dd121ab9206。先行 Native 2eb824b2d81a 的隔离世界记录了真实 client_setup，最终场次见测试报告 | 以对应场次为准 |
| Horizon Linux | 同一官方 commit，x86_64-unknown-linux-gnu，WSL Ubuntu | 官方 Native 成功 native-f1bb66f-2ca9c1e43018。readelf、file 及加入游戏库路径的 ldd 已核验。官方 Play 要求在该环境登录 | 无 GPU 画面 |
| NCLR Native | 用户 SDK 所示源 b6a0203699ba72f8a30815b5a66061b86200af51、上游 69ab572dbd1bf2f2924a424f791014e09d9d0b50 | 仅共享 Core staging；缺独立 Native SDK / 装载契约，本轮未生成 DLL | 待验 |
| NCLR WASM | 独立 SDK，wasm32-unknown-unknown，mod_abi=1，自有 std，Rust 1.99.1 x86_64-pc-windows-msvc | 官方 check-sdk.ps1 成功。预检缺随包构建工具及适配清单；宿主最小链接实测缺 link.exe。本轮未生成可加载模块 | 待验 |
| macOS | 本机无 Darwin 宿主与 SDK | 未编译、未加载 | 待验 |

Windows 官方命令在 v0263/targets/horizon/project 执行 horizon-launcher native-build . --instance CSL0263Verify --version nightly-2026-11-22-f1bb66f --trust-native-code。Linux 官方命令使用相同参数、独立 CSL0263Linux 实例及 ext4 源码工作副本。Linux 初次启动构建工具时缺 libxkbcommon-x11.so.0，恢复复制时遗漏的私有依赖符号链接后成功。SDK host 与 wasm 通过的检查是 Horizon SDK 的检查，与 NCLR ABI 分开。

| 最终库 | SHA-256 |
|---|---|
| horizon_csl.dll | 2d94709b5d147f88907e319ee39068de03563bb29c718de5e2fa5293f8588a37 |
| horizon_patch.dll | 3d1a991baef91e709da3f04e2097560f8dabe5ea76d8f5a9fdeca5e8ed2e6768 |
| libhorizon_csl.so | e887f1c242f04eedc031de0fa849e8a1d775bcd45670b80702bf8c659044d1e9 |
| libhorizon_patch.so | 93dbac778bc60f05188d0d5b8baef7cc83a92b942581a5dfceb859c88ce311c6 |
