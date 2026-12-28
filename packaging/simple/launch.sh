#!/bin/bash
set -euo pipefail
umask 077
contents="$(cd "$(dirname "$0")/.." && pwd)"
res="$contents/Resources"
profile="${RUSTCHAMBER_CUSTOM_PROFILE:-$HOME/Applications/RustChamberSimple.profile}"
mkdir -p "$profile"/{home,xdg/{config,data,cache,state},opencode-config/skills/swarm,bin}
export OPENCODE_CONFIG_DIR="$profile/opencode-config"
export RCHAMBER_AGY_STATUS_DIR="$profile/agy-status/$$"
unset RCHAMBER_AGY_SETTINGS
cp "$res/swarm/SKILL.md" "$OPENCODE_CONFIG_DIR/skills/swarm/SKILL.md"
if [[ ! -f "$OPENCODE_CONFIG_DIR/opencode.json" ]];then
  sed "s|__PACKAGE_ROOT__|$contents/..|g" "$res/opencode-config.template.json" > "$OPENCODE_CONFIG_DIR/opencode.json"
fi
# Explicit opt-in only: the official CLI reads its own account; no tokens copied.
if [[ -f "$profile/use-agy-account" ]];then
  export RCHAMBER_AGY_SETTINGS="$HOME/.gemini/antigravity-cli/settings.json"
  { printf '%s\n' '#!/bin/bash';printf 'export HOME=%q\n' "$HOME";printf 'exec %q "$@"\n' "$res/bin/agy"; } > "$profile/bin/agy"
else
  printf '#!/bin/bash\nexec %q "$@"\n' "$res/bin/agy" > "$profile/bin/agy"
fi
chmod 700 "$profile/bin/agy"
export HOME="$profile/home" XDG_CONFIG_HOME="$profile/xdg/config" XDG_DATA_HOME="$profile/xdg/data" XDG_CACHE_HOME="$profile/xdg/cache" XDG_STATE_HOME="$profile/xdg/state"
export RCHAMBER_OPENCODE_BIN="$res/bin/opencode-2.6.7" RCHAMBER_AGY_BRIDGE_DIR="$res/custom-agy" RCHAMBER_NO_UPDATE_CHECK=1 OPENCODE_DISABLE_AUTOUPDATE=1 OPENCODE_DISABLE_UPDATE_CHECK=1
export PATH="$profile/bin:$res/bin:$PATH"
unset AGY_ALLOW_YOLO OPENCODE_CONFIG_CONTENT OPENCODE_CONFIG OPENCODE_CLI_CONFIG_CONTENT RCHAMBER_AGY_BIN RCHAMBER_OPEN_SESSION
cd "$HOME"
exec "$contents/MacOS/rchamber" "$@"
