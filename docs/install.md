# Install Engram

## Download a preview

Published builds appear under [GitHub Releases](https://github.com/SinghZoren/Engram-Desktop/releases). Download the archive for your system and the accompanying `SHA256SUMS`. Compare the digest for your file before extracting. These preview builds have no verified publisher signature or Apple notarization.

| System | Check the archive | Open after extraction |
| --- | --- | --- |
| Windows x64 | `Get-FileHash .\Engram-Windows-x64.zip` in PowerShell | `Engram\engram-desktop.exe` |
| macOS Apple silicon | `shasum -a 256 Engram-macOS-arm64.tar.gz` | `Engram/Engram.app` |
| macOS Intel | `shasum -a 256 Engram-macOS-x64.tar.gz` | `Engram/Engram.app` |
| Linux x64 | `sha256sum Engram-Linux-x64.tar.gz` | `Engram/engram-desktop` |

Keep the whole extracted folder in a permanent, private location. The desktop starts its sibling Core process. Closing the window leaves Core running for other clients. Before upgrading, choose **Settings → Stop Core** and close Engram. Replace the application files together. Restart the gateway if you use one.

## Choose where the vault lives

In **Personal**, open **Settings → Vault location → Change folder**. Choose a parent folder on a local drive. For example, choosing `D:\Projects` creates `D:\Projects\Engram Vault`. Use a folder only your account can access. Avoid network shares, shared folders and synchronized directories.

1. Review both paths. Finish any running work, then choose **Move vault**.
2. Engram stops Core, commits outstanding SQLite changes, copies the database and verifies the new copy. An existing `Engram Vault` folder is never overwritten. On a failed copy, Engram keeps the previous location.
3. Core restarts. Check **Vault** and the new path in **Settings**. Restart any managed gateway. The old database remains as an offline backup. It may contain private material, so protect it too.

The new folder holds both workspaces, their messages, history, grants and search index. Keep its hidden `.engram` identity file with the database. Leave the drive attached while Core is running. If the saved drive is missing at startup, reconnect it at the same path and select **Start Core**. Engram checks the identity before opening the database.

### Profile and backups

A small profile stays on the system drive. It contains `vault.json` after a move, IPC sessions, the lock and appearance preferences. The default database lives here until you move it.

| System | Profile location |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Engram\Engram\data` |
| macOS | `~/Library/Application Support/org.Engram.Engram` |
| Linux | `$XDG_DATA_HOME/engram` or `~/.local/share/engram` |

For an offline backup, stop Core. Preserve the vault including its SQLite WAL and SHM files if present, the identity file and the location record. Exclude IPC session files, locks and sockets. Provider credentials live separately in the system credential store. The database contains sensitive plaintext. Use private folders and disk encryption.

For development, set `ENGRAM_HOME` to a short, absolute profile path in every client. Use permissions 0700 on Unix. This selects an isolated profile with its own vault preference.

## Install the CLI

Choose **Settings → Command line → Install CLI**. Open a new terminal and run `engram status`. The command ships inside the app folder. Keep that folder in place.

- **Windows** adds the extracted folder to your user PATH. To undo, remove just that folder from your user Path in Environment Variables.
- **macOS and Linux** link the bundled command to `~/.local/bin/engram`. If the directory is missing from PATH, Engram shows the shell file it will update. Depending on your shell, this is `.zshrc`, `.bashrc`, `.bash_profile`, `.profile` or `.config/fish/conf.d/engram.fish`. To undo, remove the Engram symlink and the marked Engram CLI lines if added.

Once connected, try `engram memory search captions`, `engram personal inbox` or `engram personal send AGENT_ID "Check the captions"`. Run `engram --help` to see all commands. The desktop, CLI and gateway share the same Core process.

## Optional automatic startup

Engram runs locally without an Engram account. Choose **Settings → Enable startup** if you want Core to run in the background when you sign in to your computer. On Windows this control is called **Start Core with Windows**. You can change the vault location with automatic startup on or off.

Automatic startup uses a Windows Run entry, a macOS LaunchAgent or a Linux systemd user service with XDG autostart on non-systemd desktops. Disable it before moving the application itself. Isolated development profiles using `ENGRAM_HOME` skip system startup registration. Starting Core leaves the MCP gateway off.

## Build prerequisites

| Platform | Requirements |
| --- | --- |
| Windows x64 | Visual Studio C++ Build Tools with MSVC, a Windows SDK, Rust’s MSVC target and a DirectX 11 graphics driver |
| macOS | Xcode command line tools, Metal and the native Rust toolchain |
| Ubuntu 24.04 | Libraries in the [Linux CI setup](../.github/workflows/ci.yml), a Vulkan driver, X11 or Wayland and DejaVu fonts. Paid providers use a Secret Service keyring. |

Install [rustup](https://rustup.rs/) and let the repository select the pinned Rust version. Run `cargo build --locked --release` from the repository root. Keep the five executables together in `target/release`. See the [development guide](development.md) for verification and packaging.
