# 0.2.9 Preview 与 Java CustomSkinLoader v15.1

Java 行为对照使用提交 `5830503dfce07eb272a58754f3d748ba77415107`。README 的章节组织参考 Java CSL 的 `15-develop` 分支。 [Java 源码](https://github.com/xfl03/MCCustomSkinLoader/tree/5830503dfce07eb272a58754f3d748ba77415107) · [Java README](https://github.com/xfl03/MCCustomSkinLoader/blob/15-develop/README.md)

| 范围 | Horizon CSL 行为 |
| --- | --- |
| 默认配置 | 保留内置 11 项、端点及顺序。首次运行补缺，显式配置、禁用项、未知字段和空列表保留。 |
| ExtraList | 文件名排序和去重。保存成功才标记 `.imported`，导入失败可重试。 |
| Legacy | 默认 LocalSkin 按 auto 探测模型。普通 Legacy 也用 Auto 处理省略、null 或未知模型，和 Java 的显式触发条件有差异。 |
| Plus 和 HTTP | Plus POST 无 HTTP 缓存。`serverAddress` 只分享经允许的公网 IP 字面值，未确认主机名会省略。ElyBy 和 CloakPlus 的明文端点独立精确授权。 |
| 逐槽资料 | 按当前策略验证 Skin、Cape、Elytra。合法兄弟槽可独立保留，失去授权的槽停止应用。 |
| Java ProfileCache | 只导入能验证来源的资料。无旧路由证明的远程数据重新请求。`forceDisableCache` 同时禁用 HTTP、Profile 和 UUID 缓存。 |
| 头颅 | 支持普通名和旧 Authlib U+0020 内联资料。原官方 Horizon 发送端漏发组件 72，物品无法取得对应资料。原 HMOD 在隔离发送端的结果属于宿主专项。 |
| 纹理 | PNG、96×48 和 160×80 静态披风、独立 Elytra 与已确认的动画路径有既有验证。`.mcmeta` 支持受尺寸、帧数和预算约束。 |
| 插件加载 | 支持 ProviderPlugins 声明式 schema 1 来源。暂未提供 Java Loader 执行及 Java SPI 插件加载。 |

平台、外部 Provider 状态及验收边界见 [已知限制](../KNOWN_ISSUES.md)。较早的 0.2.6.2 兼容记录另行保存在 [历史文档](compatibility-historical.md)。
