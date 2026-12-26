# Custom modes

Choose **Modes** by Attach. All toggles start off. Plan and Lead work independently; Persist requires Goal.

- **Lead** prepares a read-only brief in the current conversation using the selected chat model and Plan agent, then gives the task to the Implementer. The default is `agy/gemini-pro-orchestrator-neon` without an effort override. RustChamber treats it as a single worker and makes no assumption about its internals.
- **Plan** asks the current model for questions if necessary and a plan for approval. Answer or request changes in the composer. Without Lead, the selected chat model also executes approved work. Without Plan, Lead goes straight from the brief to implementation unless a critical question is raised. AGY sharing permissions are separate.
- **Goal** checks completion with `9router/oc/jev-1.13-free` by default. Goal alone reports an incomplete result without automatic recovery.
- **Persist** adds an independent check by `agy/gemini-4-neon-high`. Both must return complete with a reason on the same evidence. Missing or invalid votes do not count. Corrections discard previous votes. Repeated findings and wrong approaches return to Lead. With Plan on, revised plans need approval. Without Lead or Plan, recovery goes to the chat session.

The primary Lead uses the existing session. Its messages, investigation, questions and revisions appear in chat. Approve or cancel inline. Lead fallback models run separately and return their plan for approval. The previous agent is restored on normal exit. The backend stores the prompt instructions alongside each request; chat renders the user portion and folds final evidence. Lead and Plan still accept text only.

During implementation, **Ask Lead** sends a question with recent worker events without redirecting the worker. Switch to **Steer worker** before sending a revision. **Stop** cancels execution and cannot undo earlier edits. **View live** opens a resizable read-only panel. It starts hidden. The last visibility and Events/Activity choice are saved locally. **Hide** or **Back to chat** leaves work running. **Pause view** freezes a snapshot while the worker continues; **Latest** resumes following. Roles filter both the view and **Copy log**. History retains 300 recent events in memory per session until dismissed, replaced or the application exits. Pending approvals take priority over an expanded viewer. Background OpenCode roles report outcomes; intermediate AGY steps require the streaming bridge.

Events renders public events from the same AGY invocation, including selected command names, file paths and reported test counts. It has no interactive shell or raw process output. Activity folds long entries. The composer only shows the stage and controls; model and recovery details are in the status tooltip.

## Settings → Squad & Goal

- **Orchestration** controls Lead reassessments (default 2) and optional tracked Git diff excerpts. Diff sharing is off by default. Excerpts are partial and can include unrelated concurrent edits. Reviewers otherwise see the request, brief and reported evidence in squad runs, or the saved objective and recent assistant text for standalone goals. They do not have independent workspace access.
- **Agents** selects worker models and available variants. Use Refresh AGY models to read the local CLI catalog. The Lead inherits the chat selection. Custom provider IDs can be entered under Exact model ID.
- **Fallbacks** are disabled initially. Configure an ordered default list or a per-role custom list (an empty custom list disables that role’s fallbacks). Cross-provider sharing requires a separate opt-in. Only eligible availability, quota and read-only timeout errors advance the list. No fallback on cancellation, permission denial or authentication failure. A new call starts on its primary. The final chat response remains on the chat model.
- **Persistence** limits direct correction attempts (default 3) and total recoveries (default 10). A genuine blocker ends the run. Never resubmit to work around a missing permission.

Legacy role definitions remain in older preset files. New runs use the `flow` fields; older presets without them receive the four-role defaults. Old saved goals retain their existing audit configuration. Configure models and consent before sending confidential work. See [AGY bridge requirements](agy-bridge-contract.md).

## Interruption and recovery

Settings → Squad & Goal → Orchestration controls per-call deadlines (0 disables, maximum 240 minutes). Lead defaults to 15 minutes, implementation to unlimited, review to 10 minutes. AGY silence warns after 5 minutes. Stopping for silence is opt-in because long operations can be quiet. Stop remains available. AGY uses `--no-server` to avoid attaching to a shared daemon or restarting unrelated turns.

Activity hides individual tool rows. Events shows them. Terminal opens a read-only, bounded snapshot of the current public AGY stream, with optional automatic opening. It never starts Agent View or a second inference. The Terminal window can be closed and reopened during a run.

Edit & retry restores text when the composer is empty. Rewind in fork opens a child before the prompt with a text draft; it leaves the original session and files intact. Recover plan (or Use as plan) opens the final answer for editing. Review the objective, verification switches and workspace; Restore for approval always requires a separate explicit approval. The saved implementer is preselected when available. Use the model picker to change it. Reviewer choices come from the active preset. A new goal can replace a previous goal.

Each session keeps its current checkpoint and up to seven earlier entries locally. Plan history restores an earlier plan for fresh approval without carrying forward its votes. Resume checks the original directory. Inspect workspace changes before reusing a saved report. Editing the plan or objective discards the report. A matching successful vote can be reused when retrying Persist or delivery; changing the evidence forces fresh reviews. A successful handoff is marked Sent to Lead. History does not roll back files.
