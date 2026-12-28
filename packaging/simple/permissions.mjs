import { policyFor } from './safety.mjs';
import { readFileSync, realpathSync } from 'node:fs';
import { isAbsolute, dirname } from 'node:path';

function workspaceGrant(directory) {
  if (!directory || !isAbsolute(directory)) throw Error('AGY blocked: missing workspace.');
  const root = realpathSync(directory);
  const settings = process.env.RCHAMBER_AGY_SETTINGS;
  const accountHome = settings && dirname(dirname(dirname(settings)));
  if (root === '/' || root === accountHome || root === process.env.HOME) {
    throw Error('AGY blocked: select a specific project directory.');
  }
  // --settings may replace lists. Preserve the account's existing restrictions.
  let prior = {};
  if (settings) {
    try { prior = JSON.parse(readFileSync(settings,'utf8')).permissions ?? {}; }
    catch (e) { if (e.code !== 'ENOENT') throw Error('AGY blocked: cannot read CLI permission settings.'); }
  }
  if (!prior || typeof prior !== 'object' || Array.isArray(prior) || ['allow','deny','ask'].some(k=>k in prior && !Array.isArray(prior[k]))) {
    throw Error('AGY blocked: invalid CLI permission settings.');
  }
  // Do not interpolate a path with rule syntax. Native YOLO still applies.
  if (/[()*?\[\]\x00-\x1f]/.test(root)) return undefined;
  return {...prior, allow:[...new Set([...(prior.allow || []),`write_file(${root})`])]};
}

// Keep AGY's own deny/ask lists intact. Never accept policy from tool arguments.
export function agyPolicy(rules, mode, plan = false, directory) {
  if (rules && Object.hasOwn(rules,'rules')) {
    mode = rules.mode;
    rules = rules.rules;
    plan = true;
  }
  rules ??= [];
  if (!Array.isArray(rules) || rules.some(r => !['allow', 'ask'].includes(r?.effect))) {
    throw new Error('AGY blocked: session restrictions cannot be safely delegated.');
  }
  const allow = rules.length === 1 && rules[0].effect === 'allow' &&
    rules[0].action === '*' && rules[0].resource === '*';
  const automatic = mode === 'auto' && !rules.some(r=>r.effect === 'ask');
  const safety = mode === 'chat' || mode === 'jev' || mode?.startsWith('model:');
  return JSON.stringify({toolPermission: automatic ? 'always-proceed' : allow || (safety && !rules.some(r=>r.effect==='ask')) ? 'proceed-in-sandbox' : 'request-review',
    ...(automatic && directory && {permissions:workspaceGrant(directory)}),
    ...(!plan && {agentMode:automatic ? 'auto' : ''})});
}

async function checkOrigin(ctx, session) {
  for (let depth=0;depth<32;depth++) {
    if (session.metadata?.rchamberContinuation) throw new Error('AGY blocked: this continuation uses the selected chat model and Normal workers only.');
    if (!session.parentID) return;
    const id = session.parentID;
    session = await ctx.session.get({sessionID:id});
    if (session?.id !== id) break;
    if (session.permissions?.some(r=>r.effect==='deny' || r.effect==='ask')) throw Error('AGY blocked: parent session restrictions require review.');
  }
  throw Error('AGY blocked: cannot verify parent session.');
}

export async function sessionPolicy(ctx, context, args) {
  const sessionID = context?.sessionID;
  if (!sessionID) throw new Error('AGY blocked: missing chat session.');
  const session = await ctx.session.get({sessionID});
  if (session?.id !== sessionID) throw new Error('AGY blocked: session mismatch.');
  await checkOrigin(ctx,session);
  const mode = await policyFor(ctx,session);
  const directory = session.location?.directory;
  const policy = agyPolicy(session.permissions, mode, false, directory);
  await ctx.permission.assert({sessionID, agent:context.agent, action:'agy_delegate',
    resources:[`${args.model || args.tier || 'AGY'} · ${args.dir || session.location?.directory || 'workspace'} · ${args.prompt}`],
    save:[], source:{type:'tool',messageID:context.messageID,id:context.id}});
  const current = await ctx.session.get({sessionID});
  if (current) await checkOrigin(ctx,current);
  if (current?.id !== sessionID || await policyFor(ctx,current) !== mode || agyPolicy(current.permissions,mode,false,current.location?.directory) !== policy) {
    throw Error('AGY blocked: chat permissions changed. Retry the request.');
  }
  return policy;
}
