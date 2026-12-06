# Horizon CSL 0.2.6.9 与 Java CSL v15.1 差异矩阵

基准为官方提交 `5830503dfce07eb272a58754f3d748ba77415107`。开发前逐个校验 0.2.6.8 源码包 145 个文件，复读功能审计、功能矩阵、兼容、Provider、测试和平台报告。以下是针对可观察行为的审计结论，未覆盖的配置组合或第三方扩展没有通过认定。官方各字段的默认值和方法可回溯到同一源码包的 [逐字段基线](feature-audit-0.2.6.8.md)。

| 功能 | Java 入口 → Rust 入口 | 本版证据 | 剩余差异或限制 |
|---|---|---|---|
| 默认 Provider、配置项 | Config.initConfig/loadConfig0 → config/defaults.rs、Config::parse | 11 项默认顺序、用户覆盖、首装和已有空列表自动化通过 | Rust 保留显式改址，限制来源数量和线程数。Gson 更宽松的字符串/数值类型转换仍有差异 |
| 已有旧配置 | Config.updateLoadlist、CustomSkinLoader.loadProfile0 → Source::fill_named_defaults/enabled | 新增测试确认缺 type、null、不识别名称和同名官方项能共存；双平台真实游戏使用含无类型条目的列表 | 原文件按原字节保留。用户主动保存/导入时可能规范化空 type 表示 |
| 自定义源与 ExtraList | Config.loadExtraList/initLocalFolder → ConfigStore::import_directory/open | JSON/TXT 导入、排序、同协议去重、保留用户自选地址回归通过 | 仅自动建立标准本地目录。任意模板父目录、非默认本地 JSON 根目录的自动建立待补 |
| 来源优先级与停止条件 | CustomSkinLoader.loadProfile0、UserProfile.mix/isFull → Resolver::resolve_at_target、Profile::mix/full | 逐槽顺序、头颅遇到首源仅披风、非权威回退通过 | Java 并发提交、按序收集。Rust 同一身份按序实际请求，多个身份可以同时加载。上游 isFull 的条件为已有皮肤和披风 |
| Mojang 身份与缓存 | MojangAPILoader.loadGameProfileCached/loadGameProfile/fillProfile → Resolver::mojang_id/source | 空批量结果、无效结构和不同 User-Agent 回归；公网解析及皮肤解码 | Rust 保留 600 秒单调 TTL 与信任隔离。非数组、空缺 UUID 等坏结构按解析失败保留旧资料；单次空 HTTP 正文并未普遍当作无玩家 |
| 各站点与自定义协议 | loader/jsonapi/*、LegacyLoader → src/provider.rs、Resolver::{source,legacy_profile} | 各站的请求、解码、实际显示分列于 Provider 报告 | 默认 HTTP 限制；部分站点无有效样本或 DNS 失败；未全面验证所有站点三个纹理槽 |
| 远端返回的纹理地址 | GameProfileLoader、Mojang/ElyBy/MinecraftCapes → filter_remote_slots、Http::checked_call | 回环混合响应：拒绝 Skin，保留合法 Cape，从本地补齐 Skin；Windows/Linux 实机出现对应配色 | 仅前置检查可静态判定的地址问题。DNS、真实下载中断、坏图像发生在后面，仍可能保留旧槽，而未回溯到后续来源 |
| 签名与身份生命周期 | GameProfileLoader.getTextures、ProfileCache → provider::{verify_property,property_profile}、server_profiles、runtime | 两个已录制合法签名样本、四次拒绝、真实协议重放；本机服加入、移除、旁观、跨维度 | 公网 online-mode + 强制 secure profile 的现场签名 roster、正式账号换肤待验 |
| ProfileCache / HTTP | ProfileCache.updateCache/loadLocalProfile、HttpRequestUtil.makeHttpRequest → profile/resolver.rs、network.rs | 100 次单项、100 轮五项；200/304、重验证、时间回拨、超时和恢复通过 | Rust 以信任范围与身份做摘要。Java credential 本地缓存尚无直接导入；旧混合来源离线副本无法恢复无来源证明的本地路径 |
| 并发及去重 | CustomSkinLoader.THREAD_POOL、PROFILE_THREAD_POOL → Runtime::start、Resolver::fork | 重复头颅排队和同信任范围的披风元数据复用通过 | 不同 worker 同时首次请求相同纹理尚无全局单次下载保证；threadPoolSize 变更需重启 |
| Classic/Slim、透明与 3D | FakeSkinBuffer.parseUserSkin0/judgeType0 → texture::skin/slim、hd_atlas、hd_face | Windows 64/128/256 左右手共 12 组合；Linux 256 两模型第一、三人称；CPU 216 个面/遮罩组合 | 128/256 使用现有高清路径，尺寸更大时不能保证原分辨率。透明度与各驱动未做像素级全组合验收；3D 几何为 Horizon 扩展 |
| Cape / 独立 Elytra | FakeCapeBuffer → texture::cape、mixins/elytra | Windows 实际切换紫红披风与青色独立翼；Linux 背面披风画面 | Linux 独立翼专项、资源包切换后的原版翼附着回退待验证 |
| Player Head / forceUpdateSkull | CustomSkinLoader.loadProfileFromCache → horizon/head、mixins/{block_head,item_head,resolve_item} | Windows 红绿两个 Profile 的手持和放置头颅；LittleSkin 公网资料加载、前后画面 | 创造菜单所有控件、所有离线 UUID 或修改皮肤后的现场刷新未穷举 |
| Tab、聊天头像 | ModelManager0.fromUserProfile → mixins/tab_faces、inline_profiles、宿主 resolve_inline_profiles → GUI atlas | 两个平台各有三人 Tab、两名玩家同屏、两种颜色的聊天内联头像截图 | 同键冲突配置、复杂聊天组件和所有 GUI 缩放值未逐项实机验收 |
| 旁观、清理、重载 | 宿主相机与生命周期 → horizon/spectator、live_geometry、hd_atlas | Windows 两目标切换、下界往返、玩家离开后 3→1→0；Linux 清空配置后归零 | 配置热载有本轮画面；游戏全资源包重载保活仅有自动化及历史记录 |
| 动画、开放扩展 | FakeCapeBuffer、PluginLoader → texture/cape_animation、内置 Rust Provider | PNG 帧表、.mcmeta 顺序与预算测试通过 | APNG、GIF、站点私有动画元数据无通用实现，v15.1 没有统一的上述协议；JVM ServiceLoader JAR 不能直接执行 |
| 其他平台 | Horizon Adapter 与 build-targets | NCLR 两套 Core 独立暂存与预检 | NCLR Native 缺已验证 SDK，WASM 缺适配清单及工具；macOS 和 Linux 硬件 GPU 本轮未验 |

下一步优先验证合法来源的纹理在 HTTP 成功但内容损坏时的逐槽回退，再处理自定义目录初始化与跨 worker 重复下载。需要有效公网样本或指定硬件的项目保留独立验收状态。
