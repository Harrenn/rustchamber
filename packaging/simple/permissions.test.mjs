import assert from 'node:assert/strict';
import { agyPolicy, sessionPolicy } from './permissions.mjs';
import { evaluate } from './safety.mjs';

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
assert.equal(JSON.parse(agyPolicy([], 'auto')).agentMode,'auto');
for (const plan of [true,false]) {
  const policy = (rules,mode) => JSON.parse(agyPolicy(rules,mode,plan)).toolPermission;
  assert.equal(policy([], 'auto'),'always-proceed');
  assert.equal(policy([{...allow,effect:'ask'}], 'auto'),'request-review');
  assert.throws(()=>policy([{...allow,effect:'deny'}], 'auto'));
  for (const mode of ['ask','chat','jev','model:local/small',undefined]) {
    assert.notEqual(policy([],mode),'always-proceed');
  }
}
assert.equal(JSON.parse(agyPolicy({rules:[],mode:'auto'})).agentMode,undefined);
assert.equal(JSON.parse(agyPolicy([], 'chat')).toolPermission,'proceed-in-sandbox');
let reviews = 0;
async function check(mode,command,answer,effect='ask') {
  const event = {sessionID:'child', action:'shell', resources:[command],effect};
  const model = {providerID:'local',id:'chat'};
  const host = {
    session:{get:async ({sessionID:id})=>id==='child'?{id,parentID:'parent',model}:{id,metadata:{rchamberApproval:mode}}},
    experimental:{generate:{text:async ({model})=>{
      reviews++;
      assert.equal(model.id,mode==='chat'?'chat':'small');
      if (!answer) throw Error('offline');
      return {text:answer};
    }}}
  };
  await evaluate(host,event);
  return event.effect;
}
assert.equal(await check('auto','test',null,'deny'),'deny');
assert.equal(await check('auto','test'),'allow');
assert.equal(await check('ask','test'),'ask');
for (const cmd of ['git reset --hard','gh pr merge 17','cat .env','sudo ls','rm -rf folder']) {
  assert.equal(await check('chat',cmd,'routine'),'ask');
}
assert.equal(reviews,0);
assert.equal(await check('chat','git status','routine'),'allow');
assert.equal(await check('model:local/small','git status','routine'),'allow');
for (const answer of ['external', 'routine and unsafe', null]) {
  assert.equal(await check('chat','run build',answer),'ask');
}
assert.equal(reviews,5);
const parent = {id:'source',metadata:{rchamberContinuation:{source:'original'},rchamberApproval:'auto'}};
const child = {id:'child',parentID:parent.id};
const host = {session:{get:async({sessionID})=>sessionID===parent.id?parent:child}};
for (const sessionID of [parent.id,child.id]) await assert.rejects(sessionPolicy(host,{sessionID},{}),/continuation/);
