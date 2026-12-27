// Run with Node 24 or newer. Exercise the actual schema with an in-memory database.
import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {test} from 'node:test';
import worker,{valid} from './index.mjs';

const sql=new DatabaseSync(':memory:');
sql.exec(readFileSync(new URL('./drizzle/0001_reports.sql',import.meta.url),'utf8'));
const DB={
  prepare(query){
    const stmt=sql.prepare(query);
    return {args:[],bind(...args){this.args=args;return this},
      run(){return stmt.columns().length?{results:stmt.all(...this.args)}:{meta:stmt.run(...this.args)}}};
  },
  batch(ops){return ops.map(op=>op.run())}
};
const owner={'oai-authenticated-user-id':'owner','oai-authenticated-user-email':'owner@example.test'};
const env={DB,OWNER_EMAIL:owner['oai-authenticated-user-email']};
const request=(path,params={})=>worker.fetch(new Request('https://example.test/'+path,params),env,{});
const report={build:"powered-v3",id:"ab".repeat(16),route:"powered-v1",mode:"quick",graphics:"low",vsync:"AutoNoVsync",
 hardware:{cpu:"Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz",graphics_adapters:["Integrated"],windows_build:"22631",ram_gib:8},
 results:[{stage:"50",width:1280,height:720,active_machines:50,ticks:600,units:30,seconds:30,steps_per_second:20,engine_fps:59,low_1_fps:31,worst_ms:48,peak_working_set_mib:345}]};
const send=(p,consent=true)=>{
 const body=JSON.stringify(p);
 return request('v3/reports',{method:'POST',body,headers:{'content-type':'application/json','content-length':String(Buffer.byteLength(body)),'X-Solfall-Consent':consent?'send-v3':''}});
};
const read=async()=> (await request('results',{headers:owner})).json();
test('Reject private fields, invalid stage counts, incomplete runs and no consent',async()=>{
 assert.ok(valid(report));
 for(const cpu of ['C:\\user','private@example.test','line\nbreak'])assert.ok(!valid({...report,hardware:{...report.hardware,cpu}}));
 for(const patch of [{ip:"x"},{mode:"extreme"},{mode:'hidden-test'},{results:[{...report.results[0],ticks:1}]},{hardware:{...report.hardware,name:'x'}}]){
  assert.equal((await send({...report,...patch})).status,422);
 }
 assert.equal((await send(report,false)).status,403);
 assert.deepEqual(await read(),[]);
});
test('One stored result per run and no non-owner reads or deletes',async()=>{
 for(let i=0;i<2;i++)assert.deepEqual(await (await send(report)).json(),{accepted:report.id});
 assert.equal((await send({...report,hardware:{...report.hardware,ram_gib:32}})).status,409);
 for(const headers of [{},{...owner,'oai-authenticated-user-email':'other@example.test'}]){
  assert.equal((await request('results',{headers})).status,403);
  assert.equal((await request('results/'+report.id,{method:'DELETE',headers:{...headers,'X-Solfall-Action':'delete'}})).status,403);
 }
 const rows=await read();assert.equal(rows.length,1);
 delete rows[0].received;assert.deepEqual(rows[0],report);
 assert.equal((await request('results/'+report.id,{method:'DELETE',headers:{...owner,'X-Solfall-Action':'delete'}})).status,200);
 assert.deepEqual(await read(),[]);
});
test('Expiry and burst cap',async()=>{
 for(let i=0;i<30;i++)assert.equal((await send({...report,id:String(i).padStart(32,'0')})).status,200);
 assert.equal((await send(report)).status,429);
 sql.exec('UPDATE reports SET received=unixepoch()-7776001');
 assert.deepEqual(await read(),[]);
});

test('Full and extreme routes include a non-producing valley and exact outputs',async()=>{
 const results=[
  ['valley',30,0,0],['workshop',30,3,6],['50',30,50,30],
  ['250',45,250,250],['1000',45,1000,1000],['5000',30,5000,3000]
 ].map(([stage,seconds,active_machines,units])=>({
  ...report.results[0],stage,seconds,active_machines,units,
  ticks:active_machines?seconds*20:0,steps_per_second:active_machines?20:null
 }));
 assert.ok(valid({...report,mode:'full',results:results.slice(0,5)}));
 assert.ok(valid({...report,mode:'extreme',results}));
 results[0].steps_per_second=20;
 assert.ok(!valid({...report,mode:'extreme',results}));
});
