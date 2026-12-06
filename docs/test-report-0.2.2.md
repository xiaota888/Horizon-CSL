# Horizon CSL 0.2.2 测试报告

日期：2026-12-04。基于现有 0.2.1 原位修改，0.2.0 / 0.2.1 交付包及源码快照保留。

目标：Minecraft Java 26.3 / Horizon f1bb66f353cf67f2aa4665293fc75c8d91186fc7；SDK package format 6、Mod API 0.2、Rust 1.99.1，mixins e59da9094f0c2fdda6c627fe9eff22dec6a906f0。多人实测构建 **native-f1bb66f-a192be9cc1e9**；补齐 README 后官方重新构建，最终为 **native-f1bb66f-b772f88e33bf**，Windows x86_64 GNU，prebuilt/optimized。两次 mod/patch DLL 的 SHA-256 完全相同（见 final-artifact-comparison.json）；最终安装包的规范化源码摘要与最终 Native 构建记录另行核对。

## 修复前后

| 问题 | 修复前复现 | 修复后 |
|---|---|---|
| GameProfile 验证失败 | 坏签名导致 load 提前失败，本地皮肤不执行 | 拒绝该属性后继续可信来源，缺失槽 Keep；全部来源失败保留错误类别 |
| IPv6 文档地址 | public_ip(3fff::) 返回 true | 拒绝完整 3fff::/20，并测试首尾及邻接边界 |
| 版本升级缓存 | 升级 User-Agent 后旧 0.2.1 缓存不可读 | 在当前策略/用途检查后读取对应旧缓存键，保留文件 |
| revision 疑虑 | 没有确认生产缺陷 | 仅补 HEAD→RETURN 完整测试，生产算法不变 |

初始 RED：40 项中的 38 通过、2 失败，正好复现前两项；另有单项缓存 RED，错误是服务器已离线而无法使用 0.2.1 缓存。原始日志分别为 red.log、cache-red.log。

## 编译、检查、测试

- `cargo test --lib`：**42 passed，0 failed，0 ignored，0 measured，0 filtered out**。相对 0.2.1 新增 5 项；原有配置、来源、Profile、网络、缓存、PNG/UV/透明度和运行期测试保留。
- 新增覆盖：实际 runtime load 的坏签名/不可信 URL/坏 JSON→本地解码→Set，以及无 fallback 的 ProfileFailure 和真实空资料的 NoTextures；注入公钥服务 NetworkFailure 的 resolver 分支；错误状态与成功 Profile 缓存隔离；GameProfile 成功优先级；禁用 GameProfile；IANA IPv6 范围；revision 完整生命周期；0.2.1 缓存用途/策略边界。
- `cargo horizon-mod check`：host 与 wasm 通过。第一次因 Windows 新文件的 executable 权限位被打包检查拒绝；修正为 0644 后完整重跑通过，保留两次日志。没有删除测试文件绕过检查。
- 官方 `horizon-launcher native-build . --instance horizon-csl-test --version nightly-2026-11-22-f1bb66f --trust-native-code`：成功，首次启动器报告 73 秒，README 更新后的最终缓存构建报告 6 秒，目标版本如上。Native 私有 Hook helper 由真实 SDK 构建检查；7 个 mixin / 6 个目标函数保持原样。
- 实际客户端日志打印 `Horizon CSL 0.2.2 初始化`。运行时加载 DLL 的 SHA-256 与该版本 native-mods.json 一致：mod `713ed353aa1ba9dc81f03d75c028c0139e20bde25ce79b90fcde05a313e65ff4`；patch `f3030b710023f201349d336e3c2f569f5ba84998b93375388d290f117c8d16b5`。
- 官方 `.hmod` 打包和源码逐条核对结果见交付目录 package-verification.json。源码 ZIP 包含 docs/许可证，SDK、游戏文件、用户数据与认证资料不入包。

## 本轮真实多人场景

使用用户已授权的隔离专用服务 A（127.0.0.1:27122）、B（127.0.0.1:27124）。两个官方 f1bb66f horizon-bots 独立连接游戏协议，观察客户端正常经官方 Play 登录；三人在线，非仅 Mock。使用 27123→27122 开发 relay 转发真实服务流量，并发送标准 PlayerInfoUpdate / PlayerInfoRemove，未增加产品握手。保留 0.2.1 测试名 CSL021Bot0/1，以复用同 UUID 的已知夹具。

