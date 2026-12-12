# Workflows with synthetic data

## Personal inbox pickup

Build the desktop, then run `node tests/gateway.mjs --walkthrough` at the repository root. The temporary workspace opens three times. Close each window to advance the clients. Inspect [the live claim](../docs/running-task.jpg), then the [review](../docs/task-detail.jpg) and [inbox](../docs/inbox.jpg). The test checks recovery and disconnection. See [gateway setup](../docs/gateway.md) to use your own client.

## Research and review

Choose **Try demo** to create the [synthetic dataset](../crates/engram-core/src/demo.rs). Atlas, Pixel, Nova and Orbit are deterministic workers. No document contents leave the computer.

1. Create **Review the onboarding brief** for Atlas. Add **Count the words in this practice brief [retry]** to the description.
2. Choose Nova under **Hand off result to** and request approval.
3. Open **Approvals**, inspect the task and approve it. The first attempt fails by design. After retry, Atlas supplies a structured report to Nova.
4. Inspect both tasks and **Team Collaboration**. The review result includes the earlier summary. The simulator demonstrates routing and word counting without generating actual research.

Use `[fail]` instead for a terminal failure after two attempts. Create a dependent task while the parent awaits approval to see it remain blocked until the parent completes.

## Personal memory

Add a private preference and a shared observation. Search by a word prefix, edit the observation and open its revision history. A bridge client can search the shared entry. Proposing a new entry through the bridge creates an approval. Rejecting a proposal leaves it out of verified memory.

## Local completion event

In a workspace with a simulated agent, open **Automations → New automation**. Enter **Compile follow-up**, select the worker and choose **When a non-automation task finishes**. Complete a new manual task. A second task appears once and the automation records its last run. Automation results cannot trigger a loop. Disable the rule when done.

## Headless demo

```sh
engram demo
engram --workspace demo agents list
engram --workspace demo tasks list
engram --workspace demo approvals
engram --workspace demo decide APPROVAL_ID --approve
```

The first command is idempotent for an initialized demo. Omit the approval flag to reject a request. Replace APPROVAL_ID with an ID from the preceding command.
