import { spawn } from 'node:child_process';
import { createServer } from 'node:net';
import { once } from 'node:events';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from 'playwright';

export async function openDetails(appRoot, env, owner) {
  // Explicitly opt the isolated WebView2 test profile into loopback debugging.
  if (!env.MODELTIDE_DATA_DIR || env.MODELTIDE_TEST_STANDALONE !== '1') throw Error('Requires isolated settings');
  const socket = createServer().listen(0, '127.0.0.1');
  await once(socket, 'listening');
  const port = socket.address().port;
  socket.close();
  await once(socket, 'close');
  const args = owner ? ['--widget-owner='+owner] : [];
  const child = spawn(join(appRoot, 'ModelTide-Details.exe'), args, {
    env: {...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-port='+port},
    stdio: ['ignore','inherit','inherit'], windowsHide:true
  });
  const exit = once(child, 'exit');
  const endpoint = 'http://127.0.0.1:'+port;
  let browser;
  try {
    for(let i=0;i<120;i++){
      if(child.exitCode!==null) throw Error('Details exited during launch: '+child.exitCode);
      const pages=await fetch(endpoint+'/json/list').then(r=>r.json()).catch(()=>[]);
      if(pages.some(p=>p.url.startsWith('https://modeltide.local/')))break;
      await sleep(150);
    }
    browser = await chromium.connectOverCDP(endpoint, {timeout:10000});
    const context=browser.contexts()[0];
    const page=context.pages().find(p=>p.url().startsWith('https://modeltide.local/'));
    if(!page)throw Error('Missing local WebView2 page');
    page.setDefaultTimeout(9000);
    return {
      page, context, pid:child.pid,
      async waitForExit() {
        const [code] = await Promise.race([exit,sleep(8000,null,{ref:false}).then(()=>{throw Error('Details did not exit')})]);
        if(code!==0)throw Error('Details failed: '+code);
      },
      async close(){
        await browser.close().catch(()=>{});
        if(child.exitCode===null)child.kill();
      }
    };
  }catch(e){await browser?.close();child.kill();throw e;}
}
