# Horizon CSL 0.2.6.10 修改说明

- `src/profile/resolver.rs` 将预检、纹理下载和渲染准备接入来源选择。逐槽记录成功、权威缺失以及失败；已成功的资源参与原优先级停止条件。来源层错误继续保护未知槽。
- `src/profile/textures.rs`、`src/profile/work.rs` 让 Resolver Fork 共享进行中任务及有界的解码结果；区分 URL、UA、信任用途、三种槽、缓存模式及透明设置。Leader 完成与异常退出都释放键，等待者可取消。
- `src/network.rs` 校验缓存正文，再决定是否发送条件请求。新增纹理正文只有解码成功后才入 HTTP 缓存；旧通用缓存继续服务其原协议，纹理下载查询增加实际 Provider 域名作用域。
- `src/profile/providers.rs` 添加有界远程 Provider 工作者窗口。Java v15.1 的选择结果取决于配置顺序，Rust 保持该顺序并在满足停止条件时停止收集。
- `src/config/mod.rs` 在数据目录内初始化本地来源所需路径，正常启动会记录不可用的单个目录。重载和导入在路径错误时保留上一份有效配置；实现有 Java Gson 对照的标量规则。
- `src/horizon/runtime.rs` 继续使用已有皮肤、披风、Elytra、头颅、Tab、内联头像和旁观者生命周期，渲染线程消费已经校验的像素。
- 测试及证据见本版验收报告。公开安全服、Linux 硬件 GPU、NCLR Native/WASM 加载以及 macOS 仍是待验项。
