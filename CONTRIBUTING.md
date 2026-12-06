# 贡献指南

## 反馈与联系 / Feedback and contact

- **反馈邮箱 / Feedback email** [522220599@qq.com](mailto:522220599@qq.com)
- **QQ** 522220599

欢迎反馈 Bug、提出功能建议，以及交流兼容性、皮肤站接入、使用帮助和其他项目相关问题。请附上版本、Horizon 构建、系统和渲染环境、复现步骤及相关日志。提交日志前请去掉账号凭据和私人服务器信息。

Use the same contacts for bug reports, feature suggestions, compatibility, skin-server integration, help using the mod, and other project-related discussions. Include version and build details, reproduction steps, and relevant log excerpts with private information removed.

## 开发变更

- 以已验收版本为基线，在独立工作区使用随附的 Cargo.lock 和固定 SDK。 [构建说明](BUILD.md)
- 保留原有默认 Provider、用户配置和逐槽安全校验。修改兼容行为时，列出原版对照、影响范围和复现条件。
- 记录执行的测试、失败和环境限制。使用测试夹具验证协议契约，并单独记录真实环境验收。
