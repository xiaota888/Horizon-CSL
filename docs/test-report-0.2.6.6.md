# Horizon CSL 0.2.6.6 候选验收

已在修改前校验 0.2.6.5 源码 ZIP 的 124 个条目与 C 盘权威源码一致。源码包 SHA-256 为 1b28667fa6316c1e98be88b8fc3ddb0408d53a26c8869e2aa4a9c2b852e759ee，HMOD 为 f7abbcff92f7850ff93868df3c894e32e39dc3a026c7c5dfe546187fbe1fe2d0。旧 Windows 与 Linux 构建标识分别核对为 native-f1bb66f-1b497a5fffef、native-f1bb66f-89d6fe98096e。

| 验收 | 实际结果 |
|---|---|
| cargo test --lib --locked --offline -- --test-threads=1 | 96 通过、0 失败、0 忽略，7.28 秒 |
| cargo test --workspace --locked --offline | 96 通过、0 失败、0 忽略，1.55 秒。包含同一套库测试；另有 0 项 doctest |
| Python 工作区工具 | 16 通过、0 失败、0 跳过 |
| ProfileCache 固定测试 | 修复前 95/100，通过插桩复现墙钟回拨；最终 100/100，最长 0.96328 秒，0 超时 |
| 几何及内存 | 十种单面遮罩；72 个真实模型面、216 次模型/遮罩组合；1、2、12、24、25、32 玩家键的 CPU 压力进程全部完成 |
| 网络及身份 | 本地 HTTP 回归包括 200/304、checkPNG、无效 HTML、旧缓存与慢响应。两份归档公网签名样本通过 RSA/SHA-1，四个修改样本被拒，通过 f1bb66f 编解码演练加入、移除、重连、维度和登录清理。公网 OptiFine 本次真实返回 64×32 披风 |
| 官方工具 | cargo horizon-mod check 的 host、wasm 检查与 cargo horizon-mod build 成功。Windows、Linux 官方 Native Build 成功，库文件校验见平台报告 |
| Windows 实机 | 24 组空手图形组合，加左右惯用手持钻石镐/盾、主手空持副手盾、第三人称披风；最终三个游戏进程退出 0 |
| Linux 实机 | WSLg 可用，官方 play 退出 1，缺此 Linux 启动器的正版登录。未进入游戏 |
| 完整性 | 对三套 stage、SDK 树、基线与历史文件分别核验；逐条 HMOD/ZIP 比对以及独立校验记录在 verification/ |

### 修改范围

- src/profile/resolver.rs 修正进程内玩家 Profile TTL 并增加确定性测试。src/network.rs 保留 compat.5 合法 HTTP 缓存读取路径。
- src/test_suite/http_fixture.rs、mod.rs、network_tests.rs、resolver_tests.rs、security_tests.rs 统一有期限的本地请求服务、重试计数及失败清理。
- src/horizon/skin_geometry.rs 与 src/mixins/hd_geometry.rs 让玩家模型拥有几何资源，缓存弱引用复用活跃网格。src/horizon/hd_face_tests.rs 新增真实两种模型的左右袖 UV 测试。build-targets/geometry_stress.rs 提供可复现的整模型负载；顶面和侧壁算法沿用已验证的版本。
- Cargo.toml、Cargo.lock、horizon-mod.toml 与两份 README 同步版本，本轮没有新依赖。完整改动与新增测试在 review-pack 的可应用补丁中。

测试夹具第一个修订版已消除无限等待，但尚有 5 次断言失败，证据保留于 verification。Linux 初次调用缺运行库和 Windows 自动采图脚本第一次读取活动日志遇到共享冲突，均修正实际运行路径并重新执行。公开签名样本、本地协议测试、真实 HTTPS 与真实 Windows 图形各自独立。本轮没有在公网服进行第二账号验证、全平台游戏验收或 32 人 GPU 压力验收。
