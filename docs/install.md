# Install Engram

## Update a packaged app

Open **Settings → Update from GitHub**. Finish running jobs first. One click checks the [published releases](https://github.com/SinghZoren/Engram-Desktop/releases), including previews, and installs the highest newer version for your system. Drafts and older versions are skipped. The app only contacts GitHub for updates when you click.

Leave the window open while Engram verifies the download. Engram stops Core and the managed gateway, replaces the application files and reopens. If the gateway does not start automatically, open **More → Connections** and start it. Your profile, keys and vault stay in place. Keep backups before upgrading a vault.

Use a writable application folder. On macOS the complete bundle should be named `Engram.app`. The previous program files remain in the hidden `.engram-update-…/previous` folder alongside the installation. A replacement failure attempts to restore those files. Keep the previous vault backup separately in case a database migration changes compatibility. Builds run directly from Cargo use the source workflow.

## Download a preview

Published builds appear under [GitHub Releases](https://github.com/SinghZoren/Engram-Desktop/releases). Download the archive for your system and the accompanying `SHA256SUMS`. Compare the digest for your file before extracting. These preview builds have no verified publisher signature or Apple notarization.

| System | Check the archive | Open after extraction |
| --- | --- | --- |
| Windows x64 | `Get-FileHash .\Engram-Windows-x64.zip` in PowerShell | `Engram\engram-desktop.exe` |
| macOS Apple silicon | `shasum -a 256 Engram-macOS-arm64.tar.gz` | `Engram/Engram.app` |
| macOS Intel | `shasum -a 256 Engram-macOS-x64.tar.gz` | `Engram/Engram.app` |
| Linux x64 | `sha256sum Engram-Linux-x64.tar.gz` | `Engram/engram-desktop` |

Keep the whole extracted folder in a permanent, private location. The desktop starts its sibling Core process. Closing the window leaves Core and the [tray icon](#optional-automatic-startup) running by default. Before upgrading, choose **Quit Engram and stop Core** in the tray or **Settings → Stop Core**. Replace the application files together. Restart the gateway if you use one. **Connections → Save settings** remembers your port and public origin locally in `gateway-settings.json`. The file stays in your Engram profile when you move the vault. It contains no credentials.

## On a Mac or in a macOS virtual machine

Run `uname -m` in Terminal inside the guest. For `x86_64`, download **macOS x64**. For `arm64`, download **macOS arm64**. Extract the archive and open **Engram.app**. Move the entire app to Applications if you want to keep it there. If you’re upgrading, quit the previous desktop from its menu bar before reopening.

[GPUI uses Metal](https://gpui.rs/docs/platforms/macos/). The packaged app falls back to Core Graphics when Metal cannot start. This keeps the same window, vault and controls with simplified effects and motion off initially. For a VM with a graphics driver that starts but cannot display the window, quit Engram and try this in Terminal from the folder containing Engram.app.

```sh
ENGRAM_SOFTWARE_RENDERER=1 ./Engram.app/Contents/MacOS/engram-desktop
```

If it still exits, keep the error text, macOS version and architecture for a bug report. Remove private paths, keys and tokens. If macOS blocks launch before the program runs, check the download’s checksum and source. These previews use an ad hoc signature and are not notarized.

## Getting started

The first time you open the window, Engram offers an eight-step walkthrough. Starting in the tray at sign-in stays quiet. **Skip guide** opens the hub. To replay it, choose **Settings → Getting started → Start guide**.

1. **Welcome** lets you start the guide or explore **Demo**. The sample workspace is separate from Personal.
2. **Vault** shows the current folder. To use another drive, choose a folder and confirm the move.
3. **Sharing** lets you practice approving or rejecting an example. Both choices leave the real vault untouched.
4. **Choose** an assistant, custom MCP client, local model, API worker or the offline path. Choosing only changes the instructions.
5. **Setup** shows what you need for your choice. For a cloud assistant, open **Connections** to set up the gateway. For offline use, explore **Demo**.
6. **Access** walks you through permissions, worker credentials or writing a note of your own.
7. **Test** checks your connection, runs a small worker task or finds the note you saved.
8. **Daily use** covers background startup, search and the terminal. Select **Open hub** to finish.

When you open a setup page, select **Resume guide** above it to return. Changes you make on those pages, such as saving a real note or connecting an assistant, stay in effect even if you skip the rest of the guide.

Select any chapter or use the arrow keys to move between chapters. On **Choose**, keys 1–8 select a path in reading order. **Enter** advances and **Esc** ends the guide. Closing mid-guide saves your place locally. The profile stores only the current chapter and path in `getting-started.json`, then clears the selection on completion or skip.

![Getting started in Engram with the Claude path selected](getting-started.png)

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

Choose **Settings → Command line → Install CLI**. Open a new terminal and run `engram`. This opens an interactive prompt and starts Core if needed. The command ships inside the app folder. Keep that folder in place.

- **Windows** adds the extracted folder to your user PATH. To undo, remove just that folder from your user Path in Environment Variables.
- **macOS and Linux** link the bundled command to `~/.local/bin/engram`. If the directory is missing from PATH, Engram shows the shell file it will update. Depending on your shell, this is `.zshrc`, `.bashrc`, `.bash_profile`, `.profile` or `.config/fish/conf.d/engram.fish`. To undo, remove the Engram symlink and the marked Engram CLI lines if added.

### Work in the prompt

Type `engram --workspace demo` to try the shell with sample data. In either workspace, plain text always searches the local vault, even after you select an assistant. Use **Tab** to complete a command or name and **↑** to recall a line. History lives in this session only. Engram skips `/private` entries in history. Your terminal may still keep text in its scrollback.

| To do this | Type this |
| --- | --- |
| Find a note | `captions` or `/search captions` |
| Save a note | `/save Caption every preview.` or `/private My own reminder` |
| Select an assistant | `/agents`, then `@Muse` or `@` followed by its short ID |
| Leave a message | `/send Please check the captions.` The assistant receives it on its next inbox check. |
| Read messages or clear the selection | `/inbox` or `/vault` |
| Request work from a worker or task-enabled assistant | `/ask Summarize the brief`, then `/tasks` for replies |
| Review pending actions | `/review`, then `/approve ID` or `/reject ID`. Read the request before confirming. |
| Check the vault location | `/status` |
| Show commands or leave the shell | `/help` or `/exit`. Core stays running. |

In Personal, `/connect Muse` creates a scoped MCP bearer key after you confirm in a private terminal. It grants inbox, messaging, shared search and proposal access. Task permissions stay off. Save the key immediately in a password manager. Use the raw key for a Bearer token field or `x-api-key`. Use `Bearer ` followed by the key for a manual Authorization header. See [which value to paste](authentication.md#which-value-do-i-paste). [Configure the gateway and verify tool calls](personal-agents.md#pair-and-verify) to finish connecting. Use the desktop for OAuth or different permissions. To replace a revoked assistant, reuse its name with `/connect` or choose **Agents → Revoked access → Reconnect**. This creates a fresh inbox.

### Use scripts

With Core running, one-shot commands such as `engram status`, `engram memory search captions` and `engram personal inbox` return JSON. Run `engram --help` for the full list. The desktop, CLI and gateway use the same Core process.

## Optional automatic startup

Close the window to leave Engram running in the **Windows system tray**, **macOS menu bar** or a **Linux panel with StatusNotifier support**. Closing releases the window and leaves Core and any running gateway available. On Windows, check the hidden icons arrow near the clock. Click the Engram icon to reopen, or right-click for **Connections**, **Settings** and **Quit Engram and stop Core**. On macOS, click the icon to open its menu. Launching Engram again also opens the existing app.

Open **Personal → Settings → Background** to choose what happens.

| Setting | What it does |
| --- | --- |
| Keep Engram in the system tray or menu bar | On by default. Turn it off to remove the icon when you close the window. Core still runs independently. |
| Start Engram with Windows or at sign-in | Launches quietly without a window when you sign in to the computer. Opening Engram yourself still shows the hub. |
| Start the gateway with Engram | First save the port and public origin under **More → Connections**. This opt-in applies to normal launches and sign-in launches. If you already enabled the old sign-in switch, Engram keeps that preference. Opening a window from the tray leaves a manually stopped gateway off. |

![Windows background settings with both startup options enabled](background.png)

The computer must be awake. Configure your tunnel separately to start at sign-in if you need cloud assistants. **Quit Engram and stop Core** interrupts running work and stops the gateway managed by Core. A separately managed gateway or tunnel keeps its own lifecycle.

Automatic startup uses the current user's Windows Run entry, a macOS LaunchAgent or a Linux XDG autostart entry. If upgrading an older Core-only registration, switch startup off and back on once to register the desktop. Disable startup before moving the app. Isolated profiles using `ENGRAM_HOME` skip system registration. To start quietly by hand, run `engram-desktop --background`. On Linux without a compatible tray, Core still runs independently. Launch Engram again to open a window.

## Build prerequisites

| Platform | Requirements |
| --- | --- |
| Windows x64 | Visual Studio C++ Build Tools with MSVC, a Windows SDK, Rust’s MSVC target and a DirectX 11 graphics driver |
| macOS | Xcode command line tools and the native Rust toolchain. For the VM fallback, use Node 24 and the [macOS build command](development.md#macos-builds). |
| Ubuntu 24.04 | Libraries in the [Linux CI setup](../.github/workflows/ci.yml), a Vulkan driver, X11 or Wayland and DejaVu fonts. Paid providers use a Secret Service keyring. |

Install [rustup](https://rustup.rs/) and let the repository select the pinned Rust version. Run `cargo build --locked --release` from the repository root. Keep the five executables together in `target/release`. See the [development guide](development.md) for verification and packaging.
