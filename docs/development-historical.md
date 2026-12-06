# 开发与构建

当前开发交付名为 0.2.6.2，Cargo 和 Horizon 内部版本为 `0.2.6+compat.2`。网络测试使用显式的本机 host/port 信任。真实 Provider 和游戏测试独立于自动测试运行。 [测试报告](test-report-0.2.6.2.md) · [安全说明](security-0.2.6.2.md)

本项目由当前官方 native 模板创建并绑定 Horizon f1bb66f / Minecraft 26.3。不要创建 Fabric/Forge 项目，也不要把 Java CSL JAR 放进实例。

1. 通过官网安装官方 cargo-horizon-mod 和 Horizon Launcher。SDK 下载使用官网提供的官方镜像 `https://dl.playhorizon.dev`，保留官方校验。
2. 在源码根目录运行 `cargo horizon-mod check`，由工具准备 `.horizon/sdk/`。保留随项目提供的 Cargo.lock；其 registry 图已与目标 SDK 对齐。
3. 运行 `cargo test --lib`。测试只使用临时目录与本机 TCP Mock，不要求真实皮肤站在线。
4. 官方启动器准备 Minecraft 26.3 资源并创建独立实例，运行 `horizon-launcher native-build . --instance "Horizon CSL Test" --version nightly-2026-11-22-f1bb66f --trust-native-code`。
5. 登录通过官方启动器完成。不要在脚本中传密码或令牌。运行 `horizon-launcher play --instance "Horizon CSL Test"`。
6. 运行 `cargo horizon-mod build` 生成 `.hmod` 源码包。Native DLL 与客户端由每台机器的启动器编译；不要把测试目录里的整套客户端作为模组分发。

`native-lock` 是官方为新项目生成依赖锁的工具，本项目已经提供锁文件，不需要重复生成。升级共享依赖可能与 SDK 的不可变锁图冲突；尤其 native-tls 0.2.14、schannel 0.1.27 的约束有实际链接依据。不能用删除 TLS 功能的方式掩盖依赖冲突。

普通 Cargo 编译不会编译 `src/mixins/` helper。每次修改 helper、绑定、目标路径都要执行 native-build，不能以 cargo check 代替。当前用到的私有函数与源码位置见 research.md。

Windows 的 GUI 子系统启动器在 PowerShell 中捕获 CLI 输出可使用管道：`horizon-launcher native-build ... 2>&1 | Tee-Object build.log`。必须检查日志中的实际构建结果，不能只看外层 PowerShell 的退出码。游戏退出请求返回后，先等待进程保存并结束，再重启，避免启动器租约锁冲突。

HTTPS 在 Windows 使用 Schannel，在 Linux 使用系统 OpenSSL，在 macOS 由 `native-tls` 接入 Security Framework。Linux 单元测试、SDK 检查、Native 链接和实机验证分别记录。 [平台结果](launcher-compatibility-0.2.6.2.md)

运行记录和原始服务器属性各最多 512 条。每条 textures 属性最多 64 KiB，每工作线程处理图片缓存 64 条。HTTP 缓存容量为 256 MiB/4096 文件，磁盘 Profile 缓存为 32 MiB/512 文件。网络请求超时为 10 秒，最多两次尝试。取消在任务和读取边界检查，进行中的 TLS 调用可能持续到超时。游戏线程无需等待工作线程退出。

开发证据包括源码、依赖锁、官方检查、单元测试、Native 构建日志、游戏截图与差异清单。C 盘根为唯一正式源码，F 盘本轮专用目录为 `F:\Codex\Horizon-CSL\work\v0262`，从 `build-targets/stage.py` 向三套目标单向同步。
