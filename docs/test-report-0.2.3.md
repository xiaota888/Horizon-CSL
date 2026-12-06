# Horizon CSL 0.2.3 测试报告

2026-12-04。以 0.2.2 为基础，在原项目内修改。保留 0.2.0、0.2.1 和 0.2.2 的源码、模组与校验文件。

## 源码与环境

- Minecraft Java 26.3，Horizon `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`，SDK 格式 6，API 0.2，Rust 1.99.1，Mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`。
- Java CSL 比对依据是官方 `v15.1` 标签和提交 `5830503dfce07eb272a58754f3d748ba77415107`。
- Windows x64 原生运行，RTX 5070 Ti Vulkan。观察端为 Horizon，两个官方 horizon-bots 独立登录真实服，真实三人名单。Minecraft 官方专用服监听 127.0.0.1:27125，另一个 Horizon 专用服监听 127.0.0.1:27124。两服均为隔离离线测试。原版服务端 JAR 的 SHA-1 与 Mojang 版本清单相同，为 `33680f5f2ac32864d6d7cf5e56a705fdb3e05f4c`。

## 0.2.2 复现与实现依据

0.2.2 连接 f1bb66f Horizon 专用服，`item replace ... player_head[minecraft:profile=...]` 在服务器端成功。客户端手持后日志显示组件键为空，画面为默认头颅（baseline-head.png、client-022-baseline.log）。追踪 `lan/guest.rs::network_stack` 发现该服务端的内置组件序列化未包含 profile。客户端接收端的 `horizon-protocol/item.rs::Component::Profile`、`item_sync::profile_tag`、`item_data::decode_components` 以及 `item_render::stack_view` 已支持具有该组件的物品。原版 26.3 专用服实测载荷含 `minecraft:profile`，控制端直接看到同步物品组件和原始 signature。客户端无法从未发送的组件重建其 Profile。

`resolve_item.rs` 把同步堆栈中仍存在的 profile 补入遗失参数的头颅特殊模型层。`item_head.rs` 统一按名字、UUID、Property 解析，通过现有 worker 与图集缓存输出可用皮肤。最终构建的 `block_head.rs` 复用同一入口。同步的薄客户端路径可渲染手持、热栏、生存背包和创造背包中的头颅。

Tab 源码 `remote/skins.rs::remote_tab_players_body` 已从 Remote.skins 为每个 UUID 取值。实际断点位于 `horizon-client-render/tab_list.rs`，布局用 `online_mode` 跳过离线连接头像。新增 RETURN Hook 修改玩家列表返回的布局标志，保留真实连接认证状态。SDK 原生检查发现 `draw_tab_list` 的直接表达式注入含不支持的宏，改用调用它的轻量视图入口。另一次 Native 编译发现 SDK 与模组的 serde_json 类型来自不同编译单元，现将组件经字符串边界传递，并缓存解析结果。

## 分层验证

| 类别 | 实际结果 |
|---|---|
| Rust | `cargo test --lib` 46 通过，0 失败，0 跳过。保留原 42 项，新增签名原文/UUID/空异常 Profile、受控公钥故障和实际 Tab 皮肤表生命周期测试。 |
| SDK | `cargo horizon-mod check` 的 host、wasm 两次检查均通过。格式检查通过。 |
| Native | `horizon-launcher native-build . --instance horizon-csl-test --version nightly-2026-11-22-f1bb66f --trust-native-code`。最终 `native-f1bb66f-7b95f7a7096e` 成功，实测加载的 DLL 哈希与构建记录一致。 |
| Mock | 公钥服务返回 NetworkFailure 注入，验证合法 fallback/全失败结果，坏格式签名无需请求公钥。既有 Provider、重定向、缓存和 ExtraList 单测全部运行。 |
| 本地网络 | 原版真实协议同步 Profile。单独 HTTP 测试端点实际返回 PNG、503、404，停止监听后连接被拒，重启后恢复。隔离信任仅允许精确的 127.0.0.1:18435。 |
| 公网 | 通过 Mojang Sessionserver 取得公开签名属性。生产 Resolver 使用固定官方 HTTPS 公钥地址并禁用缓存，验证通过后通过可信纹理域名下载并解码 64×32 PNG。固定样本用原生 SDK RSA 验证，篡改签名和内容均拒绝。 |
| 游戏 | 0.2.3 实际初始化，最终构建在 Horizon 复测带签名/坏签名放置头颅、手持 UUID-only、头像和三人皮肤。 |
| 多人 | 两个 bot 与观察客户端真实登录 Minecraft 26.3，进入主世界、跨维度、离开、重入与切服。本轮观察到的最终 decode_errors 为 0。 |

DLL SHA-256（Windows x64）

- `horizon_csl.dll` `016e2a34b1b404613fffbf303e038b5d8393847a42efb52a342bccaac0054ce3`
- `horizon_patch.dll` `8ed5da087c488982fbb85b39cfb2c1d5eafa9e4cf57355a0cf573dc95c635097`

## 游戏场景与证据

证据为交付目录 verification-0.2.3 下的真实游戏截图、原生构建日志和控制端状态。初轮全矩阵使用 `6b55d9f8836b`，之后合并放置头颅验证入口并重开最终 `7b95f7a7096e`。最终构建截图以 final 开头，其他图片如实保留其运行阶段。

| 场景 | 具体验证 |
|---|---|
| 放置头颅 | final-tab-items-placed.png 左为有效 Mojang 签名头像，中间是 CSL 本地皮肤，右侧改坏签名后用默认脸。 |
| 手持及物品栏 | held-own-head.png、held-other-head.png、held-mojang-signed-head.png、final-uuid-only-held.png、survival-inventory.png、creative-personal-inventory.png。原版服务器同步时无需额外协议。 |
| 无组件/坏签名/坏 JSON | 空头颅与坏签名恢复默认，坏 JSON 按名字回退到橙色可信本地图（held-empty-head.png、held-invalid-signature.png、head-bad-json-fallback.png）。 |
| 不可信 URL | 未授权的本机端口被拒，后续可信本地皮肤正常显示（head-untrusted-fallback.png）。 |
| 头颅网络异常 | 首次 503 无旧纹理用默认脸，已加载的 503 保留，服务恢复后更新（head-network-503-default.png、head-network-503-keeps.png、head-http-recovered.png）。 |
| Tab 三人 | final-tab-items-placed.png 的三条头像来自各自模型与皮肤，自己与 Bot0 同为青色但自己有眼睛。 |
| Tab 更新/断网 | 热载入本机 CustomSkinAPI 后 Bot0 从青变橙。503 和监听停止期间保留橙色，恢复端点并返回另一 PNG 后变回青色（tab-refreshed-from-http.png、tab-503-keeps.png、tab-endpoint-disconnected.png、tab-http-recovered.png）。 |
| Tab 离开/重入/清理 | 真实 kick 后名单消失；同一 UUID 真实重新加入，首请求 503 时该人显示原版 Alex，另一人保持橙色。恢复后重新变青。将全部来源切为只剩空 GameProfile 后玩家全部回原版脸（tab-bot-left.png、tab-rejoin-failed-default.png、tab-rejoin-recovered.png、tab-confirmed-empty.png）。 |
| Tab 跨维度/切服 | Nether 截图继续显示三人，状态维度已改变。切到独立 Horizon 服务后仅有当前玩家，最终客户端重开回到原版服，三人画像恢复（tab-nether.png、tab-server-b.png、final-tab-items-placed.png）。 |
| 现有渲染 | 生存玩家预览和第一/第三人称皮肤正确。黄色披风与独立蓝白鞘翅分别验证（third-person-cape.png、independent-elytra.png）。 |

## CSL v15.1 来源核对

源码 `Config.initConfig` 使用注册默认来源的优先级排序。默认 JSON 与 0.2.2 逐字节一致，以下名称和排列逐项与官方源码核对。

| 优先级 | 默认来源 | 请求与响应 |
|---:|---|---|
| 50 | GameProfile | 完整属性 base64，纹理类型与 model。CSL 增加签名、UUID 和 URL 信任检查。 |
| 100 | Mojang | 名称批量 POST 获取 UUID，再 GET `session/minecraft/profile/{UUID}` 的 properties。 |
| 200、300 | LittleSkin、BlessingSkin | CustomSkinAPI GET `{name}.json`，哈希拼到 `textures/`，识别 skin、skins、cape、elytra。 |
| 400、550、700 | ElyBy、TLauncher、GlitchlessGames | ElyByAPI GET `root + name`，使用 SKIN/CAPE/ELYTRA 路径和 metadata.model。 |
| 710 | LocalSkin | Legacy 按名字读取原本的 skins/capes/elytras 目录。 |
| 800 | MinecraftCapes | GET Mojang 紧凑 UUID。现有静态 cape 映射。 |
| 810、840 | OptiFine、CloakPlus | Legacy 名称模板下载 cape。HTTP 来源仍需显式逐主机信任。 |

非默认的 CustomSkinAPIPlus 保留同一路径与携带 gameVersion、modVersion、clientID、可选 serverAddress 的 POST。UniSkinAPI 读取 `{name}.json`、modelPreference、skins 和 cape；WynntilsAPI POST UUID，处理 cosmetics 的内联纹理。合并规则仍按配置顺序补齐缺项，尊重 forceLoadAllTextures。ExtraList 保持 JSON/TXT 单对象格式、同来源去重和持久化导入。Java 会删除有效文件，Rust 将已应用文件另名保留。本轮实测了配置热加载及 HTTP CustomSkinAPI，其他公网站点未逐个登录或请求依赖特定账户的皮肤。动画披风及不同来源扩展字段继续按原兼容文档记录。

## 限制与下一步

- 当前 Horizon 专用服务器 f1bb66f 可能遗漏命令生成头颅的出站 Profile。需要上游补齐服务器编码。可用原版 26.3 服务器或任何实际同步该组件的服务端使用本版。
- UUID-only 同服复用已验证。离线 UUID-only 通过 Horizon Mojang 查询的全流程、非标准资源包模型、不同公开 online-mode 多人服务上的 signed roster 验证仍待补。公钥服务故障是注入用例。真实公网公钥停机没有模拟为成功实测。
- GPU 高清 atlas、透明 GPU 专项、动画披风、3D 皮肤外层、旁观者及 Linux/macOS Native 不在本轮实现范围。TCP 游戏依旧连接时只中断了皮肤端点，未断开整台机器的网络。
- 后续优先向上游核对服务器 Profile 序列化，再扩展真实在线服与 UUID-only 测试矩阵。

客户端与测试服务停止并恢复隔离客户端配置。Mojang 公共测试数据由公开 HTTP API 获取，测试中未读取用户账号凭据或认证令牌。
