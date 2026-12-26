set -eu
# Run on a fresh copy of the bundled custom-agy directory before signing.
plugin="$1/plugin.mjs"
grep -Fq 'readCapped(proc.stdout, MAX_STDOUT_BYTES)' "$plugin"
grep -Fq 'const args = prepared.args;' "$plugin"
cp "$(dirname "$0")/live.mjs" "$1/live.mjs"
sed -i '' -e 's/const args = prepared.args;/const args = ["--output-format", "stream-json", ...prepared.args];/' -e 's/readCapped(proc.stdout, MAX_STDOUT_BYTES)/readLive(proc.stdout, MAX_STDOUT_BYTES, scrubSecrets)/' -e 's/if (exit !== 0) {/if (exit !== 0 || out.failed) {/' "$plugin"
echo 'import { readLive } from "./live.mjs";' >> "$plugin"
bash "$(dirname "$0")/deadlines.sh" "$1"
