# Horizon CSL 0.2.6.7 验收记录

目标 Minecraft Java 26.3、Horizon f1bb66f、Mod API 0.2、包格式 6。对照 0.2.6.6 发布源码 SHA-256 为 ba031e2804eaa25a5ba77ad758949d1516ab7cdbe99b72c6c00ad12a050804c3。

| 验证 | 结果 | 证据文件 |
|---|---|---|
| cargo test --lib --locked --offline -- --test-threads=1 | 104 通过、0 失败、0 忽略 | final-serial.log |
| cargo test --workspace --locked --offline | 104 通过、0 失败、0 忽略，文档测试 0 项 | final-parallel.log |
| 工作区工具 unittest | 16 通过、0 失败、0 跳过 | workspace-tools.log、tools-final.err |
| ProfileCache 与本地 HTTP | 原目标独立进程 100/100；新五项缓存测试同进程并行，独立启动 100 次全部成功 | repeat.jsonl、cache-suite-100.jsonl |
| 官方 SDK | cargo horizon-mod check 的 host、wasm 检查成功，cargo horizon-mod build 成功 | sdk-final-check.log、sdk-final-build.log |
| Windows 和 Linux Native | 两套官方 native-build 均成功，模组源码摘要一致 | windows-verify-native.log、final-linux-final-driver.log、对应 native-mods.json |
| 真实网络 | OptiFine 返回 Notch 的 64×32 披风。两个公开 Mojang 签名样本通过 RSA/SHA-1，四个修改样本被拒绝。签名样本来自此前保存的资料 | provider.log、roster.log |
| Windows 游戏 | RTX 5070 Ti，Classic/Slim × 64/128/256 × 左/右，共 12 张第一人称截图。另记录主手物品、副手盾牌、披风和独立鞘翅 | on-captures.jsonl、screenshots |
| Windows 多人 | 正式客户端连接本机离线服，两个协议玩家同时在线，最终记录三人、协议解码错误 0。两种头颅在手持与放置场景均随 Profile 改变；Tab 同时显示三张头像，旁观目标切换到两个不同实体，下界状态与返回主世界分别记录 | win-multi-ready.json、win-nether.json、multi.jsonl、screenshots |
| Linux 游戏 | Ubuntu/WSLg 在官方账号授权后进入集成世界。Classic/Slim 的 256 皮肤、正背面和第一人称均已截图。本机服也取得三人 Tab、两个不同玩家皮肤的截图，解码错误 0 | linux-ready-final.json、linux-multi-ready.json、screenshots |
| 多模型压力 | 1/16/24/25/32/64 个独立键，三轮、快速换肤、代次变更、销毁断言通过 | stress.csv、model.log、face.csv |

集成服与本机多人服分别采集。Linux 使用 llvmpipe 软件 Vulkan。下界截图记录了加载过渡；进入下界的证据是 win-nether.json 中的维度和 playing 状态。公网多人正版服、64 名真人同时渲染、Linux 原生显卡驱动和各家 Provider 的全站可用性待验。

本次修订包括活动网格弱索引、统计和宿主更新期的临时持有，涉及 src/horizon/live_geometry.rs、diagnostics.rs、mod.rs、src/mixins/hd_geometry.rs、hd_frame.rs、skin_revision.rs 和 apply_players.rs。缓存和回归测试涉及 src/network.rs、src/profile/resolver.rs、src/profile/cache_tests.rs 和 src/test_suite/network_tests.rs。压力探针为 build-targets/geometry_stress.rs。完整基线差异与逐文件摘要见 review-pack。

原始失败记录位于 verification/pre-fix。Linux 集成世界一次辅助脚本在官方 play 正常退出（0）后因末行 CR 返回 2。修正行尾后的 Linux 多人启动和截图脚本返回 0。Windows 初次后台包装未记录有效退出码，重新用同步管道执行官方 Native Build，实际退出 0。
