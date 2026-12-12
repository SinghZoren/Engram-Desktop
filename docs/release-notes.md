Engram gives your assistants a shared vault on your computer. Connect them over MCP, approve the notes they suggest and see what they send each other.

### Get started

1. Download the archive for your system. Choose **macOS arm64** for Apple silicon or **macOS x64** for Intel.
2. Extract the whole archive to a private folder you plan to keep. Launch **engram-desktop.exe** on Windows, **Engram.app** on macOS or **engram-desktop** on Linux.
3. Choose **Try demo** to explore offline. Open **Settings → Vault location** to move the database to another local drive. Choose **Settings → Install CLI**, open a fresh terminal and run `engram` for interactive search, notes, assistant messages and approvals.

### Connecting assistants

Choose an assistant on the hub and review its permissions. Cloud assistants need a reachable HTTPS MCP gateway. For Muse, use **Copy setup request** with your configured HTTPS endpoint, then put the credential in the secure connection form. Keep secrets out of chat.

This developer preview has no publisher signature or Apple notarization. Check the archive against **SHA256SUMS**. Stop Core from Settings before replacing an older build. The integration tests use simulated clients. Provider accounts and remote OAuth still need live testing.

[Installation](https://github.com/SinghZoren/Engram-Desktop/blob/main/docs/install.md) · [Connection guide](https://github.com/SinghZoren/Engram-Desktop/blob/main/docs/personal-agents.md) · [Report a problem](https://github.com/SinghZoren/Engram-Desktop/issues)
