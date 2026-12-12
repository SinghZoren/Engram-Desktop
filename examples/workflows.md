# Workflows with synthetic data

## Share an entry

Choose **Try demo**. In **Messages**, open a note with **Save to vault**, edit the text and save it. Open **Vault** and find it under **Shared**. Add a private note with **New entry** and compare the actions available on each. In Personal, an authorized assistant can retrieve a shared entry after you approve it.

## Personal inbox pickup

Build the desktop, then run `node scripts/check-gateway.mjs --walkthrough` at the repository root. The temporary workspace opens three times. Close each window to advance the clients. Inspect [the live claim](../docs/running-task.png), then the [review](../docs/task-detail.png) and [inbox](../docs/inbox.png). The test checks recovery and disconnection. See [gateway setup](../docs/gateway.md) to use your own client.

## Research and review

Choose **Try demo** to create the [synthetic dataset](../crates/engram-core/src/demo.rs). Research, Design, Editor and Planning are deterministic workers. No document contents leave the computer.

1. Create **Review the onboarding brief** for Research. Add **Count the words in this practice brief [retry]** to the description.
2. Choose Editor under **Send the result for review** and request approval.
3. Open **More → Approvals**, inspect the task and approve it. The first attempt fails by design. After retry, Research supplies a structured report to Editor.
4. Inspect [both tasks](../docs/overview.png) in **More → Tasks** and their exchange under **Messages → Handoffs**. The review result includes the earlier summary. The simulator demonstrates routing and word counting without generating actual research.

Use `[fail]` instead for a terminal failure after two attempts. Create a dependent task while the parent awaits approval to see it remain blocked until the parent completes.

## Personal memory

Add a private preference and a shared observation. Search by a word prefix, edit the observation and open its revision history. A bridge client can search the shared entry. Proposing a new entry through the bridge creates an approval. Rejecting a proposal leaves it out of verified memory.

## Local completion event

In a workspace with a simulated agent, open **More → Automations → New automation**. Enter **Compile follow-up**, select the worker and choose **After a task completes**. Complete a new manual task. A second task appears once and the automation records its last run. Automation results cannot trigger a loop. Disable the rule when done.

## Headless demo

```sh
engram demo
engram --workspace demo agents list
engram --workspace demo tasks list
engram --workspace demo approvals
engram --workspace demo decide APPROVAL_ID --approve
```

The first command is idempotent for an initialized demo. Omit the approval flag to reject a request. Replace APPROVAL_ID with an ID from the preceding command.
