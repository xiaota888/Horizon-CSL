# Horizon CSL 0.2.7.1 Provider 原生扩展接口

## SDK 和执行方式

Java v15.1 的 `PluginLoader.loadPlugins` 用 URLClassLoader 与 ServiceLoader 执行第三方 Java 代码。Horizon f1bb66f 的 `docs/modding/src/concepts/dependencies.md` 支持构建时依赖及受信任的 Native 库共享，Native 代码以用户权限运行。对任意二进制无法保证账号与网络隔离。本版采用 **可安装的声明式 Provider 接口 schema 1**，由现有 Rust Native Core 注册并运行。支持 GET 与 JSON 字段提取，没有 Java、Rust DLL、脚本或 WASM 扩展执行器。

## 安装与停用

在实例的 `CustomSkinLoader/ProviderPlugins/example.json` 放入描述符：

```json
{
  "schema": 1,
  "name": "Example Provider",
  "priority": 350,
  "requestPath": "profiles/{USERNAME}.json",
  "textures": {"skin": "/profile/skin", "cape": "/profile/cape", "elytra": "/profile/elytra"},
  "model": "/profile/model"
}
```

在现有 `loadlist` 或 `ExtraList` 放入用户授权的来源：

```json
{"name":"Example","type":"provider:example","root":"https://example.org/"}
```

ID 由小写 ASCII 字母、数字和连字符组成。根地址由用户配置，必须以 / 结尾且没有查询参数。相对请求模板必须含 `{USERNAME}`。纹理槽和可选模型使用 RFC 6901 JSON Pointer；纹理槽用完整 HTTP(S) URL。声明的槽决定允许解析的类型。 `priority` 为描述符元数据，有效范围 -1000 至 1000。实际优先级由 `loadlist` 顺序决定，ExtraList 沿用原导入顺序。禁用来源使用 `enabled:false`，也可移除来源及描述符。配置热重载或下一次 Profile 解析按新设置生效；只有描述符缺失时按来源失败处理，游戏可以暂时保留旧可用纹理。

Core 不将账号凭据、用户 Token、服务器属性值或签名给扩展。模板只接收当前玩家名。Core 继续执行已有 TLS、DNS/IP、重定向、主机、URL、下载和 PNG 检查。资料的缓存键包含描述符摘要，改动后重新解释缓存的原始 JSON，旧解析结果不会覆盖新配置。模板、描述符、请求和解码沿用可核验的尺寸与预算。

## 验证与范围

`src/profile/extensions.rs` 注册和解析，`resolver.rs` 调度与合并，`config/mod.rs` 支持 ExtraList 规范。单元/回环测试覆盖读入、健康槽与坏图并存、拒绝内联、删除后来源回退和现有 11 项顺序。Windows 和 Linux 实机均在 `provider-plugin` 场景通过该接口请求 Cape/Elytra，坏 Skin 取后续来源。该接口已实际可用。动态二进制、任意协议、自定义 POST 和签名属性输入超出 schema 1 范围。