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
