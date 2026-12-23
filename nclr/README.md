# Horizon CSL for NCLR 1.0.0

[下载 NCLR 测试包 / Download test HMOD](dist/Horizon-CSL-NCLR-1.0.0.hmod) · [SHA-256](dist/SHA256SUMS.txt)

此目录是独立的 NCLR WASM 客户端适配版。仓库根目录为 Horizon Native 主线。请只加载一个版本。

默认向 LittleSkin 发送玩家列表中的玩家名。进入世界前可在模组设置中选择只查询自己、更换到 BlessingSkin 或关闭查询。支持皮肤与静态披风，独立鞘翅、玩家头颅和 Java Worker 尚未移植。

29 项逻辑测试通过。覆盖 Kit 提供的最多 80 名玩家，优先本机。启用列表纹理优先时，下载完成及重载前分别复核皮肤和披风。重载上传失败后重试一次。官方 Kit v2 当前标准库通过链接、API 和初始化检查。此前完整目录扫描在历史 legacy-darwin 库失败。客户端注册、设置、真实网络和渲染仍需实机验证。

## English

This directory contains the NCLR WASM client port. Load one version at a time. By default the mod sends player names from the player list to LittleSkin. Before joining a world, you can restrict queries to yourself, select BlessingSkin or disable queries. Skins and static capes are implemented. Separate elytra, player heads and Java workers are pending.

29 logic tests passed. The client processes up to 80 Tab entries, local player first. With profile preference enabled, it checks skins and capes separately before binding and restoring. A failed restore is retried once. Linking, API checks and initialization passed with the current Kit v2 standard library. An earlier scan of all libraries failed on the historical legacy-darwin library. Registration, settings, live networking and rendering still require a device test.

## Build

Run from this directory with Rust 1.99.1 and the official NCLR Kit v2 under kit/nclr-java-mod-port-kit. SDK tree 5469c7471a453d99c119c662e7dc902c675ddae7, target client a143b581fb23b276bf6cf09acff9f475162607f0, ABI 1, layout 1, API 0.2. The license notices include inherited Native project context. See horizon-csl-nclr/Cargo.lock for the actual dependency set.

    cargo test --manifest-path tests/Cargo.toml --locked --lib
    & .\kit\nclr-java-mod-port-kit\tools\build-wasm.ps1 -ModDir (Resolve-Path .\horizon-csl-nclr).Path
