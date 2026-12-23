# Horizon CSL 1.0.0 已知问题

固定 Nightly c666da0 已实现组件 72 收发，双端 LAN 头颅显示、Windows、GPU 和其他模组共存待验。NCLR WASM 单独维护，尚未移植头颅。

## 0.3.0-alpha.1 历史记录与待复核项

| ID / 优先级 | 平台与当前状态 | 证据、缺口及下一动作 |
| --- | --- | --- |
| MIG-RELEASE / 发行策略 | 0.3.0 生产入口采用重启生效。运行时显式撤权仍生效 | 候选热迁移的发布原子性、跨 Provider 在途请求及宿主异常退出继续待验。 |
| MIG-PUBLISH / 潜在 P0 | Windows、VM、WSL，发布步骤一致性待证 | 源码显示撤权早于 Settings 替换。验证生产临界区中断。 |
| LINUX-VM / P1 | 原生 VM，ABI 4 探测已过 | 实跑产品受限 Worker、成对隔离和宿主退出。 |
| MIG-EDGE / P1 | Windows、VM、WSL，迁移边界证据不全 | 历史两平台各五项。补原生进程创建失败、双候选预检宿主退出。 |
| BUILD-CLEAN / P1 | 三环境，真实构建进程链待测 | 阶段 3 用 JVM 夹具验证了通用回收。用隔离构建和外部并发对照检查 Cargo、rustc 与链接器。 |
| WIN-BOUNDARY / P1/P2 | Windows 26H2，基础隔离部署 | 历史 Job 配额与失败关闭实测。当前系统复核，强隔离部署另评估。 |
| HEAD-72 / P1 | Horizon 固定宿主 f1bb66f 与公开镜像 8c40222，发行阻断 | 已复现漏发物品头颅 minecraft:profile 组件 72，单空格方块头颅是对照。隔离宿主修复待上游发行验证。 [宿主兼容](docs/compatibility.md) |
| JAVA-COMPAT / P2 | Native，可信 Java CSL v15.1 SPI 已有独立 Worker | 非审批扩展、完整动态加载和任意 Java Loader 兼容性尚未覆盖。按当前 Worker 契约补兼容证据。 [Worker](docs/java-worker.md) |
| CAPE / P2 | Native，已验证部分纵向 mcmeta | 通用翼图合成、其他帧布局、GIF/APNG 待覆盖。 [兼容性](docs/compatibility.md) |
| TEXTURE-HD / P2 | Native，有界 2048 图集 | 大图受槽、像素预算约束。补通用缩放与回退；严格同帧 GPU 销毁另做量化。 [兼容性](docs/compatibility.md) |
| PLATFORM / 证据 | Linux 硬件 Vulkan、macOS、NCLR 和其他兼容启动器 | 既有 WSLg 软件 Vulkan 与特定构建结果。补对应实机加载。 [项目测试报告](docs/test-report.md) |
| ROSTER / 证据 | 公网 Secure Profile | 本机协议夹具覆盖签名与 roster。公网真实名册仍待验。 [兼容性](docs/compatibility.md) |
| PROVIDER-UPTIME / 外部服务 | 第三方公网 Provider 状态可变 | 分开记录 DNS、404、策略拒绝和解析。在对应服务可用时复测。 [现有配置](docs/configuration.md) |
| FMT / P3 | 开发工具，继承格式差异 | 历史 fmt 检查存在差异，Clippy 有保留警告。随相关改动核对。 [项目测试报告](docs/test-report.md) |


## 2026-12-08 v15.1 兼容性审查补充

- **HEAD-72 / P1**。历史隔离修复发送端已有物品 Profile 与画面正样本。正式组合关闭条件是可核验的官方发行件与同一 HMOD 的原版 26.3 解码和实机复验。
- **TEXTURE-HD、CAPE / P1**。已有多种静态尺寸的原版 Java/Rust 像素对照和有限图集回退。通用降级、2048 槽满及多图并发、资源重载后的晋升与 GPU 画面仍是优先项。
- **PROVIDER-UPTIME、ROSTER / P1/P2**。默认站点请求路径已有实现。仍需核实站点正样本、明文或信任策略边界、公网认证名册及当前 Launcher 画面。
- **JAVA-COMPAT、PROFILECACHE / P2**。受信 Worker 支持实际 JAR/ZIP，旧档可按身份及来源绑定导入。全量 Java 插件自动发现与默认条目合并、自动原样写回以及远端旧档双向互操作待定。


