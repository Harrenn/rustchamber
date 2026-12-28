import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { readActivity } from './activity.mjs';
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
    return readActivity([buffer.subarray(0,7),buffer.subarray(7)],100000,'ses_test');
  }
  const failure = await replay(deny,answer(''));
  assert.match(failure.issue,/Permission denied: write_file · \.gitignore/);
  assert.ok(!failure.issue.includes('/private'));
  assert.match((await replay(deny,answer('partial'))).text,/permission denied[\s\S]*partial/i);
  assert.match((await replay(answer(''))).issue,/No final AGY answer/);
  assert.equal((await replay(answer('complete'))).text,'complete');
} finally {
  if (saved === undefined) delete process.env.RCHAMBER_AGY_SETTINGS;
  else process.env.RCHAMBER_AGY_SETTINGS = saved;
  rmSync(test,{recursive:true,force:true});
}
