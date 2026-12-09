# Iris Agent 开发准则

本文件是本仓库（Iris 的 Linux 分支）的 AI Agent 约束入口。上游的 macOS / Windows 平台、插件系统与自动更新器已被移除，请勿重新引入。

## 1. 防过度重构与防过度抽象

除非用户明确要求，不要发起独立的“纯架构美化”重构。重构应严格按 Just-in-Time（按需触发）原则，仅在修复真实缺陷或落地具体功能撞到结构墙时就地小步进行。

1. **不为假想的未来抽象**
   - 禁止为假想的未来扩展新增 Trait；接口按实际成本审查。
   - 只有一个下游 crate 消费时，不要提前上提公共库或拆分新 crate。
   - 宁可保留两处清晰的小重复，也不要提前发明一层脆弱抽象。
2. **优先做减法**：高价值重构的标志是概念更少、状态同步点更少、净代码行下降。
3. **性能优化先测量**：没有 profiler 热点或真实卡顿复现前，维持简单直观的同步 / 单根模型。
4. **先验收再叠加**：高风险用户流程未验收前，不要继续往上堆改动。

## 2. 架构与安全红线

- **单向依赖**：`iris` → `iris-app` → `iris-core` → `iris-base` / `iris-mpv`；`iris-api` 常规依赖仅限 `serde`。`iris-app` 全目标传递依赖零 `gpui`。严禁用 `#[allow(clippy::disallowed_*)]` 绕过 `clippy.toml`。
- **仅 Linux**：不要新增或恢复 macOS / Windows 专属代码、插件运行时、自动更新器。保留的插件类型是惰性空实现，不得接入运行时能力。
- **受管线程与取消传播**：生产代码禁止直接 `std::thread::spawn`，应经 `iris_base::rt::{spawn_thread, spawn_thread_named}` 按 `ThreadRole` 登记。
- **外部输入零注入 & 统一脱敏**：外源输入、URL 绝不拼接为 mpv 命令字符串；日志必须走 `iris-core::logging` 的单一脱敏路径。
- **持久化 Fail-Closed**：配置 / 记录读盘或解析失败时必须阻断后续覆盖写回，保留磁盘原件，严禁静默回退并覆盖用户数据；文本 / TSV 写回保留未知键。
- **视频核心勿动**：EGL/GL 离屏渲染位于 `crates/iris/src/video/linux.rs`，修改前先在 Wayland 实机验证。
- **实事求是验证**：不在未编译或未实测的平台上宣称“已验证”。

## 3. 提交前最小验证清单

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

本机为 Fedora 45 / Wayland（Mango）。构建需要 `mpv-libs-devel`；首次拉依赖网络慢时可设置 `http_proxy=http://127.0.0.1:7897 https_proxy=http://127.0.0.1:7897`。
