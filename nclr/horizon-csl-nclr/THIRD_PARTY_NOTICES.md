# 第三方与分发说明

本项目按 Java CSL 官方稳定版 v15.1 的配置和算法移植，采用 GPL-3.0-only，随包提供完整许可证和对应源码。原版权归原作者及贡献者所有；具体来源和提交见 NOTICE。

Horizon 官方源码和 SDK 的 Cargo manifest 声明 LGPL-3.0-or-later。LGPLv3 与 GPLv3 可组合，但最终发行仍需附带所用组件的许可证、对应源码取得方式，并满足修改/重链接等适用义务。当前不以 MIT 或 Apache 名义重新许可 CSL 衍生代码。

Cargo 依赖包括 serde、serde_json、image、sha2、base64、uuid、ureq、native-tls、log 及传递依赖。精确版本与 registry 校验值以 Cargo.lock 为准。开发工具、Horizon SDK、WinLibs 和 Minecraft 游戏文件不是本项目自行编写的代码。

本次交付源码不包含 `.horizon/`、`target/`、Rust 工具链、WinLibs、Minecraft JAR、游戏素材、导出资源或测试缓存。Horizon 原生程序由官方启动器在玩家电脑生成，不重新分发 Horizon SDK 或游戏程序。

Windows 目标的 Cargo registry 依赖许可证元数据自动清单见 `docs/dependency-licenses.md`，列出 96 个包及版本、SPDX 表达式、源码仓库。当前无缺失 license 字段。完整审计还需核实许可证原文、各可选许可证的选取与每种目标平台的分发义务；本项目仍按开发快照处理，不能宣称已完成最终许可证/发行审计。
