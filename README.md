<div align="center">

# 🖼️ rustpaper

**A tiny, fast live-wallpaper engine written in Rust — plays your [Wallpaper Engine](https://www.wallpaperengine.io/) Steam Workshop wallpapers on the Windows desktop, no Wallpaper Engine required.**

[![Build](https://github.com/KCarnage1/rustpaper/actions/workflows/build.yml/badge.svg)](https://github.com/KCarnage1/rustpaper/actions/workflows/build.yml)
[![Download](https://img.shields.io/github/v/release/KCarnage1/rustpaper?label=download&logo=windows)](https://github.com/KCarnage1/rustpaper/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078D6?logo=windows)
![Made with Rust](https://img.shields.io/badge/made%20with-Rust-dea584?logo=rust)

</div>

---

rustpaper scans the wallpapers you've already subscribed to in **Wallpaper Engine's Steam Workshop**, then renders the animated ones straight onto your desktop — behind your icons — with a lightweight **system-tray menu** to switch between them. It's a single small `.exe`, no launcher, no account, no background bloat.

> It reuses the content you already own; it does **not** download wallpapers or replace Wallpaper Engine's editor.

## ✨ Features

- 🎬 **Plays Wallpaper Engine video wallpapers** (`.mp4` / `.webm`) — looped, muted, cover-fit
- 🌐 **Plays web wallpapers** (HTML/JS) via the built-in WebView2 engine
- 🔍 **Auto-detects** your Steam install and Workshop folder (reads the registry + `libraryfolders.vdf`)
- 🖱️ **System-tray menu** — switch wallpaper or quit with a right-click, no restart
- 🖥️ **Multi-monitor** — one wallpaper surface per display
- 🪶 **Tiny & native** — a few hundred KB of Rust, no Electron, no services
- 🧩 **Works with custom shells** — falls back to the Progman host if `WorkerW` is missing

## 📥 Download

Grab the latest prebuilt Windows binary from the **[Releases page](https://github.com/KCarnage1/rustpaper/releases/latest)** — download `rustpaper.exe` and run it. No toolchain needed.

> Needs the **WebView2 Runtime**, which ships with Windows 11 (and most Windows 10 installs). If a wallpaper renders black, [install the Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## 🚀 Usage

Just run **`rustpaper.exe`**. It sets a wallpaper and drops an icon in your system tray — **right-click it to switch wallpapers or quit.**

The CLI is there when you want it:

```powershell
rustpaper --list                 # show every wallpaper it detected
rustpaper --set 4                # start on item #4 from the list (or pass a Workshop id)
rustpaper --random               # start on a random supported wallpaper
rustpaper --dir "D:\SteamLibrary\steamapps\workshop\content\431960"   # manual folder override
rustpaper --help                 # all options
```

Leave it running to keep the wallpaper up; quit from the tray menu and your normal static wallpaper returns. To launch at login, drop a shortcut to `rustpaper.exe` into `shell:startup`.

### Supported wallpaper types

| Type | Supported | Notes |
|------|:---------:|-------|
| **Video** (`.mp4`, `.webm`) | ✅ | The common case — the vast majority of animated Workshop wallpapers |
| **Web** (HTML/JS) | ✅ | Rendered with WebView2 |
| **Scene** (`.pkg`) | ❌ | Wallpaper Engine's proprietary 2D/particle format — listed, but not rendered |
| **Application** (`.exe`) | ❌ | Skipped by design |

Unsupported items still appear in `--list` (flagged `x`) so you can see what you have.

## 🛠️ Build from source

Prerequisites: a stable **[Rust](https://rustup.rs) (MSVC)** toolchain on Windows.

```powershell
git clone https://github.com/KCarnage1/rustpaper
cd rustpaper
cargo build --release
# -> target\release\rustpaper.exe
```

CI builds the same binary on every push via [GitHub Actions](.github/workflows/build.yml).

## ⚙️ How it works

1. **Find the wallpapers.** Reads `SteamPath` from the registry, walks `libraryfolders.vdf` for extra Steam libraries, and locates `…/workshop/content/431960` (Wallpaper Engine's app id). Each item's `project.json` gives its title, type and main file.
2. **Create the desktop layer.** Sends the undocumented `0x052C` message to **Progman** so Windows spawns the **`WorkerW`** window that lives *behind* the desktop icons — the standard trick every live-wallpaper tool uses.
3. **Render.** Creates one borderless window per monitor, `SetParent`s it into `WorkerW` (or onto Progman as a fallback for custom shells), and fills it with a **WebView2** surface playing the video or web wallpaper.

```
Steam registry ─► workshop/content/431960/* ─► project.json ─► [video | web]
                                                                   │
            Progman ──0x052C──► WorkerW ◄──SetParent── borderless window ──► WebView2
```

## 🩹 Troubleshooting

| Symptom | Likely cause / fix |
|---------|--------------------|
| Black / blank wallpaper | WebView2 Runtime missing → install it. Or see the `note: WorkerW not found…` line in the console (custom-shell fallback in use). |
| Video shows player controls instead of filling the screen | Local-file access flag not applying — open an issue; the fix is a custom `wp://` protocol handler with range support. |
| Second monitor is offset | Monitor coordinates are passed relative to `WorkerW`; displays left/above the primary (negative origins) may need an offset. |
| Nothing detected | Pass the folder directly with `--dir "…\431960"`. |

## 🗺️ Roadmap

- [ ] Remember the last wallpaper and auto-apply on launch
- [ ] Static-preview fallback for scene / application wallpapers
- [ ] Pause-on-fullscreen and pause-on-battery rules
- [ ] Per-monitor wallpaper assignment
- [ ] Playback-speed and volume controls

## 🤝 Contributing

Issues and PRs welcome. The codebase is small and split into three files:

| File | Responsibility |
|------|----------------|
| `src/workshop.rs` | Steam detection + `project.json` parsing |
| `src/desktop.rs` | `WorkerW` discovery + window reparenting (Win32) |
| `src/main.rs` | CLI, tray menu, per-monitor windows, WebView2 rendering |

## 📄 License

[MIT](LICENSE) © KCarnage1

## 🙏 Credits & disclaimer

Built with [`tao`](https://github.com/tauri-apps/tao), [`wry`](https://github.com/tauri-apps/wry), and [`tray-icon`](https://github.com/tauri-apps/tray-icon).

Not affiliated with, endorsed by, or connected to **Wallpaper Engine** or Steam. "Wallpaper Engine" is a trademark of its respective owner. rustpaper only reads content you have already legitimately subscribed to.