## 2026-12-08 高清纹理阶段补充

- **TEXTURE-HD / P1**。比例降级、槽满保护、释放恢复与图集代次已通过 Windows/WSL 定向测试。真实多人画面、资源包重载组合和 GPU 对象释放仍待验收。
- **Launcher Native 构建**。预构建宿主拒绝现有 java-worker-tests Cargo feature。仅去除该 feature 的隔离诊断包在 base64 锁版本及离线索引检查失败。保留 SDK 和 HMOD 构建通过证据。

## 2026-12-08 Launcher 构建兼容性复验

- **Launcher Native 构建已关闭。** 固定 Launcher 的 Cargo feature 拒绝与独立 registry 离线索引缺失均已澄清。Windows 和 WSL 用同一 HMOD 完成宿主注入编译与安装。
- WSL DrvFS 数据根会被 Launcher 拒绝，Java Worker 受限夹具也需要 ext4 上的完整检出。局部 Ubuntu 开发库和 ext4 路径已验证。

## 2026-12-08 Java 插件发现补充

- **JAVA-COMPAT / CSL-31**。顶层扫描、本地审批、同归档多默认模板和合并已实现。范围为 schema 1 单 SPI，保留独立 Worker。共享类路径、多 SPI 同归档、同名 Loader 后写覆盖、任意旧配置字段改写和第三方生产插件实机仍有兼容差异或待验。
- **Launcher 测试边界**。本轮 Windows HMOD 安装通过。当前候选的 WSL Launcher、真实客户端画面和第三方生产插件启动仍待验。

## 2026-12-08 Java 插件集成测试阻断

- **CSL-31 真实客户端验证**。环境、相关产物与本地审批已核验。隔离 Launcher 尚无正版登录，官方 Play 退出 1。插件加载、首次配置合并、已有配置保护、退出和重启仍待验。

## 2026-12-08 Java 插件集成复验结论

- **CSL-31** 隔离 Windows 官方 Launcher 与合成插件通过首启、既有配置、重启、缺失及撤权五个本地客户端场景。原正版登录与资源缺失阻断已解除。
- **日志兼容差异** 已有配置中的 Fixture 在发现前仍被公告为不支持，后续 Worker 正常注册。成功 Profile 回调细粒度证明、插件纹理显示、WSL Launcher 和第三方生产插件仍待验。


## 2026-12-08 Java Provider 诊断复验结论

- **CSL-31 日志和回调已验收**。获批 `Fixture` 的启动、重启和重载误报已修复。真正未知类型保留诊断。档案缺失和审批撤回可通过插件级日志区分，两种冷启动负例均无有效绑定，仍可出现未解析的来源提示。已有配置和重启合计记录 4 对真实成功回调。
- **仍待实测**。插件纹理的游戏画面、第三方生产插件、当前候选的 WSL Launcher 真实客户端。


## 2026-12-08 RC 复核

- **CAPE** 横向单行条带和 Windows 两帧实机通过。额外格式、多行布局、WSL 画面及 GPU 压力待验。
- **PROFILECACHE** 可选、仅本地 Legacy 首写与 Java v15.1 读回已验。远端旧档、非空属性凭证和既有 Java 档跨实现刷新待验。
- **HEAD-72** GitLab 主线已有发送修复和接收处理。正式目录的 11cd443 不含同一发送处理，当前候选的发送、解码和真实头颅显示组合仍为 RC 阻断。
- **PLATFORM / JAVA-COMPAT** WSL 官方 Play 需要正版登录。第三方生产样本及 Java Provider 返回纹理画面待验。


## 2026-12-08 第二轮功能开发与集成

