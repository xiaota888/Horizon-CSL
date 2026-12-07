# 变更记录

## 0.3.0 开发中

从 0.2.9 Preview.2 建立开发基线。

## 0.2.9 Preview.2

独立 Java Worker 夹具及声明式迁移、本地 Java ProfileCache 导出、配置 BOM 兼容、静态披风尺寸与翼合成修复。 [完整发布说明](PREVIEW_RELEASE_NOTES.md)

## 0.2.9 Preview.1

- 中文 README 作为主文档，英文 README 同步版本、功能、环境、配置和构建验证。贡献指南及发布说明使用相同的反馈入口。 [中文 README](README.md) · [English README](README.en.md) · [反馈与联系](CONTRIBUTING.md#反馈与联系--feedback-and-contact)
- 高清纹理像素预算改用固定 Rust 工具链中对应的 `AtomicUsize::try_update`，保留比较更新顺序、预算计算和释放行为。

### 从已验收 0.2.9 基线继承

HTTP 缓存升级连续性、gzip、静态披风与动画识别、单空格 Authlib 头颅，以及 96×48 和 160×80 静态披风已由既有阶段实现。Windows 和 Linux 的历史实机范围、官方发送端限制及本轮复验结果见 [已知限制](KNOWN_ISSUES.md) 和 [测试报告](docs/test-report.md)。

## 0.2.8 FINAL FROZEN

历史交付。来源验证、URL 身份、旧缓存回源、描述符撤销和披风回退等安全边界保留。
