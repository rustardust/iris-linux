# Iris（Linux 分支）

[English](README.md) · **简体中文**

Iris 是一个以 [mpv](https://mpv.io) 为播放核心的照片 / 视频 / 音频播放器，界面使用 Rust 与 [GPUI](https://www.gpui.rs) 编写，解码与色彩管线由原生视频渲染层独占。

本仓库是 Iris 的 **Linux 适配分支**，当前在 **Fedora 45 / Wayland（Mango，wlroots 系）/ Intel Iris Xe** 上开发和验证。它只保留本地媒体播放与浏览，不再包含上游的插件系统、自动更新器和 macOS / Windows 专属功能。

> **状态：开发中（基于上游 v0.0.24）。** 主要播放、照片浏览、侧栏、预设、主题与快捷键流程已在 Linux 实机跑通；尚未经过完整的长期稳定性测试。

## 保留的功能

- **视频 / 音频播放**：libmpv 硬解（VA-API / 软解回退）、精确与大步跳转、逐帧步进、A-B 循环、章节与时间标记、倍速、音量、字幕与音轨切换、AUDIO EQ、HDR / 色域信息、截图、播放期防休眠。
- **照片浏览**：内嵌 ICC 广色域、EXIF、HEIC 方向、光标锚定缩放、拖拽、1:1、幻灯片、缩略图条。
- **本地媒体库**：目录浏览、排序与过滤、收藏、最近记录、续播记忆、持久化播放队列、`.m3u/.m3u8` 导入导出、位置书签。
- **界面**：可调整的三视图侧栏（目录 / 数据源 / 队列）、声明式工具栏布局、Theme v2 主题、双语界面、工作区预设、可录制快捷键、命令面板、中文 / 拼音搜索。
- **本地时间标记**：标记、评分与颜色标签直接写入本地 annotation 存储。

## 已删除的上游内容

- **Wasm 插件系统**：`iris-plugin-host`、`iris-plugin-sdk`、官方插件（WebDAV / 构图辅助线）、插件目录、安装 / 授权 / 诊断 UI 与示例插件。
- **自动更新器**：`iris-updater` 与签名清单校验流程。
- **macOS / Windows 专属**：VideoToolbox / D3D11VA、系统媒体控件、单实例 IPC、注册表与安装器、平台测试素材脚本。
- **CI、发布与合规工具**：`scripts/release/`、Windows 安装器与签名脚本、插件测试与打包脚本。

代码中仍保留少量惰性的插件相关类型（空实现），以便窗口壳层结构保持稳定；它们不加载任何代码，也不访问网络。

## 构建

需要 Rust（`rust-toolchain.toml` 指定版本）与 libmpv 开发文件。Fedora：

```bash
sudo dnf install rust cargo mpv-libs-devel pkg-config gcc
cargo build --release
```

启动：

```bash
./target/release/iris
./target/release/iris /path/to/media        # 打开文件或文件夹
./target/release/iris -- --clip.mp4         # 以 - 开头的路径
```

`iris --help` 显示用法，`iris --version` 显示版本。首次拉取依赖若网络较慢，可设置 `http_proxy` / `https_proxy`。

一键格式检查与测试：

```bash
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

## 配置与个人数据

Linux 下所有数据保存在 `$XDG_CONFIG_HOME/iris/`（默认 `~/.config/iris/`），可用 `IRIS_SETTINGS` 覆盖 `settings.conf` 的位置：

| 文件 / 目录 | 内容 |
|---|---|
| `settings.conf` | 个人偏好与当前激活预设（Fail-Closed 保护） |
| `presets.json` | 自定义工作区预设 |
| `layout.json` | 工具栏与壳层布局覆盖 |
| `keymap.json` | 快捷键方案与自定义映射 |
| `locations.json` | 常驻位置书签 |
| `queue.json` | 持久化播放队列 |
| `annotations.json` | 时间标记、评分与颜色标签 |
| `records.tsv` / `recent.tsv` | 收藏、续播进度与最近打开记录 |

本地与网络媒体始终只读。

## 代码结构

```text
crates/
├── iris/        GPUI 桌面应用：界面、EGL/GL 视频合成、Linux 平台集成
├── iris-app/    无头应用编排层（不依赖 GPUI）
├── iris-core/   无头内核：播放器状态机、目录与队列、预设、键位、照片与色彩、日志
├── iris-base/   并发与网络底座：受管线程、HTTP(S)、DNS、本地回环服务
├── iris-mpv/    手写 libmpv FFI
└── iris-api/    无头协议类型（仅依赖 serde）
```

依赖方向单向：`iris` → `iris-app` → `iris-core` → `iris-base` / `iris-mpv`；`iris-api` 仅依赖 `serde`。只有 `iris` 使用 GPUI。

Linux 视频路径通过 EGL/GL 离屏渲染把 mpv 帧交给 GPUI，代码位于 `crates/iris/src/video/linux.rs`。

## 许可

主程序按 [MIT](LICENSE-MIT) 或 [Apache-2.0](LICENSE-APACHE) 双重许可，由使用者任选。分发时请遵守 libmpv / FFmpeg 等依赖的许可条款。
