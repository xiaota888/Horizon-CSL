# Horizon CSL 0.2.4 测试报告

验证日期为 2026-12-04。目标为 Minecraft Java Edition 26.3、Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`、Mod API 0.2、SDK package format 6、Rust 1.99.1。客户端入口使用官方 Native Mod。隔离实例为 `horizon-csl-test`，实机客户端为 Windows x64、Vulkan。上游补丁专用服构建在 WSL Ubuntu x86_64 上运行。

## 基线与复现

以 0.2.3 交付源码快照为基线，ZIP SHA-256 为 `5ba4e5668dc7d0cdbba11282283621c554baca22a3413edef0f80e9cc296d6ff`。修改前的 `src/` 与 ZIP 一致。0.2.3 的 `native-f1bb66f-7b95f7a7096e` 及其测试记录用于追踪回归。0.2.4 默认 JSON 与 0.2.3 逐字节一致。

按基线确认、出站编码复现、签名 roster 验证、UUID-only 查询、回归和归档的顺序推进。Horizon `item replace` 把头颅的 `DataComponentPatch` 保存到 `StackData::other("minecraft:profile")`。保存态到协议的回归测试在编码前直接检查到该值。`lan::guest::stack_to_network` 进入 `network_stack` 时，旧版内置组件映射遗漏 `minecraft:profile`，客户端收到头颅物品而缺少 Profile。Minecraft 26.3 以 `ResolvableProfile.STREAM_CODEC` 编码已解析 GameProfile 或部分 Profile，再写入 `PlayerSkin.Patch`。目标 Horizon 的 `Component::Profile` 已可读取该格式，接收侧由 `item_sync::profile_tag`、`item_data::decode_components` 和 `item_render::stack_view` 将组件交给 CSL。

| 实际服务端 | 输入与客户端观察 | 证据 |
| --- | --- | --- |
| 原版 26.3 专用服，离线 `127.0.0.1:27125` | UUID-only 头颅收到 `id` 和空 `properties` | `final-uuid-raw-stack.json` |
| 原版 Horizon f1bb66f 专用服，离线 `127.0.0.1:27122` | 相同名称头颅命令返回成功，客户端物品缺少 `components`，解码错误 0 | `horizon-unpatched-commands.log`、`horizon-unpatched-repeat-stack.json` |
| 打补丁的 Horizon f1bb66f 专用服，离线 `127.0.0.1:27127` | 最终 Windows 客户端实际连入，分别收到名称、UUID-only、完整签名 Profile。移除 Profile 的头颅无可读 Profile。UUID-only 和签名头颅显示 Notch 皮肤，解码错误 0 | `horizon-patched-commands.jsonl`、`horizon-patched-slot-{1,2,3,4}.json`、`horizon-patched-status.json`、`horizon-patched-head.png` |

上游测试对组件缺失和显式移除分别断言了 `Slot` 的 `added`/`removed`。运行中的客户端快照只能证明移除后组件不可见。真实服务端仅测本机专用服。集成服务器和 LAN 仍待单独测试。

## 构建与自动化测试

| 测试 | 实际结果 | 证据 |
| --- | --- | --- |
| `cargo test --lib` | 49 通过、0 失败、0 跳过，基线 46 项保留 | `rust-sdk-final.log` |
| `cargo horizon-mod check` | host、wasm 均通过，SDK 固定构建 | `rust-sdk-final.log` |
| `cargo horizon-mod build` | 官方工具成功生成 Native 源码型 HMOD | `package-build.log`、`package-verification.json` |
| `horizon-launcher native-build . --instance horizon-csl-test --version nightly-2026-11-22-f1bb66f --trust-native-code` | Windows x64 构建成功。最终标识 `native-f1bb66f-11aba74eb3a3`。客户端初始化成功，实测加载的两个 DLL 与清单匹配 | `native-final.log`、`native-mods-final.json`、`loaded-final-modules.json`、`client-final-024.log` |
| `cargo test --locked -p horizon-client-lib --no-default-features --lib lan::guest::tests -j 4` | Horizon 上游 23 通过、0 失败、0 忽略，4367 项被命令过滤。含保存态经真实 `Slot` codec 往返、签名保留及组件移除 | `upstream-test.log` |
| `HORIZON_GAME_BUILD_ID=f1bb66f353cf67f2aa4665293fc75c8d91186fc7 cargo build --locked -p horizon-game --no-default-features -j 4` | WSL 上游完整构建成功，已实际启动 `target/debug/horizon-client --dedicated --nogui`。第一次构建缺少 Git 元数据，按 `build.rs` 显式设定构建标识后成功 | `upstream-build-final.log`、`horizon-patched.log` |
| 固定样本与协议探针 | 真实 `PlayerInfoUpdate`/`Remove` codec 与 CSL `ProfileTable` 两条记录往返。`ADD_PLAYER` 为 `0x01`，latency-only 不替换 Profile。验证重复、隔离、Remove、Login、坏签名、坏 value、UUID 不匹配、非法及不可信 URL | `roster-probe.log`、`roster-probe-024.rs` |
| Mock 和本地 HTTP | 现有测试覆盖公钥失败注入、来源安全回退、HTTP 离线缓存、重定向前校验和玩家隔离。新增测试覆盖 UUID 分类、返回 ID 核对、重复绘制只保留一个 pending、超时冷却和旧任务丢弃 | `rust-sdk-final.log` |

## 签名 roster 和 UUID-only 实机结果

| 环境 | 实际结果 | 证据 |
| --- | --- | --- |
| 本机原版 26.3，`online-mode=true`、`enforce-secure-profile=true` | 一个正式 Minecraft 账号认证成功。候选 `native-f1bb66f-7b33e37118d1` 验签并应用 roster 皮肤，显示 Tab、第三人称与披风。最终 `native-f1bb66f-11aba74eb3a3` 切入在线服后重新应用经签名验证的 roster 皮肤，协议解码错误 0 | `vanilla-online.log`、`client-online-024.log`、`client-final-024.log`、`online-signed-roster-uuid-head.png`、`online-signed-third-person.png`、`final-online-after-switch.json` |
| Mojang 公网 Sessionserver、官方公钥和纹理服务 | 不在 roster 的 Notch 头颅，输入仅 UUID，后台解析、验签、下载并显示皮肤。候选与最终客户端均记录 `(UUID-only)`。最终客户端日志还记录了个别纹理响应超时与逐槽位保留，其皮肤仍成功显示 | `uuid-only-stack.json`、`final-uuid-raw-stack.json`、`client-online-024.log`、`client-final-024.log`、`horizon-patched-head.png` |
| 离线 UUID | 本机在线服提供一个无 roster 的 v3 头颅，仍显示默认头颅。RFC 4122 v3/nil 拒绝发起公网查名由测试覆盖 | `offline-v3-head.json`、`offline-v3-default-head.png` |
| 原版 26.3 离线服的三条真实连接 | 一个 Horizon 观察端与两个官方 Horizon 测试机器人，三种身份和皮肤。Tab、玩家模型、披风和独立鞘翅已查看。kick 后名单缩到两条，机器人重新连接和客户端切服再返回后恢复三条，解码错误 0 | `final-three-status.json`、`final-three-tab-uuid-head.png`、`final-three-capes.png`、`final-independent-elytra.png`、`final-after-player-left.json`、`final-offline-after-rejoin.json`、`final-offline-after-rejoin.png`、`vanilla-offline.log` |

目标网络中的 Mojang 服务、`online-mode` 本地认证和公开 `online-mode` 游戏服务器是三种验证。当前仅一个官方账号和两台本机原版测试服可用。第二个官方账号同时在线、公开服务器 signed roster 仍未验证。Horizon 基础客户端有一次 Mojang 公钥请求错误，CSL 独立验签路径仍应用了皮肤。真实公网公钥服务中断没有单独验证。

## 回归边界与清理

- 热栏、手持以及测试场中已有的放置头颅有画面证据。0.2.4 未逐项重测生存/创造背包全矩阵、每个 Profile 变体在放置模式下的渲染、断开整个网络后的恢复和跨维度完整矩阵。
- UUID-only 的延迟重试、取消、旧 epoch 丢弃和异常分类有测试。真实公共网络上的所有重试时间窗口未逐个复测。
- CSL v15.1 默认配置、默认来源顺序与 Provider 实现保留。依赖外部服务的来源本轮未逐个实测。
- 当前 GPU 仍使用原有 64×64 图集。高清、透明专项、动画披风、3D 外层、旁观者，以及 Linux/macOS 客户端 Native 未列为本轮通过。
- 测试结束后关闭本轮隔离客户端、测试机器人和四个本机服务，恢复实例原配置并校验字节，清除本轮添加的三个披风夹具。测试通过启动器正常登录。
