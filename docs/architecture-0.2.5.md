# 0.2.5 架构与启动器边界

共享 Rust 代码负责配置、来源、Profile、验证、网络和像素处理。`profile::Property` 现在独立于 Horizon 包快照，可由不同适配层无损传入。`profile::resolver` 仍复用现成的载入状态和头颅模型，后续有第二个已获 SDK 验证的调用方时才继续提取。

Horizon Adapter 继续负责原生事件、包快照、会话与渲染接入。`src/horizon/hd_atlas.rs` 处理高清像素引用与槽位选择，`src/mixins/` 是固定构建的 SDK 代码。来自其他启动器的扩展只有在真实 API 不同且核实后才加入对应 Adapter。高清矩形注册和精确像素上传都是可选能力，Horizon 的回退仍沿用普通纹理上传。

`build-targets/stage.py` 以 C 盘项目为唯一源头，向 F 盘各目标单向同步。每个目标拥有独立的 `project`、SDK、`cargo-home`、`toolchains`、`target` 和 `artifacts`。官方 Horizon 按 Cargo 相对依赖使用 `project/.horizon/sdk`，NCLR WASM 在 `sdk/nclr-sdk-final/` 中读取锁和 `std/`。两套 NCLR staging 仅含共享 Core，启动器专用 Cargo 与模组清单仍待其接口就绪。`--refresh` 在更新前核对现存 staging 和临时副本，冲突会报告相关文件。每套目标保存各自的源码清单与产物校验位置。 [工作区审计](workspace-audit-0.2.5.md)

本轮先完成缓存与高清实现，再补上构建隔离。通用化没有阻塞官方 Native 路线。NCLR 的接入验证取决于其指定的 SDK、工具链和实际加载能力，相关状态见 [启动器兼容表](launcher-compatibility-0.2.5.md)。
