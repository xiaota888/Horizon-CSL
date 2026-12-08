# Java Provider 版本锁与安全边界

使用现有 [Java 21 工具包构建流程](java-worker.md)，并由实例管理员审查归档和依赖。锁格式 1 按 P0 单归档规则加载。锁格式 2 支持最多 8 个显式依赖。两种格式沿用 IPC v1。

实例在 `CustomSkinLoader/JavaProviders/example.json` 中选择版本。下例的 SHA-256 值为占位文本，安装时应替换为归档的 64 位小写十六进制摘要。

```json
{
  "schema": 2,
  "format": "jar",
  "version": "1.2.0",
  "sha256": "<Provider SHA-256>",
  "dependencies": [
    {"id":"example-helper", "version":"2.0.1", "sha256":"<helper SHA-256>"}
  ]
}
```

将主文件放在 `JavaProviders/example/1.2.0/provider.jar`。主文件为 ZIP 时使用 `provider.zip`。依赖按 `<helper SHA-256>.jar` 命名，放入同一个版本目录。目录只容纳锁中指定的普通文件。版本目录用于离线准备，完成文件和摘要审查后再替换生效的 JSON。使用新版本目录可以保留上一个批准快照的重启材料。删除审批文件或禁用源会撤权。

Rust 每次启动前复算所复制的全部字节。Java 校验归档、拒绝隐式 Manifest Class-Path 及锁内的重复类。依赖的声明顺序就是类加载器搜索顺序。Provider 归档本身优先，固定运行库在父类加载器。缺少已声明文件、重复依赖身份或摘要、由不同归档声明的同名类都会导致启动失败。

0.3.0 的 Java Provider 版本、已批准依赖、来源选项和新增来源在重启客户端后生效。更新已批准版本时建议使用新目录，旧 Worker 在当前会话仍使用原来的批准计划。删除审批、删除或禁用来源，以及要求更严格的隔离会在观察后撤销不再允许的旧租约。恢复审批或重新启用同样需要重启。诊断接口 `horizon::java_provider_status` 返回活动版本、隔离、启动及 `restartRequired` 状态。

Windows 使用 Job Object 管理进程树，限制为 12 个进程及 768 MiB Job 内存。Linux 使用独立进程组、seccomp 和文件大小限制，格式 2 另启用 socket 和部分跨进程操作限制。两端的 Worker 都以启动器用户身份执行，现有系统权限仍可能允许读取实例目录以外的文件。当前支持范围为经过本地审查的代码。
