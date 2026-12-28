#!/bin/bash
# Supply the previous isolated macOS bundle as the binary dependency source.
set -eu
src="$1/Contents"
bin="$2"
app="$3"
here=$(cd "$(dirname "$0")" && pwd)
test ! -e "$app"
res="$app/Contents/Resources"
mkdir -p "$app/Contents/MacOS" "$res/plugins/shims"
cp "$src/Info.plist" "$app/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string 0.4.0 "$app/Contents/Info.plist"
cp "$here/launch.sh" "$app/Contents/MacOS/RustChamberCustom"
cp "$bin" "$app/Contents/MacOS/rchamber"
cp -cR "$src/Resources/"{bin,AppIcon.icns,custom-agy} "$res/"
cp -cR "$src/Resources/plugins/shims/agy" "$res/plugins/shims/"
cp -R "$here/swarm" "$res/"
python3 - "$src/Resources/opencode-config.template.json" "$res" <<'PY'
import json,sys,pathlib
src,res=map(pathlib.Path,sys.argv[1:]);cfg=json.loads(src.read_text());
(res/'opencode-config.template.json').write_text(json.dumps({'$schema':cfg['$schema'],'plugins':['__PACKAGE_ROOT__/Contents/Resources/plugins/shims/agy'],'providers':cfg['providers']},indent=2))
p=res/'plugins/shims/agy/vendor-dist/index.js';s=p.read_text();assert 'const args = prepared.args;' in s
s=s.replace('const args = prepared.args;', 'const args = ["--no-server", ...prepared.args];').replace('const timeout = normalizeTimeout(opts.timeout);','const timeout = opts.timeout == null ? "0s" : normalizeTimeout(opts.timeout);').replace('    hostTimer = setTimeout(', '    if (prepared.timeout !== "0s") hostTimer = setTimeout(').replace('hostTimer.unref?.();','hostTimer?.unref?.();').replace('sandbox: args.sandbox,','sandbox: true,').replace('disableSlashCommands: args.disableSlashCommands,','disableSlashCommands: true,');s=s.replace('`tier: ${args.tier ?? "hydrogen-4-med"}`','`model: ${args.model ?? args.tier ?? "hydrogen-4-med"}`');p.write_text(s)
# Only the Plan handoff uses this bridge. Leave the general AGY tool alone.
bridge=res/'custom-agy/plugin.mjs'
source=bridge.read_text()
prefix='"--no-server", '
planned=prefix+'"--mode", "plan", ...prepared.args'
if planned not in source:
    assert source.count(prefix+'...prepared.args') == 1
    bridge.write_text(source.replace(prefix+'...prepared.args',planned))
PY
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
