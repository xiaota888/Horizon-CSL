# Horizon CSL 0.2.1 测试与安全审查记录

日期：2026-12-04（Asia/Shanghai）。在原有项目上迭代，0.2.0 的源码 ZIP/.hmod/测试报告与截图保留；没有重建项目，没有删除原有 provider 或渲染功能。

## 修复前后

| 问题 | 0.2.0 | 0.2.1 |
|---|---|---|
| 无纹理与失败 | Option/Err 聚合后丢失区别，仅 Some 写回，缺少确认清理 | LoadResult 四类，纹理 Set/Clear/Keep；确认空才清理，失败保留 |
| 属性更新 | 旧身份记录与旧 Profile 可能仍可查询 | 完整 Property + revision/epoch，当前 UUID 只发布当前身份；新属性先 Clear |
| 晚到任务 | 工作开始才取配置代次，离开重入可能接收旧答案 | 入队记录配置代次、唯一 ticket；返回时校验身份/代次/ticket |
| 离开/重入/换世界 | 依赖超时清理，缓存可继续持有旧纹理 | Remove/在线 roster 即时剔除；Login 清表；Respawn 切 epoch |
| skins_revision | 原版临时改写与 CSL 覆盖可能每帧递增 | 对比单次更新前后最终 map，最终变化才递增一次 |
| Signature | snapshot 丢失 signature | Property 原文保留；Mojang 官方 key + SDK RSA/SHA-1 验证，状态不伪造 |
| SSRF/HTTP/跳转 | 自动跟随最多 4 跳，无私网与域名信任边界 | 默认 HTTPS、用途/精确主机/端口信任；DNS 地址校验并固定；逐跳重验 |
| 老网络缓存 | 已有 HTTP 缓存 | 当前策略通过后兼容读取旧 key/格式；新缓存用途与信任策略隔离 |

完整语义、官方源码接口与安全限制见 security-0.2.1.md。

## 构建与测试

- Rust `cargo test --lib`：当前 **37 passed，0 failed，0 ignored，0 measured，0 filtered out**，无编译错误。新增测试先以缺失 state/security/ProfileTable 类型失败（v021-red.log），随后实现通过。
- 测试覆盖原 27 项兼容行为，以及显式结果、空 Profile/网络/JSON 错误区分、slot 清理/保留、完整 signature 存储、ADD_PLAYER 与非 ADD 动作、Remove/重入/Login/同 UUID 更新、有界表、特殊 IP 家族、精确主机与端口、Provider/ServerTexture 权限分离、重定向在连接目标前被拒、坏签名不变成 Verified、profileId/JSON 类型错误、skins_revision、旧缓存的授权读取、运行期属性失效/离开/重入。
- 独立使用目标 f1bb66f 的真实 `PlayerInfoUpdate` / `PlayerInfoRemove` Codec 进行编码→解码，再调用生产 ProfileTable reducer，验证 ADD_PLAYER=1、signature、latency-only 不重置、同 UUID 更新、Remove、重入、Respawn/Login。
- 公开 HTTPS 获取 Mojang 的 Notch Profile 与 publickeys（没有读取任何用户登录数据），使用**目标 Horizon 已编译 RSA 实现**验证真实签名成功；篡改 value 后验证失败。两个 probe 的实输出见 v021-codec-crypto-probe2.log。probe 是开发测试工具，不进入模组运行依赖。
- 官方 Native Build 已多次执行，完整渲染回归构建 `native-f1bb66f-1b355f5a9c6e`，30 秒，7 个 mixin/6 个被替换函数（皮肤更新函数同时有 HEAD/RETURN）。运行中的模组/补丁 DLL SHA-256 与此构建逐一匹配（v021-loaded-modules.jsonl）。收尾补入“数据包更新后、渲染 poll 前”的 cached revision 校验，最终交付构建为 `native-f1bb66f-9e045e950337`，29 秒；再次启动并连接真实三客户端多人服务，独立翼和玩家纹理复核见 v021-cacheguard-*.png/json。
- `cargo horizon-mod check` 使用相同 f1bb66f SDK，host 与 wasm 编译；最终结果保存在 v021-sdk-check-complete.log。Native helper 的类型与私有 API 由官方 native-build 验证，不以普通 cargo test 替代。

## 真实多人环境

由用户明确授权本轮隔离测试的 Minecraft EULA。使用官方 Horizon f1bb66f 专用服务，原生 Minecraft 26.3 协议；服务 A 仅监听 127.0.0.1:27122，服务 B 仅监听 127.0.0.1:27124。服务目录均在 work/multiplayer-021，关闭公开 panel，没有向公网开放离线服。

观察端通过官方启动器正常登录后 Play，模组在 Windows x64 / RTX 5070 Ti / Vulkan 实际渲染。两个客户端是**官方 horizon-bots**，直接从已核实的 f1bb66f 官方源码构建 Windows 程序，独立 TCP 连接、完成登录/配置、接收区块并参与服务器 tick。这不是只构造数据的 Mock 单元测试。观察端加两个 bot 共三名在线玩家。

测试名 CSL021Bot0、CSL021Bot1，使用不同本地测试 PNG。加入、离开、重入与切服来自真实服务连接。另有本机开发 relay（27123→27122）转发真实服务所有流量，只在测试者明确写入 inbox 时向观察连接发送标准 PlayerInfoUpdate/Remove，用来覆盖正常服务器命令无法触发的 textures 属性热更新与恶意 URL 场景。relay 没有发明 CSL 握手，不是产品功能，不作为公网服务兼容性证明。

