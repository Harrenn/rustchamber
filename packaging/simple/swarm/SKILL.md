---
name: swarm
description: Delegate independent work in parallel only when the user enables Swarm and supplies the worker model and limit.
---
Use the user's current Swarm configuration for this turn only. Keep ownership of the result. Split independent tasks with clear scopes and acceptance checks; keep dependent work sequential. Use fewer workers for small tasks. Never exceed the stated parallel limit, including retries. Do not allow workers to delegate further. Assign disjoint write scopes and preserve unrelated edits. Do not pass credentials or unrelated private data to workers. Respect the current agent's permissions and ask before crossing a boundary.

For AGY use the `agy` tool with the exact model, sandbox enabled and slash commands disabled. The host applies the user's approval policy, including YOLO in explicit Auto mode. Do not supply a permission override yourself. For Normal use `subagent` with the specified provider/model and a suitable agent. No silent model or tool substitutions. Wait for results, check the combined work and report unresolved issues. Never use Swarm to execute a plan awaiting approval.
