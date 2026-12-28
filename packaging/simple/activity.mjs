import { mkdirSync, writeFileSync, renameSync, rmSync, rmdirSync } from 'node:fs';
import { basename, join } from 'node:path';
import { randomUUID } from 'node:crypto';

// Never expose model thought text, command arguments, tool output or file bodies.
function describe(step) {
  const info = step.tool_info || {};
  let args = info.parameters || {};
  if (typeof args === 'string') { try { args = JSON.parse(args); } catch { args = {}; } }
  const path = args?.Path ?? args?.TargetFile ?? args?.AbsolutePath ?? args?.path ?? args?.file_path ?? args?.SearchPath;
  const file = typeof path === 'string' && !/secret|token|password|credential|\.env|[?\r\n]/i.test(path)
    ? basename(path).replace(/[^\w. -]/g,'').slice(0,70) : '';
  const tool = String(step.tool_name || info.name || 'tool').replace(/[^\w.-]/g,'').slice(0,50);
  const cmd = String(args?.CommandLine ?? args?.command ?? args?.Command ?? '');
  const safe = cmd.match(/^(?:cargo (?:test|check|build|fmt|clippy)|(?:npm|bun|pnpm|yarn) (?:run )?(?:test|build|lint)|git (?:status|diff|log)|go test|pytest|python3? -m (?:pytest|unittest))(?=\s|$)/)?.[0];
  let label;
  if (tool === 'exit_plan_mode') label = 'Exiting plan mode';
  else if (/write|edit|replace|patch/.test(tool)) label = `Editing ${file || 'file'}`;
  else if (/read|view|list_dir/.test(tool)) label = `Reading ${file || 'workspace'}`;
  else if (/grep|search|find/.test(tool)) label = 'Searching workspace';
  else if (/command|shell|terminal/.test(tool)) label = `Running ${safe || 'command'}`;
  else label = `Using ${tool}`;
  return {label,tool,file};
}

function reporter(session) {
  let current = '', previous = '', last = 0, timer, heartbeat, target;
  const start = Date.now();
  const base = process.env.RCHAMBER_AGY_STATUS_DIR;
  const dir = session && base && /^ses_[\w-]+$/.test(session) && join(base,session);
  if (dir) target = join(dir,`${randomUUID()}.json`);
  function flush() {
    if (!current) return;
    last = Date.now(); previous = current;
    if (!session) { console.error(`RCH_STATUS ${current}`); return; }
    if (!target) return;
    try {
      mkdirSync(dir,{recursive:true,mode:0o700});
      writeFileSync(target+'.tmp',JSON.stringify([current,Math.floor((last-start)/1000)]),{mode:0o600});
      renameSync(target+'.tmp',target);
    } catch {} // A display failure must never interrupt a worker.
  }
  if (target) heartbeat = setInterval(flush,10000);
  return {
    update(label) {
      current = label;
      if (timer || current === previous) return;
      const delay = last+500-Date.now();
      if (delay <= 0) flush();
      else timer = setTimeout(()=>{timer=undefined;if(current!==previous)flush();},delay);
    },
    close() {
      clearTimeout(timer); clearInterval(heartbeat);
      if (target) {
        try { rmSync(target,{force:true}); rmSync(target+'.tmp',{force:true}); rmdirSync(dir); } catch {}
      }
    }
  };
}

// Look only at terminal provider diagnostics, never successful answer text or tool output.
export function recoveryReason(diagnostic) {
  const text = String(diagnostic || '').slice(-8192);
  if (/permission check failed|permission denied|user denied|cancelled|canceled|aborted by user/i.test(text)) return;
  if (/resource[ _-]exhausted|quota[ _-](?:exceeded|exhausted|limit)|exceeded (?:your |the )?(?:current )?quota|(?:usage|rate|spending|credit)[ _-]limit|out of credits|insufficient (?:credits|balance)|credits? (?:exhausted|depleted)|too many requests|(?:http|status|code)\D{0,6}(?:429|402)\b/i.test(text)) return 'QUOTA_EXHAUSTED';
  if (/unauthenticated|authentication (?:required|failed)|sign in required|auth_required|invalid_grant|(?:http|status|code)\D{0,6}401\b/i.test(text)) return 'AUTH_REQUIRED';
  if (/service unavailable|provider unavailable|(?:http|status|code)\D{0,6}(?:502|503|504)\b/i.test(text)) return 'PROVIDER_UNAVAILABLE';
}

