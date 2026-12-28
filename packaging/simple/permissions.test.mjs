import assert from 'node:assert/strict';
import { agyPolicy, sessionPolicy } from './permissions.mjs';

const allow = {action:'*', resource:'*', effect:'allow'};
const mode = rules => JSON.parse(agyPolicy(rules)).toolPermission;
assert.equal(mode([allow]), 'proceed-in-sandbox');
for (const rules of [null, [], [{...allow, action:'read'}], [allow, {...allow, effect:'ask'}]]) {
  assert.equal(mode(rules), 'request-review');
}
for (const rules of [{}, [null], [allow, {...allow, effect:'deny'}]]) {
  assert.throws(() => agyPolicy(rules), /blocked/);
}
const ctx = {session:{get: async () => ({id:'other', permissions:[allow]})}};
await assert.rejects(sessionPolicy(ctx, {sessionID:'current'}), /mismatch/);
await assert.rejects(sessionPolicy(ctx, {}), /missing/);
