import {readLive} from './live.mjs';
const events=[];
const step = data => ({event:'step_update',step_update:data});
async function* chunks() {
  for (const event of [{event:'init'},step({step_type:'user_input',text_delta:'hidden'}),step({step_type:'agent_response',step_index:1,text_delta:'Hé'}),step({step_type:'agent_response',step_index:1,state:'DONE',text_delta:'llo'}),step({step_type:'tool',tool_name:'read',tool_info:{parameters:{path:'file.rs',secret:'hidden'},output:'hidden'}})]) {
    for (const byte of new TextEncoder().encode(JSON.stringify(event)+'\n')) yield Uint8Array.of(byte);
  }
  if (!events.includes('Text #1 · Héllo') || events.join('').includes('hidden') || !events.at(-1).includes('file.rs')) throw Error('missing or unsafe live events');
  yield new TextEncoder().encode(JSON.stringify({event:'result',result:{status:'SUCCESS',response:'done'}}));
}
const result=await readLive(chunks(),1000,v=>v,v=>events.push(v));
if (result.text!=='done') throw Error('missing final answer');
for (const data of ['{}','{"event":"result","result":{"status":"SUCCESS","finished_reason":"interrupted","response":"partial"}}']) {
  if (!(await readLive([new TextEncoder().encode(data)],1000,v=>v)).failed) throw Error('accepted incomplete result');
}
console.log('PASS: live events before exit, split UTF-8, private fields excluded, interrupted responses rejected');
const flood = [];
const tool = step({step_index:17,step_type:'tool', tool_name:'run_command',state:'ACTIVE',tool_info:{parameters:{CommandLine:'cargo test --token privatevalue',path:'.env'},output:'privatevalue\n12 passed; 0 failed'}});
const bytes = new TextEncoder().encode(JSON.stringify(tool)+'\n');
const done = step({...tool.step_update,state:'DONE',duration_seconds:1.2});
const end = new TextEncoder().encode([done,{event:'result',result:{status:'SUCCESS',response:'OK'}}].map(x=>JSON.stringify(x)).join('\n'));
const noisy=await readLive([...Array(2000).fill(bytes),end],1000,v=>v,v=>flood.push(v));
if (noisy.text!=='OK' || flood.length!==2 || flood.some(x=>x.includes('privatevalue')||x.includes('.env')) || !flood[1].includes('12 passed; 0 failed') || !flood[1].includes('$ cargo test …')) throw Error('tool flood or redaction failure');
console.log('PASS: 2,000 repeated updates reduced to start and finish; safe command and result retained');
