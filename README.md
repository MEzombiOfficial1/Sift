# Sift

A small memory monitor and working set cleaner for Windows 10 and 11 x64. Written in Rust.

[Install Sift](https://github.com/MEzombiOfficial1/Sift/releases/download/v1.1.0/Sift-1.1.0-x64.exe) · [Portable ZIP](https://github.com/MEzombiOfficial1/Sift/releases/latest/download/Sift-portable.zip)

![Sift showing physical memory, page file and system working set](assets/dashboard.png)

## Using Sift

The number in the tray is the percentage of RAM in use. Click it to show or hide Sift. Middle-click to request cleanup. Right-click for Settings, Task Manager and Exit.

The dashboard shows used and available RAM, usage across all paging files, and the current Windows file cache working set compared with its peak. Press F5 to refresh.

**Clean memory** asks Windows to trim accessible background processes in your session. Sift skips the foreground process, critical processes and itself. The arrow beside the button opens the region selector. System file cache, standby lists and modified pages require administrator access and a separate confirmation.

Windows uses spare memory for caching. Trimming can make an app pause while it reloads pages. Flushing modified pages may cause heavy disk activity. The result shows the change in available memory during cleanup, including activity from other programs. Results can be negative.

## Settings

- Automatic cleanup is off initially. Set a RAM threshold, an interval, or both. Automatic runs only trim app working sets. There is a five-minute cooldown. A threshold rearms after usage falls more than three percentage points below it.
- Choose a global Ctrl+Alt+letter shortcut, tray colors, alerts, refresh speed, theme and motion settings.
- Closing the window sends Sift to the tray by default. Choose File > Exit to quit.
- Preferences are in `%LOCALAPPDATA%\Sift\settings.json`. The last 20 cleanup results stay in memory until you quit.

Use `Sift.exe --tray` to start in the tray, `--settings` to open preferences or `--clean` to request cleanup with your current confirmation settings.

## Build

Use stable Rust for Windows x64. The GNU toolchain needs windres. Install NSIS 3 to package the installer.

```powershell
cargo test --release --locked
cargo build --release --locked
makensis setup.nsi
```

The executable is in `target/release/sift.exe`. The installer adds a Start menu shortcut for your account. Release binaries are unsigned.

The system working set counter and advanced list controls use native Windows interfaces that may change between OS builds. Sift reports unavailable counters or failed operations.

[MIT license](LICENSE) · [Dependency notices](THIRD_PARTY.txt) · [Fredoka One license](assets/OFL.txt)

## Updates

Automatic updates check GitHub after startup and every five minutes. Turn them off in Settings or use **Check now** for a manual check. The app verifies the download size and SHA-256 digest against GitHub release metadata. Choose **Restart To Update** to apply a new version immediately or exit normally to apply it on close.

Include the standalone `Sift.exe` alongside the installer in each stable GitHub release.