| 场景 | 本轮实测与证据 |
|---|---|
| 三人在线与隔离 | initial-status.json、multiplayer-initial.png：Bot0 青/洋红，Bot1 橙/绿，decode_errors=0 |
| 坏 signature→本地回退 | 先把 Bot0 本地 PNG 改为橙/绿，再发送该 UUID 的带坏签名属性；invalid-signature-local-fallback.png 显示新橙/绿，证明执行了 fallback，未使用无效属性或只保留旧图 |
| 不可信 URL→本地回退 | 恢复 Bot0 青/洋红，发送未授权 http://127.0.0.1:18434 属性；untrusted-url-local-fallback.png 显示新本地图。未开启全局私网/HTTP 权限 |
| 所有 fallback 不存在 | 保持相同属性身份，热改本地路径为不存在；all-fallbacks-failed-kept.png 仍青/洋红，日志记录 Profile 失败并保留。其他空 Profile 玩家按 NoTextures 清理 |
| 确认无纹理 | 空 properties ADD_PLAYER，所有本地来源不存在；confirmed-empty-cleared.png 恢复原版默认模型 |
| 授权后的优先级 | 仅测试配置显式授权 127.0.0.1:18434 + allowHttp + allowPrivate + serverTextures；trusted-gameprofile-priority.png 为服务器橙/绿，优先于本地青/洋红，HTTP 日志实际 200 |
| 网络错误保留 | 对同一属性测试服务返回 503；texture-network-failure-kept.png 维持橙/绿，日志 Network partial failure，不 Clear |
| PlayerInfoRemove | after-remove-status.json：仅剩观察者和 Bot1，decode_errors=0 |
| 切服/Login 清理 | server-b-status.json：地址 27124，仅观察者，decode_errors=0；返回 A 后 returned-server-a.png 中 Bot0 青/洋红，没有复用前连接服务器橙/绿属性 |
| 离开与重入 | 停止两个测试 bot，Nether status 只列观察者；随后同名/同 UUID bot 真实重新登录，最终 status 与截图恢复各自本地图 |
| 跨维度 | nether-status.json 为 minecraft:the_nether，decode_errors=0；随后返回 overworld，并截图检查重入后的纹理 |
| 第一/第三人称、放置头颅 | initial 等截图有洋红第一人称手臂与青色头颅；third-person-cape.png 有当前玩家皮肤与黄色披风 |
| 独立鞘翅 | independent-elytra.png：装备鞘翅后实际蓝白翼，区别于黄色 cape |

所有截图均由实际 Horizon Vulkan/RTX 5070 Ti 客户端生成并人工视觉检查，未合成。原始日志中的 `Horizon: Failed to request Minecraft Services public key` 是基础客户端自身的请求警告，不算作本模组公钥获取故障的受控实测。公钥服务故障分支本轮仅在 resolver 单元测试注入验证，未伪报公网 signed 验证。

## 范围与未验证

默认配置 docs/CustomSkinLoader.default.json 与 0.2.1 SHA-256 相同；配置字段、官方来源顺序、Provider 协议和 Native mixin 声明未改。Java CSL v15.1 兼容测试保留。本轮没有逐个重新访问所有公网皮肤站，协议 Mock 通过不能等同公网端到端验收。

仍未完成/未验证：Tab 头像、手持/物品头颅的 Profile 缺口、完整高清 GPU（当前 atlas 64×64）、透明 GPU 专项、旁观者、公网 signed Profile 全场景、实际恶意 DNS 服务、Linux/macOS Native；旧报告的其他未完成 CSL 项目继续保留。revision 通过纯逻辑完整流程和多人状态变化回归，没有为游戏内部 revision 数值新增调试 Hook，不能宣称逐帧数值已观测。

测试后恢复隔离实例配置和原始 Bot0 PNG，退出观察端并停止测试服务/relay/HTTP/bot；不修改用户账号、认证令牌或公开服务器。

静态检查、单元测试和 Cargo/Native 构建成功，不等于所有真实 Horizon 场景均正常。本项目是 Rust Native 客户端模组，Paper/Folia 服务端构建、plugin.yml/JAR 等规则不适用。当前交付仍为 CSL 完整移植过程中的开发版本。
