// Keep AGY's own deny/ask lists intact. Never accept policy from tool arguments.
export function agyPolicy(rules) {
  rules ??= [];
  if (!Array.isArray(rules) || rules.some(r => !['allow', 'ask'].includes(r?.effect))) {
    throw new Error('AGY blocked: session restrictions cannot be safely delegated.');
  }
  const allow = rules.length === 1 && rules[0].effect === 'allow' &&
    rules[0].action === '*' && rules[0].resource === '*';
  return JSON.stringify({toolPermission: allow ? 'proceed-in-sandbox' : 'request-review'});
}

export async function sessionPolicy(ctx, context) {
  const sessionID = context?.sessionID;
  if (!sessionID) throw new Error('AGY blocked: missing chat session.');
  const session = await ctx.session.get({sessionID});
  if (session?.id !== sessionID) throw new Error('AGY blocked: session mismatch.');
  return agyPolicy(session.permissions);
}
