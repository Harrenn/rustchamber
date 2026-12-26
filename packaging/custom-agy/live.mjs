// Keep the final stdout contract separate from the bounded UI event stream.
export async function readLive(stream, limit, scrub, send = text => console.error('RCH_EVENT ' + JSON.stringify(text))) {
  let pending = '', result, dropping = false, index, response = '', last = 0;
  const decoder = new TextDecoder();
  let previous;
  const emit = value => {
    const event = scrub(value.slice(0, 3800)).replace(/[\x00-\x09\x0b-\x1f\x7f]/g, ' ');
    if (event !== previous) send(event);
    previous = event;
  };
  function consume(line) {
    let event;
    try { event = JSON.parse(line); } catch { return; }
    if (event.event === 'init') emit('AGY connected');
    if (event.event === 'result') { result = event.result; return; }
    const step = event.step_update;
    if (event.event !== 'step_update' || !step) return;
    const state = step.state === 'DONE' ? 'Done' : 'Active';
    if (step.step_type === 'agent_response') {
      if (step.step_index !== index) { index = step.step_index; response = ''; last = 0; }
      response = (response + (step.text_delta || '')).slice(-3400);
      if (response && (Date.now() - last >= 100 || state === 'Done')) {
        emit(`Text #${index} · ${response}`);
        last = Date.now();
      }
    } else if (step.step_type === 'tool') {
      const info = step.tool_info || {};
      const name = String(step.tool_name || info.name || 'Tool').replace(/[^a-z0-9_.-]/gi, '').slice(0, 80);
      let args = info.parameters || {};
      if (typeof args === 'string') {
        try { args = JSON.parse(args) || {}; } catch { args = {}; }
      }
      const path = args.TargetFile || args.AbsolutePath || args.path || args.file_path || args.SearchPath;
      const details = [];
      if (typeof path === 'string' && !/[:?\r\n]|(?:secret|token|password|credential|\.env)/i.test(path)) details.push(path.slice(-320));
      // Preserve useful terminal signals without copying arbitrary shell arguments or file contents.
      const command = args.CommandLine ?? args.command;
      if (typeof command === 'string') {
        const safe = command.trim().match(/^(?:cargo (?:test|check|build|fmt|clippy)|(?:npm|bun|pnpm|yarn) (?:run )?(?:test|build|lint)|git (?:status|diff|log)|go test|pytest|python3? -m pytest)(?=\s|$)/)?.[0];
        if (safe) details.push(`$ ${safe}${safe === command.trim() ? '' : ' …'}`);
        if (typeof info.output === 'string') {
          const summary = info.output.match(/\b\d+ passed[,;] \d+ failed\b|\b\d+ passed in \d+(?:\.\d+)?s\b/i);
          if (summary) details.push(summary[0]);
        }
      }
      if (Number.isInteger(info.exit_code)) details.push(`Exit ${info.exit_code}`);
      const duration = Number.isFinite(step.duration_seconds) ? ` · ${step.duration_seconds.toFixed(1)}s` : '';
      const id = Number.isSafeInteger(step.step_index) ? `Tool #${step.step_index} · ` : '';
      emit([`${id}${state} · ${name}${duration}`, ...details].join('\n'));
    }
  }
  for await (const chunk of stream) {
    const lines = decoder.decode(chunk, {stream:true}).split('\n');
    for (let i=0; i<lines.length; i++) {
      if (!dropping) pending += lines[i];
      if (pending.length > 2_000_000) { pending = ''; dropping = true; }
      if (i < lines.length-1) {
        if (!dropping) consume(pending);
        pending = ''; dropping = false;
      }
    }
  }
  if (!dropping && pending) consume(pending + decoder.decode());
  if (result?.status !== 'SUCCESS' || result.finished_reason || typeof result.response !== 'string') {
    return {text:'', dropped:0, failed:true};
  }
  if (result.usage?.total_tokens != null) emit(`Usage · ${result.usage.total_tokens} tokens`);
  const text = result.response;
  return {text:text.slice(0,limit), dropped:Math.max(0,text.length-limit)};
}
