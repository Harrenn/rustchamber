# Simple Swarm

Based on upstream 0.4.0 and the two optimized rail/composer changes. `stage.sh` takes an existing custom macOS bundle (packaging dependency), a release `rchamber` binary, and a new output path. The previous bundle supplies the pinned OpenCode backend, AGY CLI, sandboxed bridge and provider configuration. No credentials or conversation data belong in this repository.

Settings → General selects AGY or Normal workers and a parallel limit (default 3). Normal requires a chat model. The composer toggle sends the native `swarm` skill and requested worker policy for ordinary prompts; it does not create a second scheduler. The model decides how to split the task and follows the requested limit. The toggle starts off. Plan takes priority.

Normal Plan uses the upstream Plan agent. AGY Plan adds an explicit action under the last completed Plan answer in a local session. Clicking it sends the request and plan directly to sandboxed Neon Orchestrator. The result is shown in the current app run. No second planning call or reviewers. The package uses `--no-server`; external Agent View is not launched.

The launcher uses a new `RustChamberSimple.profile` beside the old profile. It never imports history. A `use-agy-account` marker opts the bundled CLI into the existing signed-in HOME; the app uses its isolated HOME. No OAuth files are copied.
