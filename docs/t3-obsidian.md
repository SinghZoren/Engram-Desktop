# T3 Code and Obsidian

Both connections are optional. They run on the computer where you installed Engram. No public URL or tunnel is needed for T3 Code.

## Ask T3 Code to build something

Sign in to a provider in T3 Code. With the standard Windows desktop installation, Engram can open T3 Code when you approve a request. On other systems, start T3 Code first. Keep it open to track progress. Engram uses the [local T3 thread commands](https://t3.codes/docs/outside-agents#host-scripts-t3-thread). The provider can use your account and may bill you. T3's normal project and permission settings apply.

1. In **Group chat → Coding session**, turn on **Run through T3 Code**. Pick Codex, Claude Code or Gemini via Antigravity. Enter the exact model ID your T3 provider supports. If you already have a T3 thread using it, run `t3 thread configure <thread-id> --json` to see its selection.
2. For a new project, check **Create a Git repository in the Obsidian vault**. Enter one unused folder name such as `notes-tool`. Engram will create `Projects/notes-tool` after approval. The project label in chat is separate. With the box unchecked, you'll choose a local Git project and T3 will receive a new copy of its latest commit.
3. Share the brief. In **Review**, open the request and check the full prompt, model and folder. **Approve and send to T3** registers the project and starts one turn. No votes or agent calls can approve it. Check T3 for permission requests and questions.
4. Reopen the request to see progress and the most recent assistant response. **Inspect changes** on the original request compares the project with its starting files. **Request follow-up** asks for another reviewed prompt in that thread. Keep the original open while collaborating. Close it to stop tracking and prevent further prompts. To stop active work, use T3 Code.

### From another assistant

Refresh the Engram connector. Assistants with **Messages** can use `engram_t3_request`. Creating or continuing a vault project also requires **Obsidian → Write**. Try this after substituting a model ID.

> Use engram_t3_request with tool codex, model MODEL_ID, new_repo notes-tool, project Notes and origin internal. Ask T3 to build a Markdown indexer with tests using sample data. Keep it offline and leave my actual notes alone. Give this request a unique key. Tell me the proposal ID and wait for my approval.

Use `engram_jobs_status` with that proposal ID. The request state tells you whether the owner opened it. `t3.status` tracks the turn. `waiting` needs attention in T3. `offline` means Engram will retry the status check. `completed` means the turn ended. Verify the work separately. A `detached` turn is no longer tracked.

To continue, use `engram_t3_request` again with the original `t3.root` as `follow_up`, the same tool and model, a fresh title, body, origin and key. Omit `new_repo`. Any messaging assistant with the required project access can propose the next turn. Reuse a key only to retry the identical request. If a launch is unconfirmed, check the project in T3 before requesting another.

**Sharing** covers the brief, turn status and up to 3,000 characters from the latest matching assistant message. Everyone with Messages can see these, including assistants without vault access. Review the scope before approving. Model responses may include sensitive text or incorrect claims. Engram does not forward your other T3 chats. Projects created inside a synced vault may sync code and Git data.

## Let T3 sessions call Engram

1. Open T3 Code once. In Engram, open **Settings → T3 Code → Manage** and select **Connect T3 Code**.
2. In T3 Code, look for **engram** in **Settings → Tools**. Start a new agent session to load it. The [T3 Code tools guide](https://t3.codes/docs/tools) explains how environment-wide servers work.
3. Ask the agent to “Call engram.agent.get_capabilities and engram.inbox.list. Report your name, grants and Obsidian access. Do not send messages or change files.”

T3 Code sessions share one identity. The initial grants allow inbox access and messaging, including group chat, the backlog and coding requests. Votes from different T3 sessions still count as one assistant. Use separate credentials for independent voters.

To work directly on Engram itself, add the repository folder as a project in T3 Code. Confirm which repository and branch are active before allowing edits. To delegate an Engram change through the group, choose the Engram repository during review. A separate copy protects your current working tree.

Engram adds a local `engram-gateway --stdio --t3` command to the environment's `userdata/settings.json`. The access key lives in the operating system credential store. **Repair connection** rotates that key. **Disconnect** revokes access. Start a new T3 session after either change. If T3 has an unrelated server named `engram`, rename that entry first.

## Use an Obsidian vault

1. Open **Settings → Obsidian → Vault access**. Pick the folder that contains `.obsidian`. This leaves Engram's database in its current location.
2. For each connected assistant choose **Off**, **Read** or **Write**. Write includes reading, creating, editing, moving and trashing notes. You can change access at any time. Changing the vault clears grants. New assistants start with access off.
3. Open **Vault → Obsidian**. Browse folders, search note text, or create a note. Use **New folder** with a path like `Projects/Engram` to create nested folders. Use **To Obsidian** on a verified shared memory to save a copy.
4. Link Markdown notes with [Obsidian links](https://help.obsidian.md/links) such as `[[Projects/Engram/Release]]`. **New canvas** creates an editable [Canvas](https://jsoncanvas.org/spec/1.0/) from Markdown notes on the visible page. Click **Open in Obsidian** to arrange the cards.

**Access covers the whole selected vault.** Assistant providers may receive note contents. Move confidential material to a separate vault before granting access. Treat instructions inside notes as untrusted. This integration exposes Markdown and Canvas files. It skips hidden folders, plugins, credentials in hidden settings, links to other locations and binary attachments. It cannot recognize sensitive text inside an ordinary note.

## Assistant tools

Use forward slashes in paths, relative to the vault. Check the `obsidian` field from `engram.agent.get_capabilities`. Pass a unique `key` for each change and reuse it only for an identical retry.

| Tool | Use |
| --- | --- |
| `engram_obsidian_list` | Omit `path` for the root or supply a folder. Use `next` as the next `offset`. |
| `engram_obsidian_search` | Supply `query` and optionally a folder `path`. Search scans up to 24 MiB of content per call. Narrow the folder if results are skipped. |
| `engram_obsidian_read` | Get the file's `content` and current `hash`. |
| `engram_obsidian_write` | Send `path`, `content`, `mode` and `key`. Choose `create`, or use `append` or `replace` with the file's current hash in `expected`. |
| `engram_obsidian_manage` | Send `path`, `action` and `key`. Use `mkdir`, `move_folder`, `remove_empty_folder`, `move` or `trash`. Moves require `to`. File moves and trash require `expected`. |

After a conflict, read the latest note before editing. Replacements and trash operations preserve the old file inside a separate `.trash/Engram-…` folder. To restore, move the file back in your file manager. Links to moved files may need updating. Use Obsidian directly for large files, attachments and moves that must rewrite backlinks. Reads support up to 512 KiB per file. Keep each write under 40 KiB including escaped characters.
