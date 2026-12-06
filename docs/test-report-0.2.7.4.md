# Horizon CSL 0.2.7.4 专项修复与双平台验收

基线为封存的 0.2.7.3。开发前确认正式源码逐项匹配 212 个文件，独立复算 246 项上版交付并重放其 Review Pack。对外版本和目录名为 0.2.7.4，Cargo 和 Horizon Manifest 采用合法 SemVer `0.2.7+compat.4`。SemVer 构建元数据不提高版本优先级，以显式 Native 构建 ID 和源输入校验识别。

## 修改与验证

动画修复涉及 `src/profile/textures.rs`、`src/texture/{mod,cape_animation}.rs`、`src/horizon/{hd_atlas,pack_wings,runtime,diagnostics}.rs` 和 Native mixin `animate_capes`、`store_hd_skin`、`pack_sprites`。新增 2048 共享图集槽，兼容回退继续使用宿主路径。测试覆盖晚于首帧出现的内嵌翼、逐帧合成、独立翼帧表、名册淘汰、图集切换、槽不可用和 2048 原像素。详见各专项报告。

| 验收项 | 通过 / 失败 / 跳过及结果 |
|---|---|
| Windows Rust lib 和 Workspace | 各 151 / 0 / 0 |
| Linux Rust lib 和 Workspace | 各 151 / 0 / 0 |
| Windows 和 Linux 工作区工具 | 各 16 / 0 / 0 |
| Horizon SDK | Linux 官方 CLI 的 Host/WASM 检查和官方 HMOD 构建通过；Windows 针对同一 SDK 的 Host/WASM Cargo check 通过 |
| Windows Native / RTX 5070 Ti 硬件 Vulkan | `native-f1bb66f-9cae320813de`，实际进入单人和多人地图 |
| Linux Native / WSLg llvmpipe 软件 Vulkan | `native-f1bb66f-7007259f8dce`，实际进入单人和多人地图 |
| 动画与静态 Java 对照 | 双端原输入及 Java 图与基线逐项相同，动画八个时点均零差异。静态六组零差异。 |
| 游戏动画、2048、资源包 | 双端真实上传 2048 Skin 和两类非正方形装饰，三帧合成、两帧独立翼、替换资源包与截图通过。 |
| 双端多人场景 | 每端一个正式账号客户端与两个协议测试玩家。回归头颅、Tab、聊天头像、旁观、跨维度、资源包覆盖与本地反转、离场重入。 |
| 带动画的离场与重载 | 每端八轮，协议解码错误 0。已控制旧 HTTP 响应和会话更新顺序。 |
| Secure Profile | 两端正式账号本机在线服通过，另有固定正样本 2 个及拒绝样本 4 个。公网远端缺可核实环境。 |

旧基线 2048 新断言按预期失败。开发中修正 Rust 借用顺序和宿主 `read_limited` 的 `u64` 参数类型。Windows 独立探针补上锁定的系统导入库搜索路径后重跑。上表仅计最终套件。同一批 Rust 用例分别从 lib 和 Workspace 入口运行。

## 最终候选验证评估

| 分类 | 事项 |
|---|---|
| 已实现并通过实际验证 | 主要样本动画逐帧合成、独立动画翼、双平台 2048 原尺寸、静态场景与本机签名、资源包重载下有序离场。 |
| 已实现但证据不足 | GPU 旧共享图集销毁及显存长期趋势；严格同帧的真实 GPU 提交、释放与离场排列。 |
| 外部环境无法验证 | 已授权且可核实强制 Secure Profile 的 26.3 公网远端名册。部分 Provider 的有效公网正样本。 |
| 已知兼容性边界 | 大于 2048 软回退；2048 共享一槽；资源包动画翼及混合内嵌帧的路径仍有限；Java ProfileCache 缺身份和来源时需要显式映射。 |
| 尚未实现 | APNG/GIF 播放、JVM 插件、动态二进制插件及已提交 GPU 操作的逐玩家取消。 |

0.2.7.4 为收尾开发版本，适合独立审查。建议在补齐 GPU 释放、同帧实机、公网签名及待验边界后再判断最终候选是否满足验收。交付包含 74 张实机截图、双端运行诊断、源码重放证据和完整 SHA-256 清单。
