# Horizon CSL 0.2.6.4 测试与验收

开发前，C 盘权威项目的 112 个归档条目与 0.2.6.3-r2 源码逐字节一致，基线 ZIP SHA-256 为 `ebb5f2f12cbb56059d3b6fb93a60a308ab70c9a53216002819784767309928af`。Tab Clear 使用回调前后皮肤表计算最终变动，本版保留了对应实现与测试。

## 实际变更

- 新增 `src/horizon/hd_face.rs`、`hd_face_tests.rs`。标准模型中 12 个逻辑像素对应 48 个高清纹素，超出宿主原实现 32 的单面限制。新实现在原 256 RGBA 上读取 alpha > 8 的纹素，连续同一行共用顶面，在透明边界和面边界生成侧壁。非标准面保留原多边形。
- 修改 `src/mixins/hd_geometry.rs`、`src/horizon/{hd_atlas,skin_geometry,mod}.rs`。沿用原模型树、皮肤槽、开关、模型缓存键及世界/图集代次。移除了 256 皮肤的额外 128 RGBA 蒙版；64 和 128 的模型仍沿宿主原路径。
- 修改 `src/profile/resolver.rs`、`src/network.rs`、`src/texture/mod.rs`。显式启用 checkPNG 的远程 Legacy 来源在确认槽位与缓存新响应之前检查文件头。先前缓存的 HTML 无法充当有效纹理或发出其条件请求。旧的合法缓存键继续查找。对应测试在 `src/test_suite/{resolver_tests,network_tests}.rs`。
- 更新 Cargo.toml、Cargo.lock、horizon-mod.toml、两份 README、NOTICE 与本版三份报告。没有添加依赖。

## 独立验证结果

| 项目 | 本轮实测 |
|---|---|
| 修改前复现 | 两个定向测试按预期失败。几何宽度得到 128；Legacy 把 HTTP 200 HTML 作为成功皮肤，阻断后续槽位补齐 |
| Rust 库测试 | `cargo test --lib --locked --offline`，89 通过，0 失败，0 忽略；r2 原有 84 项，本轮净增 5 项 |
| Rust workspace | `cargo test --workspace --offline --locked`，89 通过，0 失败，0 忽略，0 条 doctest；与库测试有重叠 |
| 构建工作区 | Python unittest 的 16 项隔离、路径与源同步测试全部通过，0 失败，0 跳过 |
| 源模型探针 | 从实际准备好的 26.3 entity-models.json 读出 Classic/Slim 的 72 个外层面，其中 40 个至少一个维度超过 32。用生产 Rust 几何函数处理空白、满覆盖和棋盘格，共 216 组检查通过，覆盖面积、顶面数、裸露边数与裙边 UV |
| Horizon SDK、打包 | 官方 cargo horizon-mod check 完成 host、wasm 两轮检查；cargo horizon-mod build 生成 HMOD。包校验清单见 verification/package-check.json |
| Native | Windows、Linux 均用指定 f1bb66f 构建；版本标识与库哈希见平台记录 |
| 本机 TCP | Legacy 三槽补齐与缓存旧 HTML 恢复；HTTP 200/304、离线回退、坏重定向及超限输入有自动化回归 |
| 公网 | 用最终 Rust 库和独立空缓存，通过原默认 OptiFine 条目查询公开样本 Notch，下载解码 64×32 披风，写入 1 项权威 ProfileCache。其余站点本轮无逐站公网验收 |
| Windows 实机 | 官方 play 进入 26.3 单人集成世界，client_setup 回报 compat.4。原账号已有签名属性验证成功，记录到 Skin 与 Cape。仅在隔离配置中加载合成的 256×256 Skin、128×64 Cape，诊断显示 hd256 键及两个槽位上传。第三人称正背视角、披风、开启/关闭 3D 外层画面对照，以及 list 计分板触发的单人 Tab 自定义头像均有游戏截图 |
| 生命周期与安全 | Profile 签名否决、UUID 隔离、PlayerInfo 更新与清除、Tab Clear 最终 revision、旁观目标切换、forceUpdateSkull、动画预算与释放、HTTP/DNS/缓存策略均走自动化测试 |

红测与最终绿色日志分别保留。Windows 首次 Native 链接暴露宿主模型已是 Arc，修正为克隆其内部 Part 后两平台重建成功。Linux 初次启动缺少私有库的 SONAME 链接，在本版隔离依赖目录按库中 SONAME 修复。首次 Cargo workspace 运行复用了两份 SDK 路径之间的生成代码，改用该测试独立的 CARGO_TARGET_DIR 后完整重跑通过。

## 验收边界

游戏截图位于交付目录 screenshots。hd-on-close 与 hd-off-nohud 使用同一世界、皮肤、镜头朝向和视野；截图用于核对轮廓，逐纹素正确性由独立几何断言验证。首次单人普通 Tab 按键时列表未显示；随后在同一隔离世界设置 list 计分板，hd-tab.png 已显示玩家名、分值和自定义头像。未验证本版多人服务器切换、Linux 游戏画面、独立鞘翅和物品/放置头颅的全部显示面、正式账号换肤、整机断网及 GPU 耗时。大量对抗性遮罩的多人帧时与内存峰值也待测。APNG、GIF 和服务私有动画见功能矩阵。

工作区由 C 盘权威源码同步到 v0264 三个隔离目标。历史审计覆盖 C 盘 outputs 的 820 项以及 F 盘 v0263/artifacts 的 128 项。通用审计以 C 盘已有的 0.2.6.2 归档作为工具的历史锚点；本轮开发的比较基线单独使用 0.2.6.3-r2。最终源包、HMOD 条目及两个 Native 输入摘要由交付脚本逐项复核。
