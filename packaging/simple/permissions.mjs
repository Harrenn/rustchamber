import { policyFor } from './safety.mjs';

// Keep AGY's own deny/ask lists intact. Never accept policy from tool arguments.
export function agyPolicy(rules, mode, plan = false) {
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
  return JSON.stringify({toolPermission: automatic || allow || (safety && !rules.some(r=>r.effect==='ask')) ? 'proceed-in-sandbox' : 'request-review',
    ...(!plan && {agentMode:automatic ? 'auto' : ''})});
}

export async function sessionPolicy(ctx, context, args) {
  const sessionID = context?.sessionID;
  if (!sessionID) throw new Error('AGY blocked: missing chat session.');
  const session = await ctx.session.get({sessionID});
  if (session?.id !== sessionID) throw new Error('AGY blocked: session mismatch.');
  const mode = await policyFor(ctx,session);
  const policy = agyPolicy(session.permissions, mode);
  await ctx.permission.assert({sessionID, agent:context.agent, action:'agy_delegate',
    resources:[`${args.model || args.tier || 'AGY'} · ${args.dir || session.location?.directory || 'workspace'} · ${args.prompt}`],
    save:[], source:{type:'tool',messageID:context.messageID,id:context.id}});
  const current = await ctx.session.get({sessionID});
  if (current?.id !== sessionID || await policyFor(ctx,current) !== mode || agyPolicy(current.permissions,mode) !== policy) {
    throw Error('AGY blocked: chat permissions changed. Retry the request.');
  }
  return policy;
}