- WSL 原候选与新候选通过官方 Play、披风、写回与清理。
- 组件 72 的隔离发送、接收、Java 26.3 解码及截图通过。固定官方发送端仍有实抓反例，正式发行组合阻断。
- 合成 Java Provider 的 Classic/Slim 实机通过。生产样本缺失。
- 同身份损坏缓存回退、四路共享解码及 Windows 2048 重载实证已验。非空属性凭证、远端迁移、多玩家压力和驱动对象回收待验证。

## 2026-12-08 第三轮公开上游复核

- **HEAD-72 / RC 阻断**。GitLab 实际修复提交 `6c38c284ee5f6c9c20be673d94394fd984adcac2` 已在当前主线。官网目录今日复核仍为 `11cd443`，固定 `f1bb66f` 及该版本缺 LAN 发送路径中的组件 72 推送。待正式发送件和可核验的原版 Java 26.3 解码及截图。
- **第三轮调度**。当前聊天缺角色参数和生效的父会话只读条件。独立验收和新候选待完成。
- **NCLR、生产 SPI**。NCLR ABI 1 锁文件已核验，Native/WASM 真机均待测。既有 skinbase 候选的公开 Releases 为空。

## 2026-12-08 第三轮续作

- **HEAD-72** 固定 `f1bb66f` 与公开 `11cd443` 缺发送修复。等待 Horizon 正式发行含 !21313 的可用组合后复验固定客户端。
- **ProfileCache** 已补显式导入档名身份校验。自动非空凭证发现、属性签名和生产远端旧档仍待验证。
- **Agent、GPU、SPI、NCLR** 当前运行环境仍缺显式角色和有效只读，独立测试待办。双端覆盖 CPU 预算释放，GPU 实物证据未取得。WorldQL 确认为旧 SPI 源码，未取得可验收发行。NCLR ABI 1 SDK 已校验，真机待测。

## 2026-12-08 五 Agent 工作流验收

- **Codex 派发入口**。已验证 Windows Appx 内 CLI 与 app-server 的五角色路径。本聊天仍缺显式 `agent_type`。项目 TOML 在普通启动中因信任状态不载入。项目级 Team Mode Skill 已被本机实际加载。
- **临时线程证据**。角色、模型、推理强度与结束状态可从运行事件核验。临时线程不提供完整历史回读。


## 2026-12-08 第四轮验证更新

- **组件 72**。官方目录仍未出现包含 !21313 修复的可验收正式组合。固定 f1bb66f 和当前公开版本维持已知限制。
- **ProfileCache**。Java v15.1 顶层 null 行为已验证，合成凭证双向互操作通过。生产属性签名、无签名生产属性以及远端旧档迁移仍待可信样本。
- **纹理 GPU**。双端 CPU 预算和最后引用回归通过，Windows RTX 5070 Ti 的本轮 Play 有实机渲染。多人高负载和对象级 Vulkan 销毁、驱动回收仍待轨迹。
- **NCLR**。官方 WASM SDK 摘要和 ABI 1 已核验。Native 加载契约、WASM 工具自举及适配和 iOS 实机仍待验证。
- **Java Provider Worker**。Windows 23、WSL 24 个显式 Java 21 夹具通过。本地 Play 仍出现默认 discovery 警告，生产 Provider 回调待验证。生产配置变更按重启生效。
- **独立验收权限**。Agent 4 的 Windows 测试通过，其沙箱拒绝 WSL 枚举。本轮 WSL 由主 Agent 执行，独立 Agent 复核验收时已完成的原始日志。


## 2026-12-08 第五轮验证更新

- **ProfileCache**。公开 Mojang 属性的签名和固定 RSA 通过，受控 Java 原档双向测试通过。线上名册和密钥获取链、真实生产历史远端原档仍待验。
- **Vulkan**。宿主共享图集已取得三组对象及视图的创建、销毁和等待记录。分配器返还与驱动物理回收、设备丢失及多人压力仍待验。
- **NCLR**。官方 SDK 和 GNU 工具自举通过，示例 guest 缺离线 wasip1，宿主验证器缺 winapi-util。Native 加载契约、正式 WASM 适配及 iOS 使用待验证。
- **SPI**。WorldQL 等生产候选缺可追溯发行与授权链，实际回调待验。Java Provider Worker 配置继续重启生效。
- **组件 72**。等待上游正式发行并复验 LAN，RC 暂缓。


