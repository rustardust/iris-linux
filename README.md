<div align="center">

# Iris (Linux fork)

**A fast photo, video and audio player built on mpv.**

**English** · [简体中文](README.zh-CN.md)

</div>

Iris is a media player built on [libmpv](https://mpv.io) with a Rust UI written using [GPUI](https://www.gpui.rs). Decoding and colour management stay in a native video layer.

This repository is a **Linux fork** of Iris, developed and tested on **Fedora 45 / Wayland (Mango, wlroots) / Intel Iris Xe**. It keeps local playback and browsing only: the upstream plugin system, auto-updater and macOS / Windows integrations have been removed.

> **Status: in development (based on upstream v0.0.24).** Playback, photo viewing, sidebar, presets, themes and keyboard shortcuts work on the Linux test machine; long-running stability has not been fully validated yet.

## Features

- **Video / audio playback**: libmpv hardware decoding (VA-API, software fallback), precise and coarse seeking, frame stepping, A-B loop, chapters and time markers, playback speed, volume, subtitle and track selection, audio EQ, HDR / colour-space info, screenshots, and sleep prevention.
- **Photo viewing**: embedded ICC wide gamut, EXIF, HEIC orientation, cursor-anchored zoom, panning, 1:1, slideshow and a thumbnail strip.
- **Local library**: folder browsing, sorting and filtering, favourites, recent items, resume positions, a persistent play queue, `.m3u/.m3u8` import/export, and location bookmarks.
- **Interface**: resizable three-view sidebar (Catalog / Sources / Queue), declarative toolbar layout, Theme v2 themes, bilingual UI, workspace presets, recordable shortcuts, command palette and Chinese / pinyin search.
- **Local time markers**: markers, ratings and colour labels are written directly to the local annotation store.

## Removed from upstream

- **Wasm plugin system**: `iris-plugin-host`, `iris-plugin-sdk`, official plug-ins (WebDAV / composition guides), the plugin registry, install / consent / diagnostics UI and example plugins.
- **Auto-updater**: `iris-updater` and the signed-manifest update flow.
- **macOS / Windows specifics**: VideoToolbox / D3D11VA, system media controls, single-instance IPC, registry and installer code, and platform media-fixture scripts.
- **CI, release and compliance tooling**: `scripts/release/`, Windows installer and signing scripts, and plugin test / packaging scripts.

A few inert plugin-shaped types remain as empty shims so the window shell keeps its structure; they load no code and make no network requests.

## Building

Requires Rust (version pinned by `rust-toolchain.toml`) and the libmpv development files. On Fedora:

```bash
sudo dnf install rust cargo mpv-libs-devel pkg-config gcc
cargo build --release
```

Run it:

```bash
./target/release/iris
./target/release/iris /path/to/media        # open a file or folder
./target/release/iris -- --clip.mp4         # paths starting with -
```

`iris --help` shows usage; `iris --version` prints the version. Set `http_proxy` / `https_proxy` if the initial dependency download is slow.

Checks:

```bash
cargo fmt --all -- --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

## Data and config

On Linux everything lives in `$XDG_CONFIG_HOME/iris/` (default `~/.config/iris/`). `IRIS_SETTINGS` overrides the `settings.conf` path.

| File / directory | Contents |
|---|---|
| `settings.conf` | Preferences and the active preset (fail-closed protection) |
| `presets.json` | Custom workspace presets |
| `layout.json` | Toolbar and shell layout overrides |
| `keymap.json` | Shortcut scheme and custom bindings |
| `locations.json` | Location bookmarks |
| `queue.json` | Persistent play queue |
| `annotations.json` | Time markers, ratings and colour labels |
| `records.tsv` / `recent.tsv` | Favourites, resume positions and recent items |

Local and network media are always opened read-only.

## Project layout

```text
crates/
├── iris/        GPUI desktop app: UI, EGL/GL video compositing, Linux integration
├── iris-app/    Headless application orchestration (no GPUI)
├── iris-core/   Headless core: player state machine, catalog and queue, presets, keymap, photos, logging
├── iris-base/   Runtime and network base: managed threads, HTTP(S), DNS, loopback server
├── iris-mpv/    Hand-written libmpv FFI
└── iris-api/    Headless protocol types (serde only)
```

Dependencies point one way: `iris` → `iris-app` → `iris-core` → `iris-base` / `iris-mpv`; `iris-api` depends only on `serde`. Only `iris` uses GPUI.

The Linux video path composites mpv frames through EGL/GL off-screen rendering; see `crates/iris/src/video/linux.rs`.

## License

The Iris application is dual-licensed under either of the following, at your option:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

Distributed builds must also comply with the licenses of libmpv / FFmpeg and other dependencies.
