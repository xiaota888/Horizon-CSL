# Horizon CSL 0.2.7.2 ProviderPlugins schema 1

沿用 `CustomSkinLoader/ProviderPlugins/example.json`，由用户在 loadlist 或 ExtraList 加入明确来源。

```json
{"schema":1,"name":"Example","priority":350,"requestPath":"profiles/{USERNAME}.json","textures":{"skin":"/result/skin","cape":"/result/cape","elytra":"/result/elytra"}}
```

```json
{"name":"Example","type":"provider:example","root":"https://example.org/"}
```

API Root 需要 HTTP(S)、有效主机和尾部斜杠。凭据、查询和片段按端点错误报告。请求路径必须包含玩家名，限制相对模板与长度。默认优先级由 loadlist 顺序决定，ExtraList 同源重复保留一次。注册仍以描述符 ID 为键，不会覆盖原版默认顺序。格式不符时按来源失败，不影响另一来源允许的纹理。Core 继续处理请求、校验、PNG 与缓存。

回归包括空/缺失字段、无效 JSON Pointer、越界模板、异常父字段类型、非法 URL、重复 ExtraList、描述符修改与卸载、非法纹理 URL 后续来源、截断图片以及双端正常 Cape/Elytra 渲染。该接口为声明式 Provider 配置。动态 Rust 二进制和 Java JAR/ZIP 仍缺运行接口。