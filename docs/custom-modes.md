# Custom modes

Choose **Modes** by Attach. All toggles start off. Plan and Lead work independently; Persist requires Goal.

- **Lead** runs a read-only brief using the selected chat model, its effort and up to eight recent messages, then gives the task to the Implementer. The default is `agy/gemini-pro-orchestrator-neon` without an effort override. RustChamber treats it as a single worker and makes no assumption about its internals.
- **Plan** asks the current model for questions if necessary and a plan for approval. Answer or request changes in the composer. Without Lead, the selected chat model also executes approved work. Without Plan, Lead goes straight from the brief to implementation unless a critical question is raised. AGY sharing permissions are separate.
- **Goal** checks completion with `9router/oc/jev-1.13-free` by default. Goal alone reports an incomplete result without automatic recovery.
- **Persist** adds an independent check by `agy/gemini-4-neon-high`. Both must return complete with a reason on the same evidence. Missing or invalid votes do not count. Corrections discard previous votes. Repeated findings and wrong approaches return to Lead. With Plan on, revised plans need approval. Without Lead or Plan, recovery goes to the chat session.

The activity panel shows stage changes, decisions and the latest findings. During a squad run a new text message redirects the run. A cancelled command may already have made changes; Stop does not undo edits. The immediate message is local until the final chat handoff. Lead and Plan accept text, not attachments. Sending files through normal chat remains available.

## Settings → Squad & Goal

- **Orchestration** controls Lead reassessments (default 2) and optional tracked Git diff excerpts. Diff sharing is off by default. Excerpts are partial and can include unrelated concurrent edits. Reviewers otherwise see the request, brief and reported evidence in squad runs, or the saved objective and recent assistant text for standalone goals. They do not have independent workspace access.
- **Agents** selects worker models and available variants. Use Refresh AGY models to read the local CLI catalog. The Lead inherits the chat selection. Custom provider IDs can be entered under Exact model ID.
- **Fallbacks** are disabled initially. Configure an ordered default list or a per-role custom list (an empty custom list disables that role’s fallbacks). Cross-provider sharing requires a separate opt-in. Only eligible availability, quota and read-only timeout errors advance the list. No fallback on cancellation, permission denial or authentication failure. A new call starts on its primary. The final chat response remains on the chat model.
- **Persistence** limits direct correction attempts (default 3) and total recoveries (default 10). A genuine blocker ends the run. Never resubmit to work around a missing permission.

Legacy role definitions remain in older preset files. New runs use the `flow` fields; older presets without them receive the four-role defaults. Old saved goals retain their existing audit configuration. Configure models and consent before sending confidential work. See [AGY bridge requirements](agy-bridge-contract.md).
