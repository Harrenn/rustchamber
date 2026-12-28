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
cp "$here/"{permissions,safety}.mjs "$res/"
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
# Pin the policy at the host boundary, before the tool can start the CLI.
entry=res/'custom-agy/bridge.mjs'
code=entry.read_text()
if 'agyPolicy(' not in code:
    assert 'prompt, timeout } = JSON.parse' in code and '{ signal: controller.signal }' in code
    code=code.replace('prompt, timeout } = JSON.parse','prompt, timeout, permissions } = JSON.parse').replace('process.chdir(directory);', '''let policy;
try { policy = agyPolicy(permissions); }
catch (e) { console.log(JSON.stringify({error:e.message})); process.exit(0); }
process.chdir(directory);''').replace('{ signal: controller.signal }','{ signal: controller.signal, policy }')
    entry.write_text('import { agyPolicy } from "../permissions.mjs";\n'+code)
for path in (bridge,p):
    code=path.read_text()
    if '"--settings", opts.chatPolicy' in code: continue
    assert '...prepared.args];' in code and '              prompt: args.prompt,' in code
    value='context.policy' if path==bridge else 'policy'
    if path==p:
        code='import { sessionPolicy } from "../../../../permissions.mjs";\n'+code
        marker='            const result = await runAgy({'
        assert marker in code and 'return buildAgyV2ToolResult(result, args);' in code
        code=code.replace(marker, '''            let policy;
            try { policy = await sessionPolicy(ctx, context, args); }
            catch (e) {
              return {content: e?.message?.startsWith("AGY blocked:") ? e.message : "AGY delegation denied or unavailable. Do not retry without user approval.", metadata:{error:true}};
            }
'''+marker,1).replace('return buildAgyV2ToolResult(result, args);','''const output = buildAgyV2ToolResult(result, args);
            const settings = JSON.parse(policy);
            const label = settings.agentMode === "auto" ? "Auto" : settings.toolPermission === "proceed-in-sandbox" ? "Sandbox approved" : "Review";
            output.content = `AGY · ${label} · sandbox enabled\\n${output.content}`;
            return output;''',1)
    code=code.replace('              prompt: args.prompt,',f'              chatPolicy: {value},\n              prompt: args.prompt,',1)
    code=code.replace('...prepared.args];','"--settings", opts.chatPolicy, ...prepared.args];',1)
    path.write_text(code)
shim=res/'plugins/shims/agy/index.js'
source=shim.read_text()
assert 'setup: agy.setup,' in source
shim.write_text('import { registerSafety } from "../../../safety.mjs";\n'+source.replace('setup: agy.setup,', 'async setup(ctx) { await registerSafety(ctx); await agy.setup(ctx); },'))
PY
codesign --force --deep --sign - "$app"
codesign --verify --deep --strict "$app"
