# 可信 Java Provider

Horizon CSL 0.3.0 Native 可以运行经过本地审查的 Java CSL v15.1 SPI 扩展。每个启用的 Provider 使用独立的 Java 21 子进程，默认配置中没有 Java Provider。扩展以启动器的操作系统用户身份运行。请只批准已审查的代码与运行库。

## 安装 Worker

使用 Java 21 的 `javac`、Java CSL v15.1 原始源码和当前 Minecraft 游戏库生成本地 Worker 工具包。Java CSL 参照提交为 `5830503dfce07eb272a58754f3d748ba77415107`。游戏库需包含 Minecraft 26.3 使用的 Authlib 10.0.77、Guava 33.6.0-jre 与 Commons Lang 3.20.0。

```sh
python3 -B build-targets/java-spi/build_worker.py --java-source /path/to/MCCustomSkinLoader/Common/src/main/java --libraries /path/to/minecraft/libraries --output /path/to/local-worker-kit
```

将生成的 `JavaWorker/` 放到实例的 `CustomSkinLoader/` 目录内。工具包中的四个 JAR 及 `approved.json` 一起安装。HMOD 提供 Rust 调用端。Worker JAR 和游戏库由实例管理员在本地准备。运行时使用 `JAVA_HOME/bin/java` 或绝对 PATH 项中的 Java。握手要求 Java 21。

## 批准并启用扩展

1. 审查扩展归档内容。归档必须在 `META-INF/services/customskinloader.plugin.ICustomSkinLoaderPlugin` 声明一个可加载的 SPI 实现，并提供默认来源条目。
2. 将归档放在 `CustomSkinLoader/JavaProviders/example.jar` 或 `example.zip`。将对应的 SHA-256 写入 `CustomSkinLoader/JavaProviders/example.json`。
3. 在 `CustomSkinLoader.json` 的 `loadlist` 中加入 `{"name":"Example","type":"java-provider:example"}`。列表位置决定该来源的优先级。

```json
{
  "schema": 1,
  "format": "jar",
  "sha256": "<替换为归档的 64 位小写十六进制 SHA-256>"
}
```

每个归档使用 Java SPI 中优先级数值最小的默认条目，随后执行初始化和 Profile 回调。Rust 使用当前实例的现有策略校验返回的 HTTP/HTTPS 纹理 URL。归档资源可通过 Rust 的 `Resolver::java_provider_resource` 读取，调用方需位于后台线程。

配置轮询识别 `enabled: false`、来源删除和审批撤回，观察后会使旧租约失效并结束对应进程。新增、重新启用、版本、依赖及来源选项更新需要重启客户端，日志与诊断会提示。每个 Provider 同时处理一个请求，忙时解析器可继续查询后续来源。超时会结束该 JVM，之后的请求可在 2 秒冷却后按原批准计划重启同一代次。

锁格式 1 支持单归档和随 Worker 明确安装的四个运行库。锁格式 2 另外支持显式锁定依赖。JDK、工具包和审批文件均需作为本地信任配置管理。 [版本锁与平台边界](java-provider-lock.md)

## 自动发现 Plugins 归档

将已审查的 JAR 或 ZIP 放在实例的 `CustomSkinLoader/Plugins/<id>.<format>` 顶层，再在 `JavaProviders/<id>.json` 写入 schema 1 审批。归档文件名使用小写，ID 使用现有 Java Provider 命名规则。新 Worker 工具包支持发现命令，更新工具包时应同时更新其 SHA-256 审批。

```json
{
  "schema": 1,
  "format": "zip",
  "sha256": "<归档的 64 位小写十六进制 SHA-256>",
  "discover": true
}
```

- 首次生成配置时合并插件的默认条目，按 Java 的数值优先级排序。同优先级的内置条目在前，随后按归档 ID 和插件声明顺序。已有 `ExtraList` 导入的条目保留在原位置。
- 已有配置以默认名称精确匹配，接受相同的 Java Loader 类型或缺省类型。原顺序、显式字段和 `enabled: false` 保持有效。要在已有配置使用一条新默认来源，在期望位置加入其原版 `name` 和 `type`，然后重启客户端。
- 每个归档由独立 Worker 加载。自动发现接受一个 SPI 实现及至多 32 条同 Loader 的默认项。重复 ID、冲突 Loader、与内置 Loader 冲突的类型以及无有效审批的归档均无法取得加载位置。已有 `java-provider:<id>` 条目优先保留该 ID，包括禁用条目。
- 如需对发现 Worker 启用受限模式，在审批中加入 `"javaIsolation": "restricted"`。发现阶段执行插件提供的 SPI 和默认条目回调。仅批准可信归档。来源禁用、删除或审批撤回后会撤销对应绑定，新增或恢复在重启后生效。

## 开发验证

使用构建脚本的 `--fixtures` 选项生成测试输入。将 `HORIZON_CSL_JAVA_TEST_FIXTURES` 指到输出目录，再运行 `cargo test --locked --lib horizon::runtime::java_ -- --ignored --test-threads=1`。普通测试会列出这些需要 JVM 夹具的用例并标记为忽略。该套件执行实际 JAR 和 ZIP 扩展并覆盖撤权后的纹理提交。测试夹具含故障注入行为，面向独立测试实例。