## 场景结果

| 场景 | 结果与证据 |
|---|---|
| 三客户端真实多人 | 通过。status 列三名玩家、两个 minecraft:player 实体，bot 日志 online=2、failed=0 |
| 不同玩家纹理隔离 | 通过。v021-multiplayer-distinct.png：Bot0 青色/洋红，Bot1 橙色/绿色 |
| Tab 列表 | 面板与三人名单通过（v021-tab-multiplayer.png）；当前离线连接没有画头像，**头像渲染不计通过** |
| 原始 textures 默认私网拒绝 | 通过。标准 ADD_PLAYER 指向 127.0.0.1:18434 被拒，日志 HTTP 需要逐主机信任；新属性不继续展示旧纹理（v021-ssrf-blocked.png） |
| 显式逐主机授权 | 通过。仅在隔离测试配置授权 host+port+allowHttp+allowPrivate+serverTextures 后请求测试服务，同 UUID Bot0 由青色变橙色（v021-profile-trusted.png） |
| 网络失败保留 | 通过。测试纹理服务改为 HTTP 503，禁止缓存，Bot0 保持上一有效橙色纹理（v021-network-failure-kept.png），没有当作 Clear |
| PNG/解析失败保留 | 通过。测试服务返回 broken PNG，保持上一有效纹理，日志 Profile 失败（v021-png-failure-kept.png） |
| 明确空 Profile 清理 | 通过。只启用 GameProfile，再发相同 UUID 的空 properties ADD_PLAYER，原皮肤/披风清理为默认（v021-confirmed-empty-cleared.png） |
| PlayerInfoRemove | 通过。relay 发送标准 Remove，roster 中移除 Bot0；真实 kick Bot1 后也收到 Remove，旧纹理不留在列表（v021-player-removed.png） |
| 真实重新加入 | 通过。两个官方 bot 重新登录原服务器，重新发 PlayerInfo；GameProfile 为空时显示默认，没有复用上一轮橙色纹理（v021-rejoined-empty-profile.png） |
| Respawn/跨维度 | 已实际执行。观察端通过服务器传送进入 Nether，status dimension=the_nether、decode_errors=0；再返回 overworld。多人实体返回后的显示仍需按最终截图判断 |
| 服务器切换/Login | 已执行 A→B（独立服务器/独立世界），status=127.0.0.1:27124，只有观察玩家，decode_errors=0（v021-server-switch-status.json）；再返回 A 重建连接 |
| 签名正确/篡改拒绝 | 真实官方公开 Profile 的 SDK RSA probe 通过；真实多人中 Mojang signed 玩家矩阵仍未完整覆盖，不与 unsigned 测试混淆 |
| HTTPS DNS 重绑定/混合答案 | 生产实现固定验证后的 SocketAddr；特殊 IP/策略单元测试通过，未执行真实恶意 DNS 服务器实测 |
| 旧来源协议 | 原有 Mock/解析/配置/UV 测试保持；未重新声称所有公网皮肤站在线可用 |
| 最终构建回归 | 通过。v021-complete-cape.png 为黄色 cape；v021-complete-elytra.png 为独立蓝白翼；v021-complete-head.png 为青色放置头颅与第一人称洋红手臂；v021-complete-skin.png 为第三人称皮肤 |
| 部分成功逐槽位提交 | 通过。修改为新橙色/绿色皮肤并提供损坏 cape PNG，新皮肤更新、黄色旧 cape 保留（v021-partial-newskin.png、v021-partial-oldcape.png）；日志只在错误变化时记录，不每两秒重复同一错误 |
| 多人实际无效 signature | 已发送带格式错误 signature 的标准 ADD_PLAYER。日志明确 textures 签名格式无效；旧属性绑定失效并显示默认，没有假报 Verified（v021-invalid-signature-rejected.png） |

本轮真实多人不依赖第二个用户账号，未读取/记录/导出观察账号的凭据或令牌。仅使用官方 Play 的认证流程。测试截图均由真实客户端生成，未合成。

最终 status 再次列出观察玩家和两个 bot，decodeErrors=0，见 v021-final-multiplayer-status.json。bot 在测试时间到或关闭测试服务器后断开属于预期测试清理，不将其终止连接计作运行中纹理验证失败。早期 probe 曾因误用 Writer.finish 不能编译，已按真实 API 的 Writer.data 修复；通过结果只引用修复后日志。

最终 cached revision 校验已在同一运行期回归测试中验证：先获得有效玩家纹理，再更新生产 Property 表，尚未调用 poll 时 cached 必须立即返回 None。37 项测试重新全部通过，官方 SDK 检查重新执行；最终包不复用早期未包含此检查的源码。

## 未完成与未验证

本轮不开发上传、服务端插件或专用握手。0.2.0 已知的高清 GPU 细节、物品/手持头颅 profile 组件缺失、旁观者/内联 Profile 等未完成项仍保留，不能把本轮稳定性修复当作完整 CSL 移植。

本轮未完成：公网在线服中已签名他人 Profile 的全部场景、第三方自签公钥链、Tab 头像专项、恶意 DNS 服务实测、Linux/macOS Native。HTTP 官方来源安全授权是明确新增约束，地址和默认顺序没改。安全策略只约束 Horizon CSL 自身请求，不能替代同进程 Horizon/其他 Native Mod 的系统级网络隔离。

静态检查、单元测试和 Cargo/Native 构建成功，不等于所有真实 Horizon 场景均正常；本报告逐项标明实际范围。Paper/Folia 服务端 API/测试不适用于本原生客户端模组。
