# Horizon CSL 0.3.0 开发版 测试范围

0.3.0 的回归基线来自 0.2.9 Preview.2。Preview.2 的 Windows 和 Linux 分别运行 Rust lib、Workspace（同一组 219 项）和 16 项 Python 工具测试。单独验证原版 Java ProfileCache、可信 Java SPI 夹具及 Java/Rust 披风像素。构建使用固定 Horizon f1bb66f、Minecraft Java 26.3 和 Rust 1.99.1，包含 SDK、HMOD 和官方 Launcher Native 构建检查。游戏内 GPU 验收延期。 [已知限制](../KNOWN_ISSUES.md) · [历史验收记录](test-report-historical.md)