export async function readActivity(stream, limit, session) {
  const status = reporter(session);
  const decoder = new TextDecoder();
  let result, issue, pending = '', dropping = false, lastFailure, terminalError;
  const journal = [];
  function consume(line) {
    let event;
    try { event = JSON.parse(line); } catch { return; }
    if (event?.event === 'init') status.update('Connected to AGY');
    if (event?.event === 'result') result = event.result;
    if (event?.event === 'error') terminalError = event.error;
    const step = event?.step_update;
    if (!step) return;
    if (step.step_type === 'agent_response') status.update('Generating response');
    if (step.step_type !== 'tool') return;
    const {label,tool,file} = describe(step);
    if (!session && ['DONE','ERROR'].includes(step.state)) {
      const info = step.tool_info || {};
      const exit = info.exit_code ?? String(info.output || '').match(/Command exited with code (-?\d+)/)?.[1];
      const outcome = step.state === 'ERROR' || info.error ? 'failed' : 'reported done';
      const tests = String(info.output || '').match(/\b\d+ passed(?:, \d+ failed)?\b|\bRan \d+ tests?\b/)?.[0];
      journal.push(`${tool}: ${label} · ${outcome}${Number.isInteger(Number(exit)) ? ` · exit ${Number(exit)}` : ''}${tests ? ` · ${tests}` : ''}`);
      if (journal.length > 64) journal.shift();
    }
    if (step.state === 'ERROR' || step.tool_info?.error) {
      const error = JSON.stringify(step.tool_info?.error || step.error || '');
      const detail = `${tool}${file ? ` · ${file}` : ''}`;
      lastFailure = `Tool failed: ${detail}`;
      if (/permission|denied|forbidden|not allowed/i.test(error)) issue = `Permission denied: ${detail}. Check AGY and workspace permissions. No automatic retry.`;
      status.update(issue || lastFailure);
    } else status.update(step.state === 'DONE' ? `Finished ${label[0].toLowerCase()}${label.slice(1)}` : label);
  }
  status.update('Starting AGY');
  try {
    for await (const chunk of stream) {
      const lines = decoder.decode(chunk,{stream:true}).split('\n');
      for (let i=0;i<lines.length;i++) {
        if (!dropping) pending += lines[i];
        if (pending.length > 2_000_000) {dropping=true;pending='';}
        if (i < lines.length-1) {
          if (!dropping) consume(pending);
          pending='';dropping=false;
        }
      }
    }
    if (!dropping && pending) consume(pending+decoder.decode());
  } finally { status.close(); }
  const text = typeof result?.response === 'string' ? result.response.trim() : '';
  if (!text || result?.status !== 'SUCCESS' || result.finished_reason) {
    const diagnostic = JSON.stringify([terminalError,result?.error,result?.status,result?.finished_reason,result?.message,result?.status==='ERROR' ? text : '']);
    if (!issue && /permission check failed|permission denied|user denied/i.test(diagnostic)) issue='Permission denied by AGY. Check explicit policies and workspace access.';
    const recovery = issue ? undefined : recoveryReason(diagnostic);
    const reason = String(result?.finished_reason || result?.status || 'stream ended').replace(/[^\w .-]/g,'').slice(0,60);
    return {text:'',dropped:0,failed:true,journal,recovery,denied:!!issue,issue:issue || lastFailure || `No final AGY answer (${reason}). Check for partial changes before retrying.`};
  }
  const answer = issue ? `${issue}\n\n${text}` : text;
  return {text:answer.slice(0,limit), dropped:Math.max(0,answer.length-limit)};
}
