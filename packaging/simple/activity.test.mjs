import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { readActivity, recoveryReason } from './activity.mjs';
import { agyPolicy } from './permissions.mjs';

const test = mkdtempSync(join(tmpdir(), 'agy-workspace '));
const saved = process.env.RCHAMBER_AGY_SETTINGS;
try {
  const file = join(test,'settings.json');
  process.env.RCHAMBER_AGY_SETTINGS = file;
  const prior = {ask:['command(*)'],deny:['write_file(/protected)']};
  writeFileSync(file,JSON.stringify({permissions:prior}));
  const policy = (mode,rules=[]) => JSON.parse(agyPolicy({mode,rules},undefined,true,test));
  const auto = policy('auto');
  assert.deepEqual(auto.permissions.ask,prior.ask);
  assert.deepEqual(auto.permissions.deny,prior.deny);
  assert.equal(auto.permissions.allow.length,1);
  assert.ok(auto.permissions.allow[0].endsWith(`/${test.split('/').pop()})`));
  assert.equal(policy('ask').permissions,undefined);
  assert.equal(policy('chat').permissions,undefined);
  assert.equal(policy('auto',[{effect:'ask'}]).permissions,undefined);
  assert.throws(()=>policy('auto',[{effect:'deny'}]));
  assert.throws(()=>agyPolicy([], 'auto',false,'/'));
  writeFileSync(file,'{');
  assert.throws(()=>policy('auto'));
  const deny = {event:'step_update',step_update:{state:'ERROR',step_type:'tool',tool_name:'write_file',
    tool_info:{parameters:{Path:'/private/folder/.gitignore'},error:{message:'permission check failed for write_file'}}}};
  const answer = response => ({event:'result',result:{status:'SUCCESS',response}});
  async function replay(...events) {
    const buffer = Buffer.from(events.map(x=>JSON.stringify(x)).join('\n'));
    return readActivity([buffer.subarray(0,7),buffer.subarray(7)],100000);
  }
  const failure = await replay(deny,answer(''));
  assert.match(failure.issue,/Permission denied: write_file · \.gitignore/);
  assert.ok(!failure.issue.includes('/private'));
  assert.match((await replay(deny,answer('partial'))).text,/permission denied[\s\S]*partial/i);
  assert.match((await replay(answer(''))).issue,/No final AGY answer/);
  assert.equal((await replay(answer('complete'))).text,'complete');
  const quota = {event:'result',result:{status:'ERROR',error:{code:'RESOURCE_EXHAUSTED'}}};
  const edit = {event:'step_update',step_update:{step_type:'tool',state:'DONE',tool_name:'write_file',tool_info:{parameters:{Path:'/home/test/work/a.rs',Content:'private'}}}};
  const command = {event:'step_update',step_update:{step_type:'tool',state:'DONE',tool_name:'run_command',tool_info:{parameters:{CommandLine:'cargo test --token=private'},output:'Command exited with code 0. 13 passed, 0 failed'}}};
  const partial = await replay(...Array(100).fill(edit),command,quota);
  assert.equal(partial.recovery,'QUOTA_EXHAUSTED');
  assert.equal(partial.journal.length,64);
  assert.match(partial.journal.at(-1),/cargo test.*exit 0.*13 passed/);
  assert.doesNotMatch(JSON.stringify(partial.journal),/private|\/home/);
  assert.equal((await replay(deny,quota)).recovery,undefined);
  assert.equal((await replay(answer('quota exceeded'))).recovery,undefined);
  for (const text of ['quota exceeded','HTTP 429','usage limit reached','insufficient credits','rate_limit_exceeded']) assert.equal(recoveryReason(text),'QUOTA_EXHAUSTED');
  assert.equal(recoveryReason('unauthenticated'),'AUTH_REQUIRED');
  assert.equal(recoveryReason('service unavailable'),'PROVIDER_UNAVAILABLE');
  for (const text of ['test failed','permission denied','user denied','cancelled','command exited 1']) assert.equal(recoveryReason(text),undefined);
} finally {
  if (saved === undefined) delete process.env.RCHAMBER_AGY_SETTINGS;
  else process.env.RCHAMBER_AGY_SETTINGS = saved;
  rmSync(test,{recursive:true,force:true});
}