## 2026-12-08 第六轮验证更新

- ProfileCache 历史生产远端旧档仍缺合法原件。冷缓存 Resolver 在线验签通过，真实 Launcher 签名名册待验证。
- 通过 Vulkan API 对应三个共享图集的绑定内存与释放。物理驱动回收、设备丢失和多人长时压力待验。
- WorldQL 已定位公开源和 SPI 声明，生产分发许可、发行件及真实回调仍待验证。
- NCLR 暂停，等待用户已提交的上游 Issue 回复。
- 组件 72 等待 Horizon 正式发行修复，RC 暂缓。

## 2026-12-08 第七轮验证更新

- 隔离 MXC 副本中的同目录硬链接创建仍被拒绝，独立 WSL 枚举返回 `Wsl/E_ACCESSDENIED`。Windows Native 和 Ubuntu WSL2 主环境的首次写回、并发首次发布及回滚测试通过，独立结果单列。
- Vulkan 四次资源包重载和正常退出新增五代图集的对象及内存 API 证据。驱动物理显存归还、设备丢失和多人长时压力仍待验证。
- Java v15.1 的生产 ProfileCache 历史原档、真实 Launcher 在线签名名册及第三方生产 SPI 的可追溯发行、授权与回调仍缺证据。
- 组件 72 继续等待 Horizon 正式发行修复，NCLR 等待已提交的上游 Issue 回复。Java Provider Worker 配置按重启生效。


## 2026-12-09 第八轮生产证据更新

- 固定 Launcher 真实在线签名名册正向链路已通过。实时负例、Tab 应用及鞘翅仍未覆盖，签名时间戳未设业务过期阈值。
- 本地已盘点历史缓存，仍缺可追溯 Java CSL v15.1 生产远端原档。WorldQL 第一方发行和标签为空，许可证未获得，生产 SPI 回调仍缺合法归档。
- RTX 5070 Ti 15 分钟正常图集清理通过，运行中的 WDDM 进程专用内存计数相位校正后仍上升。驱动物理显存归因、设备丢失和多人长时待验证。


## 2026-12-09 Launcher 功能验收更新

- Tab 已取得真实在线名册和头像画面，签名纹理应用归属与第二玩家仍未证实。
- 自定义本地独立鞘翅已实拍。真实名册 Elytra 槽缺样本，官方独立翼及在线负例待合法输入。
- GPU 第三次对照已结束。目标 WDDM 专用显存同口径回升 78.70 MiB，Vulkan 对象和设备内存完整释放，增长原因仍未知。


## 2026-12-09 RC 前四项验收更新

- 官方签名独立 Elytra 缺 Mojang 签发且含该槽的真实正样本。两次在线名册通过签名校验并报告槽缺失。
- 受信 Java Provider 的 JAR/ZIP 受控加载、资源读取和拒绝路径已通过 Windows JDK 21 测试。第三方生产归档、授权及 Launcher 回调仍缺证据。
- 合法披风动画与 2048 皮肤上传在固定 Windows Launcher 已观测。本轮高清回退、资源保护及 PNG 边界的验证来自自动化，WSL 仅完成构建和库测。


## 2026-12-09 Alpha 质量审查更新

- 已修复普通 Java Loader 选项编辑使已批准自动来源提前掉线。版本和依赖更新的单独场景仍待证。Worker 变更继续重启生效。
- 已修复合法披风条带在动画预算耗尽时回退到整图。独立审查提出组合待证项，初次加载预算耗尽后，同一 PNG 的侧车随后被拒或暂不可用时可能恢复整图。
- 继续披露官方签名 Elytra、真实 Secure Profile 负例、Tab 来源、组件 72、生产缓存与生产 Provider、GPU 显存增长以及 WSL 当前游戏画面缺口。
