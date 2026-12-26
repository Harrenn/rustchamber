// Keep the final stdout contract separate from the bounded UI event stream.
export async function readLive(stream, limit, scrub, send = text => console.error('RCH_EVENT ' + JSON.stringify(text))) {
  let pending = '', result, dropping = false, index, response = '', last = 0;
  const decoder = new TextDecoder();
  const emit = value => send(scrub(value.slice(0, 3800)));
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
      const name = step.tool_name || info.name || 'Tool';
      // Never forward raw environment, file contents, subagent logs or arbitrary tool arguments.
      const args = info.parameters || {};
      const path = args.TargetFile || args.AbsolutePath || args.path || args.file_path;
      const detail = typeof path === 'string' ? `\n${path}` : '';
      emit(`${state} · ${name}${detail}`);
    } else if (step.step_type === 'checkpoint') emit(`Checkpoint · ${state}`);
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
