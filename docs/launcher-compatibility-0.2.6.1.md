# 启动器和平台兼容性 0.2.6.1

| 目标 | SDK、ABI、工具链 | 编译与 Native 链接 | 加载与功能 |
| --- | --- | --- | --- |
| Horizon Windows GNU | 官方 f1bb66f、API 0.2、包格式 6、固定 mixins `e59da9094f0c2fdda6c627fe9eff22dec6a906f0`、Rust 1.99.1 | 官方 Native 成功，`native-f1bb66f-153473666a28` | CSL0261 实际客户端渲染。详见测试报告 |
| Horizon Linux GNU | 相同官方 SDK、Rust 1.99.1、Linux `cc` 与 OpenSSL | Linux Cargo 库及签名协议探针已链接，官方 Linux Native 实例结果在测试报告单列 | Linux 游戏内加载与渲染待验 |
| Horizon macOS | `native-tls` 在 macOS 使用 Security 框架，CSL 未直接调用 Win32 渲染 API | 当前 Windows/WSL 工作区没有 macOS SDK、链接器与目标实机，未交叉构建 | 待验 |
| NCLR Native | 用户提供 SDK 中有 `cargo-horizon-mod/template/native`。SDK 对应的 iOS 客户端入口启用 WASM Loader，Native Mixin 及客户端加载契约仍待验证 | 独立 staging，未链接 | 待验 |
| NCLR WASM | NCLR `b6a0203699ba72f8a30815b5a66061b86200af51`、Horizon `69ab572dbd1bf2f2924a424f791014e09d9d0b50`、ABI 1、MSVC Rust 1.99.1、锁定官方 std | 本轮 `check-sdk.ps1` 再次通过。独立链接探针报告 `link.exe` 缺失，尚无 `verify_mod.py` 或 `cargo-horizon-mod check` 的 CSL 成品结果 | 缺受控 HTTPS、完整远程签名 roster 和内置玩家纹理绑定 Host 能力，未验证实际加载 |
| 其他 Horizon 启动器 | 各自的官方 SDK、ABI 与纹理注册接口待确认 | 待验证 | 待验证 |

Windows/NCLR 构建分别使用 `F:\Codex\Horizon-CSL\work\v0261\targets` 内各自的配置和 SDK。WSL 官方启动器需要 Linux 原生文件系统，由 F 盘 staging 单向生成私有 Linux 工作副本及运行目录。正式源码保存在 C 盘。 [0.2.6 历史记录](launcher-compatibility-0.2.6.md) · [本轮测试报告](test-report-0.2.6.1.md)
