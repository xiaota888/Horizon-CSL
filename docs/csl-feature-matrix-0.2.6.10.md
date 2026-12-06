# Horizon CSL 0.2.6.10 与 Java CSL v15.1 差异矩阵

唯一功能基准为 `5830503dfce07eb272a58754f3d748ba77415107`。逐字段历史审计见源码包的 `docs/feature-audit-0.2.6.8.md` 和 `docs/csl-feature-matrix-0.2.6.9.md`。本版继续保留配置里的未知字段、用户来源和 11 项默认顺序。

| 功能 | 本版证据 | 仍有的行为差异或验收缺口 |
|---|---|---|
| 远端下载与逐槽回退 | HTTP 404、503、超时、空正文、HTML、损坏 PNG、304、强制刷新和后续有效来源的 Resolver 回归；本机双平台图形实测 | PNG 之外的任意图像格式未加入 |
| 多 Worker 请求合并 | 16 Fork 共用一次实际 GET 与同一像素；UA、信任、不同 URL、槽位、失败和取消专项 | 候选请求已进入系统 DNS 或阻塞读取时，需等待系统或网络调用返回 |
| 来源并发 | Java 全部提交并按序 join；Rust 图形路径使用有界远程元数据窗口，按配置顺序消费，目标槽有效才停止 | 仅并行独立远程元数据。同一来源自己的多段 Mojang 请求保持有序。GameProfile、本地 JSON 与 Legacy 探测保留顺序。调大或调小线程池仍需重启 |
| 配置旧字段、Gson | 已支持程序和模型标量、能精确解析的整值浮点/字符串、基本类型 null 默认及 Java 布尔字符串 | URL、路径、User-Agent、Horizon 信任字段和扩展开关保持严格类型。cacheExpiry 与线程数量仍有安全边界 |
| 本地目录和 ExtraList | 初始化、重载和导入建立可确定的自定义目录。Legacy 替换用户名为 init。Wynntils 本地文件路径仅建立父目录 | 目录限于 CSL 数据根，跳过 UUID 动态目录；未知协议不创建目录。Java 通用 JSON 本地根按进程路径建目录，本版用 CSL 数据根匹配自身读取规则 |
| Profile/HTTP 缓存 | 旧配置隔离、200/304、重验证、时间回拨、损坏恢复、顺序和离线 Profile 自动化通过 | 新纹理缓存隔离推导出的 Provider 域名，早期通用 HTTP URL 缓存缺少该信任证明，图形路径会重新获取网络纹理；本地与同权限 ServerTexture 仍可复用相应旧数据 |
| 官方及自定义 Provider | 配套报告逐项记载 HTTP/DNS/服务、解析和渲染证据 | 无公网有效样本或未进行实机的来源保留原验收状态 |
| 签名和玩家身份 | 官方 RSA/SHA-1 固定样本、PlayerInfo 生命周期、本机三人 | 公网 secure-profile 现场测试、正式账号换肤待验 |
| Skin、3D、Classic/Slim、64/128/256 | Windows 双手 12 组合；Linux 256 两种模型，软件 Vulkan | 更大的纹理无法保证原分辨率；硬件驱动全组合和透明像素级专项待验 |
| Cape / Elytra | Windows 实机两类独立资源；两端游戏请求有效 Cape/Elytra，Rust 验证不同槽处理不串 | Linux 独立翼的画面专项待验 |
| Player Head / forceUpdateSkull | Windows 手持与放置两个 Profile、首来源只有披风仍检索后续头颅 | 创造菜单全部控件和 UUID-only 正式账号更换皮肤尚未穷举 |
| Tab、聊天、旁观、跨维度、资源清理 | 两端三人 Tab 和内联头像。Windows 两目标旁观、下界往返、离场及配置清空；Linux 世界清空后资源归零 | 其他 GUI 缩放和复杂组件、完整资源包重载现场待验 |
| 动画与 Loader 扩展 | PNG 帧表、.mcmeta、帧顺序和预算自动化保护 | APNG、GIF、站点私有动画和 Java Loader JAR 动态加载仍为边界 |
| 平台 | 官方 Horizon Windows 与 Linux 软件 Vulkan，Native 清单及截图已归档 | Linux 硬件 GPU、macOS 与 NCLR 实机尚缺 |

公网来源的信任例外仅用于专项探针。用户可手动配置自定义来源，默认列表未加入 cloudskin.top。
