# 实测报告（开发快照）

日期：2026-12-04，Asia/Shanghai。项目 0.2.0。这里分别记录单元测试、官方编译和真实游戏结果，未将链接成功当作全部功能验收。

## 环境

- Horizon f1bb66f353cf67f2aa4665293fc75c8d91186fc7 / nightly-2026-11-22-f1bb66f；Minecraft Java Edition 26.3。
- Mod API 0.2，SDK package format 6，Rust 1.99.1，horizon-mixins e59da9094f0c2fdda6c627fe9eff22dec6a906f0。
- Windows x64，NVIDIA RTX 5070 Ti，Vulkan。官方启动器隔离实例 Horizon CSL Test，测试世界 CSLVertical，800×600 offscreen 实际渲染，由官方 horizon-ctl 控制。
- 用户原版 26.3 游戏文件已完整启动验证，准备和 Native 链接不再被游戏文件缺失阻塞。官方启动器登录由用户自行完成；开发未读取或导出账号文件、密码、认证令牌。
- Linux/WSL 仅用于 Rust 单元测试、Cargo 工具和 SDK host/wasm 检查，不作为 Linux Native 运行验收。

## Rust 与官方检查

`cargo test --lib`：**27 项通过、0 失败、0 错误、0 忽略/跳过**。tests-final.log 实际输出为 0.2.0，包含配置损坏恢复、未知字段、默认来源、ExtraList、协议解析、UV、透明区域、模型判断、HD CPU 尺寸、披风与翼区分、HTTP 缓存/304/离线回退、Mojang POST/GET 与 UUID 查询缓存、Plus POST payload、运行期关闭重建与 UUID 隔离。

新原始 Profile 快照测试先因缺少模块/字段失败，随后实现并通过。UUID 查询缓存测试先因第二次 POST 在 Mock 离线后失败，随后实现缓存并通过。测试使用本地 TCP 服务和临时文件，不依赖外部皮肤站持续在线。

`cargo horizon-mod check`：已在 0.2.0 成功执行，host 与 wasm 编译完成，工具确认 native route 仅匹配 f1bb66f。首次复查因 WSL 文件被标记 executable 拒绝 Cargo.lock，修复文件权限后通过。无 uses table 是官方工具针对精确构建 Native Mod 的正常提示。

## Native 构建

真实成功的开发构建包括：

| 构建 | 已链接内容 |
|---|---|
| native-f1bb66f-4fc1b863b6e2 | 玩家、披风、独立鞘翅、放置/物品头颅 helper |
| native-f1bb66f-b29b72870b8a | 增加原始 PlayerInfoUpdate 属性快照和服务器地址 |
| native-f1bb66f-a0d5958f4487 | UUID 查询缓存与物品头颅诊断 |
| native-f1bb66f-35478f4e205b | 0.2.0，6 个函数替换；游戏日志确认 0.2.0 初始化 |
| native-f1bb66f-af3db40541e8 | 当前源码，6 个函数替换，69 秒完成；实际启动，确认物品解析入口和组件缺失诊断 |

早期真实错误包括 registry 锁图、重复 ring 本地库、Windows TLS 依赖图、RETURN 的 unit 绑定和借用顺序、头颅 RETURN 临时引用限制，均按诊断修复，没有移除对应功能伪装成功。

游戏 quit 请求返回后立即重启曾遇到运行租约 lock acquisition failed；等待前一进程保存并退出后重启成功。此错误没有被记为模组崩溃。

## 真实游戏场景

