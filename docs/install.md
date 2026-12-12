# Installation and background operation

## Portable build

Extract all five executables into one user-owned directory. On Windows run **engram-desktop.exe**. On Unix run **engram-desktop** from the build folder. The desktop connects to an existing Core or starts its sibling daemon when needed. A version mismatch or missing binary should be diagnosed by running the daemon directly in a terminal.

No system service is required. Closing a window leaves Core running. **Settings → Stop Core** or `engram daemon stop` stops it for all clients using that data directory. Stop Core before replacing binaries. If an invocation is interrupted, review the provider's account history before retrying.

## Build prerequisites

| Platform | Desktop prerequisites |
| --- | --- |
| Windows x64 | Visual Studio C++ Build Tools with MSVC and a Windows SDK, Rust’s MSVC target and a DirectX 11 graphics driver |
| macOS | Xcode command line tools, Metal and the native Rust toolchain. Intel builds can be cross-compiled with the x86_64-apple-darwin target. |
| Ubuntu 24.04 | Install the packages in the [Linux CI setup](../.github/workflows/ci.yml), plus a working Vulkan driver, X11 or Wayland, and DejaVu fonts. Unlock a Secret Service keyring for paid providers. |

Install [rustup](https://rustup.rs/) and let the repository select Rust 1.100.1. Run `cargo build --locked --release` from the repository root. [GPUI](https://gpui.rs/) renders the desktop directly. The default build requires neither Node nor a WebView.

## Storage

The daemon resolves the per-user local data directory with `ProjectDirs::from("org","Engram","Engram")`. Typical paths are `%LOCALAPPDATA%\Engram\Engram\data`, `~/Library/Application Support/org.Engram.Engram` and `$XDG_DATA_HOME/engram` (usually `~/.local/share/engram`). Override with an absolute, short, private `ENGRAM_HOME` directory for isolated development. Set it identically for every client. On Unix use mode 0700. On Windows restrict access to your user profile. Only use a local disk.

Use **Stop Core** before offline backups. Copy the database together with any WAL and SHM companions. Exclude session files, locks and sockets. These files contain sensitive user data. API credentials live separately in the system credential store and are shared by profiles for the same OS user.

## Optional launch at login

**Settings → Enable startup** is an explicit user action for the standard directory. It targets the current daemon executable. Disable it before moving a build. The option does not opt into MCP. It uses a per-user Windows Run entry, a macOS LaunchAgent, or a Linux systemd user service with XDG autostart on non-systemd desktops. If your desktop cannot handle autostart, launch `engram-daemon` manually. The setting is unavailable with custom data paths. No login registration is performed during build or tests.

The Windows x64 release was launched locally. Automated builds cover the remaining desktop targets in CI configuration. Native installers, code signing and notarization are pending.
