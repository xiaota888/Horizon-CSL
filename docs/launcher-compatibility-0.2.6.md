# Horizon CSL 0.2.6 启动器兼容性

当前开发状态见 [0.2.6.1 启动器与平台验证](launcher-compatibility-0.2.6.1.md)。以下为 0.2.6 历史记录。

| 启动器与目标 | SDK、ABI、工具 | 构建与加载 | 纹理能力 |
| --- | --- | --- | --- |
| 官方 Horizon Windows Native | Minecraft 26.3，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，Content API 0.2，包格式 6，Rust 1.99.1 GNU，固定 mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` | 官方 Native Build 已生成 0.2.6。实机状态见测试报告 | 0.2.5 高清槽方案延续，0.2.6 增加有界 3D 几何与动画披风，场景验证单列 |
| NCLR Native | 用户提供的 SDK 包含 `sdk-tree/crates/cargo-horizon-mod/template/native/horizon-mod.toml`。对应桌面 Native ABI、客户端加载契约和专用工具链待确认 | 已建立隔离 staging。未执行 Native 构建及加载 | 专用 Native 纹理接口待验证 |
| NCLR WASM | NCLR `b6a0203699ba72f8a30815b5a66061b86200af51`、Horizon 上游 `69ab572dbd1bf2f2924a424f791014e09d9d0b50`、`mod_abi=1`、Rust 1.99.1 MSVC；`check-sdk.ps1` 通过 | SDK 和工具链置于 v026 的独立目标，`link.exe` 及可用 SDK 构建工具仍缺。未执行 CSL WASM 构建及加载 | iOS 入口实际调用 `horizon_mod_wasm::load_installed`。仍需受控 HTTPS、远端签名快照及修改内置玩家、头像和披风纹理的 Host 能力 |
| 其他 Horizon 启动器 | 暂无足够资料确认可独立复验的 SDK、API 和 ABI | 待验证 | 待验证 |

0.2.6 目标根为 `F:\Codex\Horizon-CSL\work\v026\targets`。每个目标的 SDK、Cargo 配置、工具链和产物目录独立。为符合官方打包规则，生成的 `.cargo/config.toml` 移到目标根，在项目目录的上一级。0.2.5 工作区继续使用原有布局和产物。 [0.2.5 兼容性记录](launcher-compatibility-0.2.5.md)