| 场景 | 结果 | 证据 / 范围 |
|---|---|---|
| 模组初始化 | 通过 | 日志含 Horizon CSL 0.2.0 初始化，精确构建 f1bb66f |
| 本地皮肤，第一人称 | 通过 | game-first-person.png，洋红手臂 |
| 本地皮肤，第三人称 | 通过 | game-third-person-front.png，青色头/洋红身体/蓝腿 |
| 生存物品栏玩家预览 | 通过 | game-survival-inventory.png；0.2.0 的 game-v020-inventory.png 再次可见 |
| 本地披风 | 通过 | game-cape-rear.png，黄色 cape |
| 独立鞘翅 | 通过 | game-independent-elytra-day.png，蓝白条纹翼；区别于黄色 cape |
| 放置玩家头颅，本地 | 通过 | game-block-head.png，青色测试脸 |
| CustomSkinAPI HTTP 加载 | 通过 | game-http-profile-front.png，橙色头/绿色身体；为本机真实 HTTP 夹具，并非真实公网皮肤站验收 |
| 放置头颅，HTTP | 通过 | game-http-head-block.png，橙色测试脸 |
| 配置热加载 | 通过 | 运行中从 LocalSkin 切换 HTTP 来源，实际画面更新 |
| 无效配置保留有效快照 | 通过 | game-invalid-reload-retained.png 与日志中的重载失败/继续使用有效配置 |
| HTTP 服务停止后的缓存回退 | 通过 | 停止本机夹具、缓存过期并重新载入配置后，game-http-offline-cache.png 仍显示橙色头；没有断开整机网络 |
| 退出重启配置与本地纹理 | 通过 | game-restart-skin.png；正常保存退出后官方 play 重启仍显示本地皮肤和独立翼 |
| 物品/手持头颅 | 未通过验收 | 当前解析入口执行，日志报告客户端 profile 组件缺失、组件键为空；图标/手持仍为默认纹理，不与放置头颅混为一项 |
| Tab | 未验证 | 单人仅一个玩家，没有出现 Tab 面板，不能将按键成功记为渲染通过 |
| 真正其他玩家、多人差异与跨服 | 未验证 | 当前仅隔离单人测试；单元测试 UUID 隔离不替代多人画面 |
| 原始服务器 textures 属性 | 编译/单元测试通过，游戏未验证 | 待带第三方 URL/更新/移除的实际多人包场景 |
| 高清 GPU 细节 | 未完成 | CPU 保留高清处理；上传目前仍缩小到 64×64 槽位 |
| 半透明 GPU / Slim 全场景 | 未验证 | 当前夹具不是完整 alpha/模型矩阵验收，CPU 测试通过不替代 GPU 验收 |
| 默认公网来源、Plus、UniSkin、特殊站实际联网 | 未验证 | 已有解析与请求 Mock，未逐一公网游戏验证 |
| 旁观者、内联 Profile、换世界、资源包重载 | 未完成验收 | 仍需专项接入与回归 |

截图由真实 Horizon 客户端产生，未合成。截图中教程 toast、照明变化不作为模组故障。外部 Mojang session join 超时不等同于本地皮肤模组崩溃。

物品头颅的可复查调用链：Game::resolve_item_in_hand → item_render::stack_view → ItemStack::data / item_data::components_tag。当前回调记录到的 patch 缺少 minecraft:profile，而同一世界服务器 `/data get entity @s Inventory` 可显示测试头颅的 name/id 数据。需要继续核查物品组件同步、解析和 GUI/手持快照保留链；不能据此断言整个 SDK 无法支持头颅。运行中加载的 horizon_csl.dll 与 horizon_patch.dll SHA-256 曾逐一与所选 Native 构建核对一致，排除了只看新日志却运行旧补丁的误判。

## 包检查

已使用官方 cargo horizon-mod build 生成 .hmod，并以 cargo horizon-mod check 对包进行检查，报告 native-mod、native-1、26.3 与精确 Horizon/Mixins 提交。ZIP 为扁平官方结构，含 manifest、Cargo.toml、Cargo.lock、LICENSE、NOTICE、README 和 src；未包含 SDK、target 缓存、游戏 JAR、登录文件。官方打包器不收 docs，完整文档与依赖许可证元数据随源码 ZIP 单独提供。

## 尚未达到完整移植验收

仍需完成高清图集、物品头颅、内联 Profile/旁观者、多人/Tab/换世界、透明 GPU 及默认来源逐项验收；forceUpdateSkull、enableLogStdOut、enableCacheAutoClean 的 Java 完整语义也未等价实现。精确缺口见 compatibility.md。当前为可复查的开发快照，不是完整 CSL 移植发行版。

静态检查、单元测试和 Cargo 构建成功，不等于真实 Horizon 客户端运行测试；已实际运行的客户端场景仅以上表列明项目为准。本项目为客户端原生 Rust 模组，未执行 Paper/Folia 服务端测试，这些服务端测试不适用。
