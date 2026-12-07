# Java Worker 文件与进程边界

Linux 的 `javaIsolation: "restricted"` 可以加到现有 `java-provider:<id>` 来源对象中。启用后要求 Landlock ABI 3 或以上和可用的 seccomp。系统限制在 JVM 执行前生效。不能建立隔离时该 Worker 启动失败。未指定时沿用 `basic`。Windows 当前支持 Job Object 的基础模式，指定 `restricted` 会拒绝启动。

Linux 受限模式允许读取当前归档快照、JDK 运行目录及系统动态链接所需的只读路径。写入限于该 Worker 的 `tmp`，网络 socket 在该模式内受限。启动器和 Provider 仍共享系统用户身份。此模式需受控的 JDK、批准文件和实例目录。现有公开 Linux 结论基于 WSL 的实际测试。

Windows 的 Job Object 管理整棵进程树并限制为 12 个进程及 768 MiB 提交内存。基础模式沿用启动器身份的文件、网络和访问权限。两端的基础模式适用于本地审查过的 Provider。

使用 `horizon::java_provider_status` 查询已生效的文件、网络、进程限制、配额、进程树及启动失败状态。 [批准与迁移](java-provider-lock.md)
