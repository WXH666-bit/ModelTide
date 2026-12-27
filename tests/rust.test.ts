import {test} from 'node:test';
import assert from 'node:assert/strict';
import {once} from 'node:events';
import {spawn} from 'node:child_process';
import {mkdir,writeFile,appendFile,rename,mkdtemp,unlink,rm} from 'node:fs/promises';
import {join,resolve} from 'node:path';
import {setTimeout as wait} from 'node:timers/promises';
import {UsageStore} from './legacy/store';
import {request} from './protocol';
import {DatabaseSync} from 'node:sqlite';

test('v0.1.9 index, archive replay, missing originals, forks, partial lines and local calendar queries', async () => {
  const tmp = resolve('tests/tmp');
  await mkdir(tmp, {recursive:true});
  const dir=await mkdtemp(join(tmp,'compat-'));
  const data=join(dir,'data'), root=join(dir,'codex');
  const previous=process.env.MODELTIDE_DATA_DIR;
  process.env.MODELTIDE_DATA_DIR=data;
  const db=join(data,'usage.sqlite');
  const file=join(root,'sessions','parent.jsonl');
  const gone=join(root,'sessions','removed.jsonl');
  const start='2026-11-01T07:00:00.000Z';
  const meta=(id:string, parent?:string)=>({type:'session_meta',timestamp:parent?'2026-11-01T09:00:00Z':start,payload:{id,forked_from_id:parent}});
  const model=(name:string)=>({type:'turn_context',payload:{model:name}});
  const event=(hour:number,i:number)=>({type:'event_msg',timestamp:'2026-11-01T'+String(hour).padStart(2,'0')+':30:00Z',payload:{type:'token_count',info:{total_token_usage:{input_tokens:i,output_tokens:i/2,cached_input_tokens:i/2,reasoning_output_tokens:i/4}}}});
  const lines=(...items:unknown[])=>items.map(v=>JSON.stringify(v)).join('\n')+'\n';
  const log=lines(meta('父 "one"'),model('alpha'),event(8,100),event(8,100));
  const end=lines(event(9,200));
  const exe=resolve('target/release/ModelTide.exe');
  async function check(total:number){
    const child=spawn(exe,['--owner-pid='+process.pid],{env:{...process.env,MODELTIDE_CODEX_DIR:root},windowsHide:true});
    const exit=once(child,'exit');
    try{
      for(let i=0;i<100;i++){
        const health=await request('health').catch(()=>null);
        if (health && !health.indexing)break;
        await wait(50);
      }
      const params={range:'custom',start:'2026-11-01',end:'2026-11-01',timezone:'America/Los_Angeles'};
      const stats=await request('query',params);
      assert.equal(stats.summary.total,total);
      assert.deepEqual(stats.buckets.map((b:any)=>b.total),[total]);
      await assert.rejects(request('query',{...params,start:'2026-02-30'}));
      await assert.rejects(request('query',{...params,start:'2023-11-01'}));
      assert.equal((await request('query',{...params,model:'unknown-model'})).summary,null);
      await request('shutdown',{ownerPid:process.pid});
      await exit;
    }finally{if(child.exitCode===null)child.kill();}
  }
  try{
    await mkdir(join(root,'sessions'),{recursive:true});await mkdir(join(root,'archived_sessions'));
    await mkdir(data);
    await writeFile(file,log+end.slice(0,40));
    await writeFile(gone,lines(meta('gone'),model('old'),event(8,40)));
    const old=new UsageStore(root,db);
    await old.scan();await old.close();
    await unlink(gone);
    await appendFile(file,end.slice(40));
    await writeFile(join(root,'sessions','fork.jsonl'),lines(meta('fork','parent'),model('alpha'),event(8,100),model('beta'),event(10,140)));
    await check(420);
    await rename(file,join(root,'archived_sessions','parent.jsonl'));
    await check(420);
    const index=new DatabaseSync(db,{readOnly:true});
    try{
      assert.equal(index.prepare('SELECT count(*) n FROM events').get()?.n,4);
      assert.equal(index.prepare('SELECT count(*) n FROM issues').get()?.n,0);
    }finally{index.close();}
  }finally{
    if(previous===undefined)delete process.env.MODELTIDE_DATA_DIR;else process.env.MODELTIDE_DATA_DIR=previous;
    await rm(dir,{recursive:true,force:true});
  }
});
