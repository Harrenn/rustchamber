#!/bin/sh
set -eu
plugin="$1/plugin.mjs"
if ! grep -q 't === 0) return "0s"' "$plugin"; then
  grep -q '^function normalizeTimeout(t) {' "$plugin"
  grep -q '^    hostTimer = setTimeout' "$plugin"
  sed -i '' -e '/^function normalizeTimeout(t) {/a\
  if (t === 0) return "0s";
' -e 's/^    hostTimer = setTimeout/    if (prepared.timeout !== "0s") hostTimer = setTimeout/' -e 's/hostTimer.unref?.();/hostTimer?.unref?.();/' "$plugin"
fi
grep -q 'if (prepared.timeout !== "0s") hostTimer' "$plugin"
sed -i '' 's/const args = \["--output-format", "stream-json", ...prepared.args\];/const args = ["--output-format", "stream-json", "--no-server", ...prepared.args];/' "$plugin"
grep -Fq '"stream-json", "--no-server", ...prepared.args' "$plugin"
