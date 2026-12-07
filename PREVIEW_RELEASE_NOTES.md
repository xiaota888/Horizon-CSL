# Horizon CSL 0.2.9 Preview.2

面向 Minecraft Java 26.3、Horizon f1bb66f 和 Native API 0.2 的公开预览。项目内部版本为 `0.2.9`，发布标签为 `v0.2.9-preview.2`。

## 本次变更

- Java Provider 开发工具支持检查 JAR/ZIP、识别 ServiceLoader 声明、读取内嵌资源，并显式导出已有 schema 1 描述符。独立 Java Worker 通过真实编译的可信 JAR/ZIP 夹具验证初始化、资源读取、Profile 回调、异常退出和超时终止。
- 配置、ExtraList 及旧 Java ProfileCache 支持 UTF-8 BOM。Legacy 来源可通过 `horizonJavaLegacyModel: true` 启用 Java 缺省模型行为。Rust 提供经当前来源约束的本地 Java ProfileCache JSON 导出。
- 扩展静态披风尺寸，修复资源包翼合成的取整和遮罩。200×100 和 192×112 的原图及翼合成通过 Java/Rust 逐像素对照。保留 2048 原图、图集竞争和超限回退。
- Windows 和 Linux 各通过同一组 219 项 Rust 测试和 16 项工具测试。发布构建记录覆盖固定 SDK、Native 及 HMOD。该预览的 GPU 实机验收延期。

## 兼容范围

Java Worker 属于源码内的开发与测试工具。生产接入、第三方依赖、操作系统权限隔离、热重载和撤权仍待实现。ProfileCache 自动写回、远端缓存互操作、缓存开关组合及头颅刷新语义仍有差异。Horizon 官方发送端的物品组件 72 修复仍处于外部阻塞状态。

安装前阅读 [README](https://github.com/xiaota888/Horizon-CSL/blob/v0.2.9-preview.2/README.md)、[已知限制](https://github.com/xiaota888/Horizon-CSL/blob/v0.2.9-preview.2/KNOWN_ISSUES.md)，并用随发布提供的 `SHA256SUMS.txt` 核对下载文件。

## English

This public preview targets Minecraft Java 26.3 and Horizon f1bb66f with Native API 0.2. The internal version is `0.2.9`.

- Java Provider tools inspect JAR/ZIP service declarations and embedded resources and export explicit schema 1 descriptors. A standalone Java Worker exercises trusted compiled fixtures for discovery, initialization, Profile calls, errors and timeouts.
- UTF-8 BOM is accepted in existing Java configuration, ExtraList and ProfileCache records. Legacy sources can opt into the Java default model. Explicit local ProfileCache exports use the existing source constraints.
- Expanded static cape layouts and corrected resource-pack wing boundary rounding, with pixel comparisons against Java for 200×100 and 192×112. The bounded 2048 and fallback paths remain covered by regression tests.
- Windows and Linux each passed the same 219 Rust cases and 16 tool tests. GPU and in-game verification are deferred for Preview.2.

The Worker is a source-level development tool. Production Java SPI integration, dependency management, permission isolation, reload and revocation are pending. Automatic Java cache write-back, remote cache interoperability, cache switches and head refresh semantics remain limited. Official Horizon component 72 sender support is still blocked. [English README](https://github.com/xiaota888/Horizon-CSL/blob/v0.2.9-preview.2/README.en.md)