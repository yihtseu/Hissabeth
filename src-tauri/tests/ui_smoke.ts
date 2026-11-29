// Real Vue production bundle + Rust engine, using an injected Tauri invoke test bridge.
// This exercises frontend behavior without claiming native WebKit coverage.
import { chromium, expect } from '@playwright/test';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { createConnection } from 'node:net';
import { readFile, writeFile, mkdir, unlink, rmdir } from 'node:fs/promises';
import { dirname, resolve, extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';
import { defaultPreferences } from './ui_preferences';
let preferencesSnapshot = {preferences:{...structuredClone(defaultPreferences),locale:'en-US'},revision:0};
const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const target = resolve(root, 'src-tauri/target');
const workspace = resolve(target, 'ui-workspace');
const executable = resolve(target, 'debug/hissabeth');
await mkdir(workspace, { recursive: true });
for (const filename of ['endpoint.json', 'system.json']) await unlink(resolve(workspace, filename)).catch(() => {});
// Vendor catalogs are not bundled: install the SCHOTT test fixture the way the Glass Catalogs window records an import.
await mkdir(resolve(workspace, 'glass'), { recursive: true });
await writeFile(resolve(workspace, 'glass/SCHOTT.agf'), await readFile(resolve(root, 'src-tauri/tests/fixtures/glass/SCHOTT.agf')));
await writeFile(resolve(workspace, 'glass/catalogs.json'), JSON.stringify({ dismissed: true, catalogs: { SCHOTT: { origin: { file: { name: 'SCHOTT.agf' } }, installed_at: 0, glasses: 0 } } }));
const recoveryStart=process.argv.includes('--workspace-recovery')||process.argv.includes('--project-current-entry-recovery');
if(recoveryStart) await writeFile(resolve(workspace,'system.json'),'{ invalid startup project\n');
let engine!: import('node:child_process').ChildProcess;
async function startEngine() {
  engine = spawn(executable, ['--engine'], { env: { ...process.env, HISSABETH_DATA_DIR: workspace }, stdio: ['ignore', 'ignore', 'pipe'] });
  let errors = '';
  engine.stderr!.on('data', (chunk) => { errors += chunk; });
  for (let i = 0; i < 100; i++) {
    if (engine.exitCode !== null) throw new Error(errors);
    try { JSON.parse(await readFile(resolve(workspace, 'endpoint.json'), 'utf8')); return; } catch {}
    await new Promise((r) => setTimeout(r, 50));
  }
  throw new Error('Engine did not start');
}
await startEngine();
let id = 0;
async function optical(name: string, args: any = {}) {
  const endpoint = JSON.parse(await readFile(resolve(workspace, 'endpoint.json'), 'utf8'));
  const [host, port] = endpoint.address.split(':');
  return new Promise<any>((resolveResult, reject) => {
    const socket = createConnection({ host, port: Number(port) });
    socket.setTimeout(15000);
    socket.on('timeout', () => { socket.destroy(); reject(new Error('Optical invocation timeout')); });
    socket.on('error', reject);
    let response = '';
    socket.on('data', (chunk) => {
      response += chunk;
      if (!response.includes('\n')) return;
      socket.end();
      const result = JSON.parse(response.split('\n')[0]);
      if (result.error) { reject(new Error(result.error.message)); return; }
      if (result.result.isError) { reject(new Error(result.result.content[0].text)); return; }
      resolveResult(JSON.parse(result.result.content[0].text));
    });
    socket.on('connect', () => socket.write(JSON.stringify({ token: endpoint.token, request: { jsonrpc: '2.0', id: ++id, method: 'tools/call', params: { name, arguments: args } } }) + '\n'));
  });
}
// Normal-flow fixtures start with a chosen new system when a previous recovery test left preserved files.
if(!recoveryStart) {
  const status=await optical('workspace_status');
  if(status.state==='recovery') {
    assert.equal(status.source_text,null);assert.equal(status.source_bytes,0);
    await optical('workspace_recover',{revision:status.revision,source:{kind:'default'}});
  }
}
const csp: string = JSON.parse(await readFile(resolve(root, 'src-tauri/tauri.conf.json'), 'utf8')).app.security.csp;
const server = createServer(async (req, res) => {
  try {
    const pathname = new URL(req.url ?? '/', 'http://localhost').pathname;
    if(pathname === '/favicon.ico'){res.writeHead(204).end();return;}
    const file = resolve(root, 'dist', pathname === '/' ? 'index.html' : pathname.slice(1));
    if (!file.startsWith(resolve(root, 'dist') + '/')) { res.writeHead(403).end(); return; }
    const mime = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml' };
    res.setHeader('Content-Type', mime[extname(file) as keyof typeof mime] || 'application/octet-stream');
    // Serve the shipped Content-Security-Policy so a violation fails the run as a console error.
    if(extname(file)==='.html' && !process.env.NO_CSP) res.setHeader('Content-Security-Policy', csp);
    res.end(await readFile(file));
  } catch { res.writeHead(404).end(); }
});
await new Promise<void>((r) => server.listen(0, '127.0.0.1', () => r()));
const browser = await chromium.launch({ headless: true });
const errors: string[] = [];
let page!: import('@playwright/test').Page;
let holdUiReads = false;
let failRefreshAfter = '';
let failUiRead = false;
let freezeAfterRevision: number | null = null;
let holdWriteReply = '';
let writeReplyHeld = false;
let releaseWriteReply: ((value?: unknown) => void) | null = null;
const heldReads: ((value?: unknown) => void)[] = [];
const uiCalls = new Map();
const uiRequests: any[] = [];
const uiResults: any[] = [];
let analysisGate: { stage: string; name: string } | null = null;
let gatedAnalysis: { name: string; args: any } | null = null;
let releaseGatedAnalysis: ((value?: unknown) => void) | null = null;
let dispatchingUiReads = 0;
function resumeAnalysis() {
  const resume = releaseGatedAnalysis;
  releaseGatedAnalysis = null;
  if (resume) resume();
}
async function gateAnalysis(stage: string, name: string, args: any) {
  if (analysisGate?.stage !== stage || analysisGate?.name !== name) return;
  analysisGate = null;
  gatedAnalysis = { name, args: structuredClone(args) };
  await new Promise((resume) => { releaseGatedAnalysis = resume; });
  gatedAnalysis = null;
}
const lastUiResult = (name: string) => uiResults.findLast((r) => r.name === name)?.result;
function resumeUiReads() {
  holdUiReads = false;
  for (const resume of heldReads.splice(0)) resume();
}
function resumeUiWrite() {
  const resume = releaseWriteReply;
  releaseWriteReply = null;
  if (resume) resume();
}
try {
  page = await browser.newPage({ viewport: { width: process.argv.includes('--spot-aspect') ? 2600 : 1440, height: 1000 } });
  page.setDefaultTimeout(10000);
  page.on('console', (message) => { if(message.type()==='error'){errors.push(message.text());console.error(message.text());} });
  page.on('pageerror', (e) => { errors.push(e.message); console.error('Browser error:', e.message); });
  await page.exposeFunction('__opticalInvoke', async (command: string, args: any) => {
    if (command === 'optical_call') {
      if (args.name === 'system_get') {
        if (failUiRead) {
          failUiRead = false;
          holdUiReads = true;
          throw new Error('Injected post-commit refresh failure');
        }
        if (holdUiReads) await new Promise((resume) => heldReads.push(resume));
      }
      uiRequests.push({ name: args.name, args: structuredClone(args.args) });
      await gateAnalysis('before', args.name, args.args);
      if (args.name === 'system_get') dispatchingUiReads++;
      let result;
      try { result = await optical(args.name, args.args); }
      finally { if (args.name === 'system_get') dispatchingUiReads--; }
      uiResults.push({ name: args.name, args: structuredClone(args.args), result: structuredClone(result) });
      await gateAnalysis('after', args.name, args.args);
      uiCalls.set(args.name, (uiCalls.get(args.name) || 0) + 1);
      if (args.name === holdWriteReply) {
        holdWriteReply = '';
        writeReplyHeld = true;
        await new Promise((resume) => { releaseWriteReply = resume; });
        writeReplyHeld = false;
      }
      if (args.name === failRefreshAfter) {
        failRefreshAfter = '';
        failUiRead = true;
      }
      if (args.name === 'system_get' && freezeAfterRevision !== null && result.revision > freezeAfterRevision) {
        holdUiReads = true;
        freezeAfterRevision = null;
      }
      return result;
    }
    if (command === 'get_preferences') return structuredClone(preferencesSnapshot);
    if (command === 'set_preferences') return preferencesSnapshot = {preferences:structuredClone(args.preferences),revision:preferencesSnapshot.revision+1};
    if (command === 'plugin:event|listen') return args.handler;
    if (command === 'plugin:event|unlisten' || command === 'open_settings') return;
    if (command === 'detect_agents') return [];
    if (command === 'configure_agents') return [];
    if (command === 'chat_runtime') return { node: '/node', agents: [] };
    if (command === 'chat_history') return { conversations: [], activeId: null, activeConversationId: null };
    if (command === 'chat_models') return [];
    throw new Error('Unexpected Tauri command: ' + command);
  });
  await page.addInitScript(() => { globalThis.isTauri = true; let callbackId=0; window.__TAURI_INTERNALS__ = { invoke: (command: string, args: any) => window.__opticalInvoke(command, args),transformCallback:()=>++callbackId,unregisterCallback:()=>{} }; window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}}; });
  if(process.argv.includes('--project-exchange')) await page.addInitScript(()=>{
    const original=File.prototype.arrayBuffer;
    globalThis.__heldProjectFiles=[];globalThis.__holdProjectFiles=[];
    File.prototype.arrayBuffer=function(){
      if(!globalThis.__holdProjectFiles.includes(this.name)) return original.call(this);
      const file=this;
      return new Promise((resolve,reject)=>globalThis.__heldProjectFiles.push({name:file.name,release:()=>original.call(file).then(resolve,reject)}));
    };
  });
  await page.goto(`http://127.0.0.1:${(server.address() as import('node:net').AddressInfo).port}`);
  // Import / Export opens only as a modal dialog from the File menu; closing it unmounts the panel.
  const exchangeDialog=()=>page.getByRole('dialog',{name:'Import / Export',exact:true});
  async function openExchange(){
    await page.getByRole('menuitem',{name:'File',exact:true}).click();
    await page.getByRole('menuitem',{name:'Import / Export…',exact:true}).click();
    await expect(exchangeDialog()).toBeVisible();
  }
  async function closeExchange(){await page.keyboard.press('Escape');await expect(exchangeDialog()).toHaveCount(0);}
  // Analysis kinds are radio cards grouped under category pills; open the category that holds the kind, then pick it.
  async function pickAnalysis(kind: string){const card=page.locator(`#an-kind-${kind}`);if(!await card.count())for(const pill of await page.locator('.kind-categories button').all()){await pill.click();if(await card.count())break;}await card.click();await expect(card).toHaveAttribute('aria-checked','true');}
  async function tab(name: string){if(await exchangeDialog().count())await closeExchange();await page.locator('.view-list').getByRole('tab',{name,exact:true}).click();}
  // The JSON prescription view is gone: the draft is renamed and read back through the Edit tab's Name field.
  const nameField=()=>page.getByRole('textbox',{name:'Name',exact:true});
  async function renameDraft(name: string){await tab('Edit');await nameField().fill(name);}
  if(recoveryStart) {
    await expect(page.locator('.view-heading').getByRole('status')).toContainText(/Workspace recovery/);
    await expect(page.locator('.view-heading .status-dot.offline')).toHaveCount(0);
  } else await expect(page.getByText('Engine connected', { exact: true })).toBeVisible();
  if(!recoveryStart) await expect(page.getByRole('img').first()).toBeVisible();
  if (process.argv.includes('--project-current-entry-recovery')) {
    await expect(page.locator('.view-heading').getByRole('status')).toHaveText('Engine connected · Workspace recovery');
    await expect(page.getByRole('region',{name:'Workspace recovery',exact:true})).toBeVisible();
    await expect(page.getByRole('button',{name:'New system',exact:true})).toHaveCount(0);
    assert.equal(uiRequests.filter(r=>r.name==='project_new').length,0);
    assert.deepEqual(errors,[]);
    console.log('PASS: latest App recovery status string, connected recovery entry and hidden ready-project actions');
  } else
  if (process.argv.includes('--accessible-names')) {
    // Screen readers list tabs and named containers by role and name: on every view, no two may read the same.
    const ROLES=new Set(['tab','tablist','toolbar','menubar','navigation','region','group','radiogroup','dialog','form','complementary','search','listbox','tree','grid','table']);
    const views=await page.locator('.view-list').getByRole('tab').allInnerTexts();
    assert.ok(views.length>5,'view tabs');
    const repeats:string[]=[];
    for(const view of views.map((v)=>v.trim())){
      await tab(view);
      await expect(page.locator('#workspace-panel h1')).toHaveText(view);
      await page.waitForTimeout(300);
      const seen=new Map<string,number>();
      for(const m of (await page.locator('body').ariaSnapshot()).matchAll(/^\s*- (\w+) "((?:[^"\\]|\\.)*)"/gm))
        // Tabs repeat only against tabs; containers of any role must not share a name with each other.
        if(ROLES.has(m[1]!)){const key=m[1]==='tab'?`tab "${m[2]}"`:`"${m[2]}"`;seen.set(key,(seen.get(key)??0)+1);}
      for(const [name,count] of seen) if(count>1) repeats.push(`${view}: ${name} ×${count}`);
    }
    assert.deepEqual(repeats,[]);
    assert.deepEqual(errors,[]);
    console.log(`PASS: unique tab and container accessible names on all ${views.length} views`);
  } else
  if (process.argv.includes('--project-current-entry')) {
    await openExchange();
    const create=page.getByRole('button',{name:'New system',exact:true});
    await create.click();await expect(page.getByRole('group',{name:'Create a blank system?',exact:true})).toBeVisible();
    await page.getByRole('button',{name:'Cancel new system',exact:true}).click();
    assert.equal(uiRequests.filter(r=>r.name==='project_new').length,0);
    const before=await optical('system_get');
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    await expect(page.getByRole('button',{name:'Download file',exact:true})).toBeEnabled();
    assert.equal(lastUiResult('project_export').revision,before.revision);
    assert.equal(JSON.parse(await page.getByRole('textbox',{name:'Project text',exact:true}).inputValue()).name,before.system.name);
    assert.deepEqual(errors,[]);
    console.log('PASS: latest formatted App project props/confirmation/cancel/export entry with current saved revision');
  } else
  if (process.argv.includes('--blank-paraxial')) {
    await openExchange();
    await page.getByRole('button',{name:'New system',exact:true}).click();
    await page.getByRole('button',{name:'Create blank system',exact:true}).click();
    await expect(page.locator('#ie-status')).toContainText('Created a blank system');
    await expect(page.locator('.doc-inline strong')).toHaveText('Untitled system');
    const blank=await optical('system_get');
    await expect.poll(()=>lastUiResult('paraxial')?.revision).toBe(blank.revision);
    assert.equal(lastUiResult('paraxial').image_distance,null);
    await tab('Optical layout');
    const metrics=page.locator('.metrics');
    const opticalErrors=page.locator('main').getByRole('alert').filter({hasText:/\S/});
    await expect(metrics).toBeVisible();
    for(const name of ['Effective focal length','Back focal length','Working f-number']) {
      await expect(metrics.locator('div').filter({has:page.getByText(name,{exact:true})}).locator('dd')).toContainText('—');
    }
    await expect(opticalErrors).toHaveCount(0);
    await page.reload();
    await expect(page.locator('.doc-inline strong')).toHaveText('Untitled system');
    await expect(metrics).toBeVisible();
    await expect(opticalErrors).toHaveCount(0);
    engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(metrics).toBeVisible();
    assert.deepEqual((await optical('system_get')).system,blank.system);
    await expect(opticalErrors).toHaveCount(0);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('textbox',{name:'Name',exact:true}).fill('Blank system edited');
    await page.getByRole('spinbutton',{name:'Surface 1 radius',exact:true}).fill('50');
    await page.getByRole('spinbutton',{name:'Surface 1 thickness',exact:true}).fill('100');
    await page.getByLabel('Surface 1 material',{exact:true}).fill('N-BK7_SCHOTT');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=> (await optical('system_get')).system.name).toBe('Blank system edited');
    await expect.poll(()=>lastUiResult('paraxial')?.efl).toBeGreaterThan(0);
    await expect(opticalErrors).toHaveCount(0);
    assert.equal(uiRequests.filter(r=>r.name==='project_new').length,1);
    assert.deepEqual(errors,[]);
    await page.screenshot({path:resolve(target,'blank-paraxial-edited.png'),fullPage:true});
    console.log('PASS: actual blank creation, nullable first-order metrics without alerts, page refresh, saved blank broker restart, and normal surface/material edits with finite first-order results');
  } else
  if (process.argv.includes('--project-lifecycle')) {
    let current=await optical('system_get');
    await openExchange();
    const newButton=page.getByRole('button',{name:'New system',exact:true});
    const confirm=page.getByRole('group',{name:'Create a blank system?',exact:true});
    const create=page.getByRole('button',{name:'Create blank system',exact:true});
    const calls=()=>uiRequests.filter(r=>r.name==='project_new').length;
    await newButton.click();await expect(confirm).toBeVisible();assert.equal(calls(),0);
    await page.getByRole('button',{name:'Cancel new system',exact:true}).click();
    await expect(confirm).toHaveCount(0);await expect(newButton).toBeFocused();assert.equal(calls(),0);
    assert.deepEqual(await optical('system_get'),current);
    await renameDraft('Unapplied project');
    await openExchange();
    await expect(newButton).toBeDisabled();
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    const text=page.getByRole('textbox',{name:'Project text',exact:true});
    await expect.poll(async()=>{try{return JSON.parse(await text.inputValue()).name;}catch{return null;}}).toBe(current.system.name);
    const download=page.waitForEvent('download');await page.getByRole('button',{name:'Download file',exact:true}).click();
    let artifact=await download;assert.equal(await readFile(await artifact.path(),'utf8'),await text.inputValue());
    assert.equal(artifact.suggestedFilename(),'BK7_singlet.hissabeth.json');
    await closeExchange();await page.getByRole('button',{name:'Revert',exact:true}).click();await openExchange();await expect(newButton).toBeEnabled();
    await newButton.click();
    const changed=structuredClone(current.system);changed.name='Externally changed project';
    const updated=await optical('system_set',{system:changed,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(updated.revision);
    await expect(confirm).toHaveCount(0);assert.equal(calls(),0);current=await optical('system_get');
    // Failed persistence leaves the saved project and exchange text intact.
    const keptText=await text.inputValue();const bytes=await readFile(resolve(workspace,'system.json'));
    await mkdir(resolve(workspace,'system.pending'));
    try {
      await newButton.click();await create.click();
      await expect(page.locator('#ie-error')).toContainText('Creating a blank system failed');
      await expect(newButton).toBeEnabled();assert.equal(calls(),1);
      assert.deepEqual(await optical('system_get'),current);assert.deepEqual(await readFile(resolve(workspace,'system.json')),bytes);
      assert.equal(await text.inputValue(),keptText);
    } finally { await rmdir(resolve(workspace,'system.pending')); }
    // A confirmed creation whose refresh fails cannot be repeated.
    await newButton.click();failRefreshAfter='project_new';await create.click();
    // The workbench banner sits behind the modal; the dialog repeats the pending refresh itself.
    const pending=exchangeDialog().getByText('The last change was saved but the view has not refreshed yet. Wait for it before another operation.',{exact:true});
    await expect(pending).toBeVisible();await expect(newButton).toBeDisabled();
    await expect(page.locator('#ie-status')).toContainText('Created a blank system');
    assert.equal(calls(),2);
    const blank=await optical('system_get');assert.equal(blank.system.surfaces.length,1);assert.equal(blank.system.name,'Untitled system');
    assert.equal(blank.revision,current.revision+1);assert.deepEqual(blank.system.custom_glasses,[]);
    assert.equal(blank.system.surfaces[0].thickness,0);assert.equal(blank.system.object_distance,null);
    resumeUiReads();await expect(pending).toHaveCount(0);
    await expect(page.locator('.doc-inline strong')).toHaveText('Untitled system');assert.equal(calls(),2);
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    await expect.poll(async()=>{try{return JSON.parse(await text.inputValue()).name;}catch{return null;}}).toBe('Untitled system');
    // The new project remains editable through the normal prescription and row editor.
    await tab('Edit');
    await page.getByRole('textbox',{name:'Name',exact:true}).fill('Fresh lens design');
    await page.getByRole('spinbutton',{name:'Surface 1 radius',exact:true}).fill('50');
    await page.getByRole('spinbutton',{name:'Surface 1 thickness',exact:true}).fill('5');
    await page.getByLabel('Surface 1 material',{exact:true}).fill('N-BK7_SCHOTT');
    await page.getByRole('button',{name:'+ Surface',exact:true}).click();
    await expect(page.getByRole('combobox',{name:'Surface 2 interaction',exact:true})).toBeVisible();
    await page.getByRole('combobox',{name:'Surface 2 interaction',exact:true}).selectOption('refract');
    await page.getByRole('spinbutton',{name:'Surface 2 radius',exact:true}).fill('-50');
    await page.getByRole('spinbutton',{name:'Surface 2 thickness',exact:true}).fill('46.64');
    await page.getByLabel('Surface 2 material',{exact:true}).fill('AIR');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    const design=await optical('system_get');assert.equal(design.system.name,'Fresh lens design');assert.equal(design.system.surfaces.length,2);
    assert.ok(Number.isFinite((await optical('paraxial')).efl));
    await page.screenshot({path:resolve(target,'project-new-design.png'),fullPage:true});
    engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await openExchange();await expect(newButton).toBeDisabled();
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    assert.deepEqual((await optical('system_get')).system,design.system);assert.equal(calls(),2);
    assert.deepEqual(errors,[]);
    console.log('PASS: explicit New confirmation/cancel, dirty-draft saved export, changed-revision cancellation, failed-write atomicity, confirmed creation without refresh/retry, editable blank-to-lens design and restart');
  } else
  if (process.argv.includes('--project-exchange')) {
    await openExchange();
    const text=page.getByRole('textbox',{name:'Project text',exact:true});
    const format=page.getByRole('combobox',{name:'Format',exact:true});
    const exportButton=page.getByRole('button',{name:'Export saved system',exact:true});
    const downloadButton=page.getByRole('button',{name:'Download file',exact:true});
    const file=page.getByLabel('Open file',{exact:true});
    const status=page.locator('#ie-status');
    async function holdFile(name: string){await page.evaluate(name=>globalThis.__holdProjectFiles.push(name),name);}
    async function held(name: string){await expect.poll(()=>page.evaluate(name=>globalThis.__heldProjectFiles.some(x=>x.name===name),name)).toBe(true);}
    async function releaseFile(name: string){await page.evaluate(name=>{const i=globalThis.__heldProjectFiles.findIndex(x=>x.name===name);globalThis.__heldProjectFiles.splice(i,1)[0].release();},name);await page.evaluate(()=>new Promise(requestAnimationFrame));}
    async function pick(name: string, body: any){await file.setInputFiles({name,mimeType:'application/json',buffer:Buffer.isBuffer(body)?body:Buffer.from(body)});}
    await text.fill('Original editable text');
    analysisGate={stage:'after',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await text.fill('Newer typed text');resumeAnalysis();await expect(exportButton).toBeEnabled();
    await expect(text).toHaveValue('Newer typed text');
    analysisGate={stage:'after',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await format.selectOption('geopter');await format.selectOption('hissabeth');resumeAnalysis();
    await expect(exportButton).toBeEnabled();await expect(text).toHaveValue('Newer typed text');await expect(downloadButton).toBeDisabled();
    // Engine-ahead data must not be stamped with the old name before polling catches up.
    holdUiReads=true;await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={stage:'before',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    let saved=await optical('system_get');saved.system.name='Current saved export';
    await optical('system_set',{system:saved.system,revision:saved.revision});resumeAnalysis();
    await expect(status).toContainText('export was discarded');await expect(text).toHaveValue('Newer typed text');
    resumeUiReads();await expect(page.locator('.doc-inline strong')).toHaveText('Current saved export');
    await exportButton.click();await expect.poll(async()=>{try{return JSON.parse(await text.inputValue()).name;}catch{return null;}}).toBe('Current saved export');
    let pendingDownload=page.waitForEvent('download');await downloadButton.click();let artifact=await pendingDownload;
    assert.equal(artifact.suggestedFilename(),'Current_saved_export.hissabeth.json');
    assert.equal(await readFile(await artifact.path(),'utf8'),await text.inputValue());
    await holdFile('older.json');await pick('older.json','older file');await held('older.json');
    await pick('newer.json','newer file');await expect(text).toHaveValue('newer file');await releaseFile('older.json');await expect(text).toHaveValue('newer file');
    await holdFile('typing.json');await pick('typing.json','obsolete file');await held('typing.json');
    await text.fill('Typed during read');await releaseFile('typing.json');await expect(text).toHaveValue('Typed during read');await expect(status).not.toContainText('Reading');
    await holdFile('format.json');await pick('format.json','obsolete format');await held('format.json');
    await format.selectOption('geopter');await releaseFile('format.json');await expect(text).toHaveValue('Typed during read');await expect(downloadButton).toBeDisabled();
    await format.selectOption('hissabeth');
    await holdFile('before-export.json');await pick('before-export.json','earlier read');await held('before-export.json');
    await exportButton.click();await expect.poll(async()=>{try{return JSON.parse(await text.inputValue()).name;}catch{return null;}}).toBe('Current saved export');
    const exported=await text.inputValue();await releaseFile('before-export.json');await expect(text).toHaveValue(exported);
    analysisGate={stage:'after',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await pick('external project.json','file selected after export');await expect(text).toHaveValue('file selected after export');
    resumeAnalysis();await expect(text).toHaveValue('file selected after export');
    pendingDownload=page.waitForEvent('download');await downloadButton.click();artifact=await pendingDownload;
    assert.equal(artifact.suggestedFilename(),'external_project.hissabeth.json');
    assert.equal(await readFile(await artifact.path(),'utf8'),'file selected after export');
    const bom=Buffer.from('\ufeff{\r\n "name": "BOM project"\r\n}\n');
    await pick('utf8-bom.json',bom);await expect(text).toHaveValue(bom.toString('utf8').replace(/\r\n/g,'\n'));
    pendingDownload=page.waitForEvent('download');await downloadButton.click();artifact=await pendingDownload;
    assert.deepEqual(await readFile(await artifact.path()),bom);
    await pick('invalid-utf8.json',Buffer.from([0xc3,0x28]));await expect(page.locator('#ie-error')).toContainText('not valid UTF-8');
    await expect(text).toHaveValue(bom.toString('utf8').replace(/\r\n/g,'\n'));await expect(downloadButton).toBeEnabled();
    // Import supersedes a pending export without replacing its retained source text.
    saved=await optical('system_get');const imported=structuredClone(saved.system);imported.name='Imported current source';
    const importText=JSON.stringify(imported);await text.fill(importText);
    analysisGate={stage:'after',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await page.getByRole('button',{name:'Import & replace',exact:true}).click();
    await expect(page.locator('.doc-inline strong')).toHaveText(imported.name);resumeAnalysis();await expect(text).toHaveValue(importText);
    await page.screenshot({path:resolve(target,'project-exchange.png'),fullPage:true});
    analysisGate={stage:'after',name:'project_export'};await exportButton.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await closeExchange();resumeAnalysis();
    await openExchange();await expect(text).toHaveValue('');await expect(downloadButton).toBeDisabled();
    await holdFile('unmounted.json');await pick('unmounted.json','unmounted source');await held('unmounted.json');
    await closeExchange();
    await openExchange();await releaseFile('unmounted.json');await expect(text).toHaveValue('');
    assert.deepEqual(errors,[]);
    console.log('PASS: export typing/format/engine-ahead/unmount guards, file-read overlap/typing/format/export/import cancellation, exact UTF-8/BOM download, invalid UTF-8 retention and artifact-based file naming');
  } else
  if (process.argv.includes('--surface-edit-actions')) {
    await tab('Edit');
    const initial=await optical('system_get');
    const rows=page.getByRole('region',{name:'Lens prescription',exact:true});
    const revert=page.getByRole('button',{name:'Revert',exact:true});
    await page.getByRole('button',{name:'+ Surface',exact:true}).click();
    await expect(page.getByRole('textbox',{name:'Surface 3 label',exact:true})).toBeVisible();
    assert.deepEqual(lastUiResult('surface_edit').inserted,[2]);
    assert.equal(lastUiResult('surface_edit').system.surfaces[2].interaction,'dummy');
    await revert.click();await expect(page.getByRole('textbox',{name:'Surface 3 label',exact:true})).toHaveCount(0);
    const perRow=page.getByRole('button',{name:'Insert before surface 2',exact:true});
    await perRow.focus();await page.keyboard.press('Enter');
    await expect(page.getByRole('textbox',{name:'Surface 3 label',exact:true})).toBeVisible();
    assert.deepEqual(lastUiResult('surface_edit').old_to_new,[0,2]);
    await page.getByRole('combobox',{name:'Insert before surface',exact:true}).selectOption('4');
    await page.getByRole('spinbutton',{name:'Rows to insert',exact:true}).fill('2');
    await page.getByRole('button',{name:'Insert rows',exact:true}).click();
    await expect(page.getByRole('textbox',{name:'Surface 5 label',exact:true})).toBeVisible();
    assert.deepEqual(lastUiResult('surface_edit').inserted,[3,4]);
    await page.getByRole('button',{name:'Remove surface 5',exact:true}).click();
    await expect(page.getByRole('textbox',{name:'Surface 5 label',exact:true})).toHaveCount(0);
    assert.deepEqual(lastUiResult('surface_edit').old_to_new,[0,1,2,3,null]);
    assert.deepEqual(await optical('system_get'),initial);
    await revert.click();await expect(page.getByRole('textbox',{name:'Surface 3 label',exact:true})).toHaveCount(0);
    await expect(rows).toBeVisible();
    assert.deepEqual(errors,[]);
    console.log('PASS: toolbar append, keyboard per-row insertion, bulk insertion before Image and per-row removal all stage through surface_edit without saving');
  } else
  if (process.argv.includes('--surface-edit')) {
    let current=await optical('system_get');
    const fixture=structuredClone(current.system);
    fixture.name='Topology fixture';fixture.note='Kept notes\nwith exact draft data';
    fixture.fields[0].weight=0;
    fixture.wavelengths.push({...fixture.wavelengths[0],weight:0,color:[.2,.4,.6,.3]});
    const tail=structuredClone(fixture.surfaces[1]);
    tail.radius=0;tail.thickness=0;tail.interaction='dummy';tail.clear_aperture=false;
    fixture.surfaces.push(structuredClone(tail),structuredClone(tail),structuredClone(tail));
    fixture.surfaces[1].thickness=16.64;fixture.surfaces[4].thickness=30;
    fixture.surfaces.forEach((r: any,i: number)=>{r.label=`physical-${i}`;});
    fixture.surfaces[0].gap_solve={kind:'pickup',source:4,scale:.1,offset:2};
    fixture.surfaces[3].gap_solve={kind:'overall_length',first:3,last:5,value:30};
    const saved=await optical('system_set',{system:fixture,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(saved.revision);
    current=await optical('system_get');
    const bytes=await readFile(resolve(workspace,'system.json'));
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    const before=page.getByRole('combobox',{name:'Insert before surface',exact:true});
    const count=page.getByRole('spinbutton',{name:'Rows to insert',exact:true});
    const insert=page.getByRole('button',{name:'Insert rows',exact:true});
    const first=page.getByRole('combobox',{name:'First surface to remove',exact:true});
    const removeCount=page.getByRole('spinbutton',{name:'Rows to remove',exact:true});
    const remove=page.getByRole('button',{name:'Remove rows',exact:true});
    const calls=()=>uiRequests.filter(r=>r.name==='surface_edit').length;
    const oldCalls=calls();
    for(const raw of ['', '0','129','1.5']) {await count.fill(raw);await expect(insert).toBeDisabled();assert.equal(await count.inputValue(),raw);}
    for(const raw of ['', '0','6','1.5']) {await removeCount.fill(raw);await expect(remove).toBeDisabled();assert.equal(await removeCount.inputValue(),raw);}
    assert.equal(calls(),oldCalls);
    await before.selectOption('2');await count.fill('2');await removeCount.fill('1');
    await insert.click();await expect(insert).toBeEnabled();
    assert.equal(calls(),oldCalls+1);
    let result=lastUiResult('surface_edit');
    assert.deepEqual(result.old_to_new,[0,3,4,5,6]);
    assert.deepEqual(result.inserted,[1,2]);
    assert.equal(result.system.surfaces[0].gap_solve.source,6);
    assert.deepEqual(result.system.surfaces[5].gap_solve,{kind:'overall_length',first:5,last:7,value:30});
    assert.deepEqual(await optical('system_get'),current);
    assert.deepEqual(await readFile(resolve(workspace,'system.json')),bytes);
    await expect(page.getByRole('combobox',{name:'Surface 2 interaction',exact:true})).toHaveValue('dummy');
    await expect(page.getByRole('checkbox',{name:'Surface 2 clip rays outside the clear radius',exact:true})).not.toBeChecked();
    await first.selectOption('7');await removeCount.fill('1');await remove.click();
    await expect(page.getByRole('alert').filter({hasText:/gap 7.*surface 1/})).toBeVisible();
    assert.equal(await first.inputValue(),'7');assert.equal(await removeCount.inputValue(),'1');
    await expect(page.getByRole('textbox',{name:'Surface 7 label',exact:true})).toHaveValue('physical-4');
    await first.selectOption('2');await removeCount.fill('2');await remove.click();await expect(remove).toBeEnabled();
    result=lastUiResult('surface_edit');assert.deepEqual(result.system,current.system);
    await before.selectOption('2');await count.fill('2');await insert.click();await expect(insert).toBeEnabled();
    await page.screenshot({path:resolve(target,'surface-edit-staged.png'),fullPage:true});
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    const applied=await optical('system_get');
    assert.equal(applied.revision,current.revision+1);assert.equal(applied.system.surfaces.length,7);
    assert.equal(applied.system.surfaces[0].thickness,5);
    assert.deepEqual(applied.system.fields,fixture.fields);assert.deepEqual(applied.system.wavelengths,fixture.wavelengths);
    // A retained dependency may be deleted together with every row that uses it.
    await first.selectOption('1');await removeCount.fill('6');await remove.click();
    await expect(page.getByRole('textbox',{name:'Surface 2 label',exact:true})).toHaveCount(0);
    assert.equal(lastUiResult('surface_edit').system.surfaces.length,1);
    assert.equal(lastUiResult('surface_edit').stop_reassigned,true);
    await expect(page.getByRole('radio',{name:'Surface 1 is the aperture stop',exact:true})).toBeChecked();
    await page.getByRole('button',{name:'Revert',exact:true}).click();
    await expect(page.getByRole('textbox',{name:'Surface 7 label',exact:true})).toBeVisible();
    // A reply must not replace a newer change made by a different editor.
    analysisGate={stage:'after',name:'surface_edit'};
    await insert.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await expect(page.getByRole('textbox',{name:'Surface 1 label',exact:true})).toBeDisabled();
    await page.getByRole('textbox',{name:'Name',exact:true}).fill('Newer parent draft');
    resumeAnalysis();await expect(insert).toBeEnabled();
    await expect(page.getByRole('textbox',{name:'Name',exact:true})).toHaveValue('Newer parent draft');
    await expect(page.getByRole('textbox',{name:'Surface 8 label',exact:true})).toHaveCount(0);
    await page.getByRole('button',{name:'Revert',exact:true}).click();
    // Changing away and back to the same JSON still invalidates a pending row edit.
    analysisGate={stage:'after',name:'surface_edit'};await insert.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await page.getByRole('textbox',{name:'Name',exact:true}).fill('Transient parent edit');
    await page.getByRole('textbox',{name:'Name',exact:true}).fill(applied.system.name);
    resumeAnalysis();await expect(insert).toBeEnabled();
    await expect(page.getByRole('textbox',{name:'Surface 8 label',exact:true})).toHaveCount(0);
    // Revert and unmount also cancel late row edits.
    await page.getByRole('textbox',{name:'Name',exact:true}).fill('Draft to revert');
    analysisGate={stage:'after',name:'surface_edit'};await insert.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    await page.getByRole('button',{name:'Revert',exact:true}).click();resumeAnalysis();await expect(insert).toBeEnabled();
    await expect(page.getByRole('textbox',{name:'Name',exact:true})).toHaveValue(applied.system.name);
    await expect(page.getByRole('textbox',{name:'Surface 8 label',exact:true})).toHaveCount(0);
    analysisGate={stage:'after',name:'surface_edit'};await insert.click();await expect.poll(()=>!!gatedAnalysis).toBe(true);
    resumeAnalysis();
    await expect(page.getByRole('textbox',{name:/^Surface \d+ label$/})).toHaveCount(7);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(insert).toBeDisabled();
    const offlineCalls=calls();await count.fill('1');assert.equal(calls(),offlineCalls);
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(insert).toBeEnabled();assert.deepEqual((await optical('system_get')).system,applied.system);
    assert.deepEqual(errors,[]);
    console.log('PASS: staged insert/bulk removal, raw count guards, named solve rejection, cluster/stop remapping, no implicit persistence, explicit Apply/restart, pending lock, newer-draft/Revert/unmount reply cancellation and offline controls');
  } else
  if (process.argv.includes('--workspace-stale-recovery')) {
    const current=await optical('system_get');
    await renameDraft('Kept stale recovery draft');const editor=nameField();
    const external=structuredClone(current.system);external.name='Saved externally';
    await optical('system_set',{system:external,revision:current.revision});
    const discard=page.getByRole('button',{name:'Discard draft and reload',exact:true});
    await expect(discard).toBeVisible();
    engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await writeFile(resolve(workspace,'system.json'),'{ invalid with a stale draft');
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
    const panel=page.getByRole('region',{name:'Workspace recovery',exact:true});
    await expect(panel).toBeVisible();await expect(discard).toHaveCount(0);
    await expect(editor).toHaveCount(0);
    await page.screenshot({path:resolve(target,'workspace-stale-recovery.png'),fullPage:true});
    external.name='Restored stale project';
    // Repair goes through the recovery tool the assistant uses; the view leaves recovery on its next status poll.
    const status=await optical('workspace_status');assert.equal(status.state,'recovery');
    await optical('workspace_recover',{revision:status.revision,source:{kind:'project',format:'hissabeth',text:JSON.stringify(external)}});
    await expect(panel).toHaveCount(0);await expect(discard).toBeVisible();
    await expect(editor).toHaveValue('Kept stale recovery draft');
    await discard.click();
    await expect(editor).toHaveValue(external.name);
    assert.deepEqual(errors,[]);
    console.log('PASS: stale-before-recovery draft retained; inactive discard/reload action hidden during recovery and restored with working reload after ready');
  } else
  if (process.argv.includes('--workspace-recovery')) {
    // The panel states the problem and hands repair to the assistant's recovery tools; the view follows the engine.
    const panel=page.getByRole('region',{name:'Workspace recovery',exact:true});
    await expect(panel).toBeVisible();
    await expect(panel.getByRole('alert')).not.toBeEmpty();
    assert.equal(uiRequests.filter(r=>['layout','spot_diagram','paraxial','system_set'].includes(r.name)).length,0);
    const recover=async(source: unknown)=>{const status=await optical('workspace_status');assert.equal(status.state,'recovery');return optical('workspace_recover',{revision:status.revision,source});};
    await assert.rejects(recover({kind:'project',format:'hissabeth',text:'{}'}),/missing field/i);
    assert.equal(await readFile(resolve(workspace,'system.json'),'utf8'),'{ invalid startup project\n');
    await expect(panel).toBeVisible();
    await page.screenshot({path:resolve(target,'workspace-recovery-startup.png'),fullPage:true});
    const first=await recover({kind:'default'});
    await expect(panel).toHaveCount(0);
    await expect(page.getByRole('img').first()).toBeVisible();
    assert.equal(await readFile(first.preserved_path,'utf8'),'{ invalid startup project\n');
    let saved=await optical('system_get');
    const initialSystem=structuredClone(saved.system);
    const native=structuredClone(initialSystem);native.name='Recovered from repair text';
    const exchange=structuredClone(saved.system);
    Object.assign(exchange,{pupil_mapping:'reference_entrance_pupil',object_distance:1e10,temperature:25});
    const exchanged=await optical('system_set',{system:exchange,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(exchanged.revision);
    const geopter=(await optical('project_export',{format:'geopter'})).text;
    async function restartWith(bytes: string | Buffer) {
      engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
      await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
      await writeFile(resolve(workspace,'system.json'),bytes);
      await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
      await expect(panel).toBeVisible();
      await expect(page.locator('.view-heading .status-dot.offline')).toHaveCount(0);
    }
    // A live draft survives a restart into recovery and is kept, flagged stale, once the file is repaired.
    await renameDraft('Preserved live draft');const editor=nameField();
    await restartWith('{ invalid after restart');
    await recover({kind:'project',format:'hissabeth',text:JSON.stringify(native)});
    await expect(panel).toHaveCount(0);
    await expect(page.getByText(/The saved system changed while your draft was open/)).toBeVisible();
    await expect(editor).toHaveValue('Preserved live draft');
    assert.equal((await optical('system_get')).system.name,native.name);
    await page.getByRole('button',{name:'Discard draft and reload',exact:true}).click();
    await expect(editor).toHaveValue(native.name);
    // Retrying from disk picks up an external fix.
    await restartWith('{ external source');
    await writeFile(resolve(workspace,'system.json'),JSON.stringify(native));
    await optical('workspace_retry',{revision:(await optical('workspace_status')).revision});
    await expect(panel).toHaveCount(0);
    await expect.poll(()=>lastUiResult('system_get')?.system.name).toBe(native.name);
    // Binary sources are preserved byte for byte, and Geopter text restores the project.
    await restartWith(Buffer.from([255,254,0,123]));
    const binary=await recover({kind:'project',format:'geopter',text:geopter});
    await expect(panel).toHaveCount(0);
    assert.equal((await optical('system_get')).system.name,initialSystem.name);
    assert.deepEqual(await readFile(binary.preserved_path),Buffer.from([255,254,0,123]));
    assert.deepEqual(errors,[]);
    console.log('PASS: connected recovery panel; tool-driven repair with failed-text atomicity, explicit new system, byte preservation, dirty draft across restart, external retry, binary source and Geopter restore');
  } else
  if (process.argv.includes('--prescription-report')) {
    await page.locator('.view-list').getByRole('tab',{name:'Prescription report',exact:true}).click();
    const generate=page.getByRole('button',{name:'Generate report',exact:true});
    const download=page.getByRole('button',{name:'Download report',exact:true});
    const decimals=page.getByRole('spinbutton',{name:'Display decimals',exact:true});
    const wavelength=page.getByRole('combobox',{name:'Report wavelength',exact:true});
    await expect(download).toBeDisabled();
    const before=await optical('system_get');
    await generate.click();
    await expect(download).toBeEnabled();
    const report=lastUiResult('prescription_report');
    assert.equal(report.revision,before.revision);
    assert.equal(report.sections.length,5);
    assert.deepEqual(report.diagnostics,[]);
    const firstOrder=page.getByRole('table',{name:'First-order quantities',exact:true});
    for(const label of ['Gaussian magnification','Reduction (inverse Gaussian magnification)']) {
      const cell=firstOrder.getByRole('rowheader',{name:label,exact:true}).locator('..').locator('td.na');
      await expect(cell).toContainText('N/A');await expect(cell).toHaveAttribute('tabindex','0');
      await expect(cell).toHaveAttribute('title','Requires a finite object');
    }
    await expect(page.getByRole('table',{name:'Optical surfaces',exact:true})).toBeVisible();
    const downloaded=page.waitForEvent('download');await download.click();
    const artifact=await downloaded;
    assert.match(artifact.suggestedFilename(),/\.txt$/);
    assert.equal(await readFile(await artifact.path(),'utf8'),report.text);
    const calls=uiRequests.filter(r=>r.name==='prescription_report').length;
    for(const raw of ['', '-1', '16', '2.5']) {
      await decimals.fill(raw);await decimals.blur();
      assert.equal(await decimals.inputValue(),raw);
      await expect(generate).toBeDisabled();await expect(download).toBeDisabled();
    }
    assert.equal(uiRequests.filter(r=>r.name==='prescription_report').length,calls);
    await decimals.fill('3');
    for(const label of ['General information','Optical specification','First-order data','Lens data','Surface profiles']) {
      await page.getByRole('checkbox',{name:label,exact:true}).uncheck();
    }
    await generate.click();await expect(download).toBeEnabled();
    assert.deepEqual(lastUiResult('prescription_report').sections,[]);
    for(const label of ['General information','Optical specification','First-order data','Lens data','Surface profiles']) {
      await page.getByRole('checkbox',{name:label,exact:true}).check();
    }
    analysisGate={stage:'after',name:'prescription_report'};
    await generate.click();await expect.poll(()=>gatedAnalysis?.name).toBe('prescription_report');
    await decimals.fill('5');resumeAnalysis();
    await expect(download).toBeDisabled();
    await generate.click();await expect(download).toBeEnabled();
    assert.equal(lastUiResult('prescription_report').precision,5);
    holdUiReads=true;await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={stage:'before',name:'prescription_report'};
    await generate.click();await expect.poll(()=>gatedAnalysis?.name).toBe('prescription_report');
    let current=await optical('system_get');current.system.name='Report engine-ahead revision';
    const ahead=await optical('system_set',{system:current.system,revision:current.revision});
    resumeAnalysis();
    await expect(page.getByRole('alert')).toContainText('result was discarded');
    await expect(download).toBeDisabled();resumeUiReads();
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(ahead.revision);
    const edited=structuredClone(current.system);edited.note='Saved report note';
    edited.wavelengths.push({...edited.wavelengths[1],weight:0});
    const saved=await optical('system_set',{system:edited,revision:ahead.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(saved.revision);
    await expect(download).toBeDisabled();await wavelength.selectOption('3');
    await generate.click();await expect(download).toBeEnabled();
    await page.screenshot({path:resolve(target,'prescription-report.png'),fullPage:true});
    const stable=await optical('system_get');
    const savedReport=lastUiResult('prescription_report');
    assert.equal(stable.revision,saved.revision);assert.deepEqual(stable.system,edited);
    const callsBeforeOffline=uiRequests.filter(r=>r.name==='prescription_report').length;
    engine.kill('SIGTERM');await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(generate).toBeDisabled();await expect(download).toBeDisabled();
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(download).toBeDisabled();
    assert.equal(uiRequests.filter(r=>r.name==='prescription_report').length,callsBeforeOffline);
    await generate.click();await expect(download).toBeEnabled();
    assert.deepEqual(lastUiResult('prescription_report').sections,savedReport.sections);
    assert.equal(await wavelength.inputValue(),'3');
    await renameDraft('Unapplied report title');
    await page.locator('.view-list').getByRole('tab',{name:'Prescription report',exact:true}).click();
    await expect(page.getByText(/Results use the saved system \(revision/)).toBeVisible();
    await generate.click();await expect(download).toBeEnabled();
    assert.equal(lastUiResult('prescription_report').name,edited.name);
    await page.getByRole('button',{name:'Revert',exact:true}).click();
    assert.deepEqual(errors,[]);
    console.log('PASS: prescription report tables, exact canonical text download, optional empty selection, raw precision guards, late-response cancellation, revision invalidation, read-only saved state and offline/restart manual generation');
    process.exitCode=0;
  } else
  if (process.argv.includes('--field-curvature')) {
    let current=await optical('system_get');
    const system=structuredClone(current.system),duplicate=structuredClone(system.wavelengths[0]);
    duplicate.weight=0;duplicate.color=[.8,.2,.6,.25];system.wavelengths.push(duplicate);
    system.fields=[{...system.fields[0],x:0,y:0},{...system.fields[1],x:3,y:4}];
    let saved=await optical('system_set',{system,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(saved.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('field_curvature');
    const plot=page.getByRole('img',{name:/^Field curvature:/});
    await expect(plot).toBeVisible();
    assert.deepEqual(lastUiResult('field_curvature').field_end,[0,5]);
    assert.equal(lastUiResult('field_curvature').samples,33);
    await expect(page.getByRole('combobox',{name:'Wavelength',exact:true})).toHaveCount(0);
    const legend=page.getByRole('list',{name:'Field curvature legend',exact:true});
    await expect(legend).toContainText('4: 486.1327 nm (weight 0)');
    await expect(plot.locator('polyline')).toHaveCount(8);
    assert.ok((await plot.locator('polyline[stroke="rgb(204,51,153)"]').count())===2);
    const slice=page.getByRole('combobox',{name:'Field slice',exact:true});
    const samples=page.getByRole('spinbutton',{name:'Field samples',exact:true});
    const applySamples=page.getByRole('button',{name:'Apply samples',exact:true});
    const setSamples=async (value: number)=>{await samples.fill(String(value));await applySamples.click();};
    await slice.selectOption('f1');
    await expect.poll(()=>lastUiResult('field_curvature')?.field_end).toEqual([3,4]);
    const requestsBeforeRaw=uiRequests.filter(r=>r.name==='field_curvature').length;
    for(const invalid of ['', '1', '258', '2.5']) {
      await samples.fill(invalid);
      await expect(applySamples).toBeDisabled();
      await expect(page.getByRole('button',{name:'Recompute',exact:true})).toBeDisabled();
    }
    await samples.fill('20');
    assert.equal(uiRequests.filter(r=>r.name==='field_curvature').length,requestsBeforeRaw);
    await applySamples.click();
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(20);
    assert.equal(uiRequests.filter(r=>r.name==='field_curvature').length,requestsBeforeRaw+1);
    await samples.fill('19');await samples.press('Enter');
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(19);
    assert.equal(uiRequests.filter(r=>r.name==='field_curvature').length,requestsBeforeRaw+2);
    await setSamples(17);
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(17);
    await expect(plot).toContainText('136 of 136');
    let points=(await plot.locator('polyline').first().getAttribute('points'))!.split(' ').map(q=>q.split(',').map(Number));
    assert.equal(points[0][1],300);assert.equal(points.at(-1)![1],18);
    const range=page.getByRole('combobox',{name:'Horizontal range',exact:true});
    await range.selectOption('0.05');
    await expect(page.getByText(/lie outside the selected horizontal range and are clipped/)).toBeVisible();
    assert.ok(await plot.locator('g[clip-path]').count());
    await range.selectOption('auto');
    await page.screenshot({path:resolve(target,'curvature-spectrum.png'),fullPage:true});
    analysisGate={stage:'after',name:'field_curvature'};
    await page.getByRole('button',{name:'Recompute',exact:true}).click();
    await expect.poll(()=>gatedAnalysis?.name).toBe('field_curvature');
    await setSamples(65);
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(65);
    resumeAnalysis();
    await expect(plot).toContainText('520 of 520');
    system.image_surface.clear_aperture=true;system.image_surface.aperture=.2;
    saved=await optical('system_set',{system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('field_curvature')?.revision).toBe(saved.revision);
    await setSamples(257);
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(257);
    await page.getByText(/^Field curvature failures \(/).click();
    const failures=page.getByRole('table',{name:'Field curvature failures',exact:true});
    await expect(failures).toBeVisible();
    await expect(failures).toContainText('Image');
    await expect(page.getByText(/Showing the first 200 of/)).toBeVisible();
    assert.equal(await failures.locator('tbody tr').count(),200);
    const result=lastUiResult('field_curvature');
    assert.ok(result.curves.some((c: any)=>c.points.some((p: any)=>p.sagittal.error)));
    for(const c of result.curves)for(const branch of ['sagittal','tangential']){
      const valid=c.points.filter((p: any)=>p[branch].shift!==null).length;
      assert.ok(valid>0 && valid<257);
    }
    await page.screenshot({path:resolve(target,'curvature-clipping.png'),fullPage:true});
    await setSamples(17);
    await expect.poll(()=>lastUiResult('field_curvature')?.samples).toBe(17);
    const before=structuredClone(lastUiResult('field_curvature'));
    engine.kill();await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(plot).toHaveCount(0);
    await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(plot).toBeVisible();
    await expect.poll(()=>lastUiResult('field_curvature')?.revision).not.toBe(before.revision);
    assert.deepEqual(lastUiResult('field_curvature').curves,before.curves);
    await expect(slice).toHaveValue('f1');await expect(samples).toHaveValue('17');
    system.image_surface.clear_aperture=false;
    system.surfaces=[{...system.surfaces[0],radius:0,thickness:10,interaction:'dummy',conic:0,even:[],odd:[]}];system.stop_index=0;
    saved=await optical('system_set',{system,revision:(await optical('system_get')).revision});
    await expect.poll(()=>lastUiResult('field_curvature')?.revision).toBe(saved.revision);
    await slice.selectOption('f0');await setSamples(2);
    await expect(plot).toContainText('0 of 16');
    await expect(page.getByText(/No focus value could be computed/)).toBeVisible();
    await expect(failures).toContainText('at_infinity');
    await expect(plot.locator('polyline')).toHaveCount(0);
    await page.screenshot({path:resolve(target,'curvature-infinity.png'),fullPage:true});
    assert.deepEqual(errors,[]);
    console.log('PASS: field-curvature orientation/colors/zero-weight duplicates, skew slice and samples, manual clipping, late reply cancellation, physical-failure gaps/capped diagnostics, all-infinite zero-field axes and offline/restart recovery; no browser exceptions');
  } else if (process.argv.includes('--ray-inspection')) {
    await page.locator('.view-list').getByRole('tab',{name:'Ray inspection',exact:true}).click();
    const mode=page.getByRole('combobox',{name:'Inspection mode',exact:true});
    const run=page.getByRole('button',{name:'Run inspection',exact:true});
    await expect(page.getByText('Run inspection to see ray data.',{exact:true})).toBeVisible();
    await expect(mode.locator('option[value="object"]')).toHaveJSProperty('disabled',true);
    await run.click();
    const axis=page.getByRole('table',{name:'Paraxial axial ray',exact:true});
    const chief=page.getByRole('table',{name:'Paraxial chief ray',exact:true});
    await expect(axis).toBeVisible();
    await expect(chief).toBeVisible();
    assert.equal(lastUiResult('paraxial_trace').revision,(await optical('system_get')).revision);
    await mode.selectOption('pupil');
    await expect(axis).toHaveCount(0);
    const px=page.getByRole('spinbutton',{name:'Pupil X',exact:true});
    const py=page.getByRole('spinbutton',{name:'Pupil Y',exact:true});
    let calls=uiRequests.filter(r=>r.name==='trace_inspect').length;
    await px.fill('0.1'); await py.fill('0.2');
    assert.equal(uiRequests.filter(r=>r.name==='trace_inspect').length,calls);
    await run.click();
    const real=page.getByRole('table',{name:'Real ray trace',exact:true});
    await expect(real).toBeVisible();
    await expect(real.getByRole('rowheader',{name:'Image',exact:true})).toBeVisible();
    assert.deepEqual(lastUiResult('trace_inspect').launch.pupil,[.1,.2]);
    await px.fill(''); await expect(real).toHaveCount(0); calls=uiRequests.filter(r=>r.name==='trace_inspect').length;
    await run.click();
    assert.equal(uiRequests.filter(r=>r.name==='trace_inspect').length,calls);
    await px.fill('0.3');
    analysisGate={stage:'after',name:'trace_inspect'};
    await run.click();
    await expect.poll(()=>gatedAnalysis?.name).toBe('trace_inspect');
    await mode.selectOption('paraxial');
    resumeAnalysis();
    await expect(real).toHaveCount(0);
    await expect(run).toBeEnabled();
    await run.click(); await expect(axis).toBeVisible();
    holdUiReads=true;
    await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={stage:'before',name:'paraxial_trace'};
    await run.click();
    await expect.poll(()=>gatedAnalysis?.name).toBe('paraxial_trace');
    let current=await optical('system_get');
    current.system.name='Inspection engine-ahead revision';
    await optical('system_set',{system:current.system,revision:current.revision});
    resumeAnalysis();
    await expect(page.getByRole('alert')).toContainText('result was discarded');
    await expect(axis).toHaveCount(0);
    resumeUiReads();
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
    await run.click(); await expect(axis).toBeVisible();
    current=await optical('system_get');
    const system=current.system;
    Object.assign(system,{object_distance:100,stop_index:0,pupil:{kind:'entrance_pupil_diameter',value:1}});
    system.object_surface.radius=20;
    system.surfaces=[{...system.surfaces[0],radius:0,thickness:10,material:'AIR',aperture:20,clear_aperture:true,conic:0,even:[],odd:[],gap_solve:{kind:'fixed'}}];
    system.fields=[{...system.fields[0],x:0,y:0}];
    let saved=await optical('system_set',{system,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(saved.revision);
    await mode.selectOption('object');
    await page.getByRole('spinbutton',{name:'Source X',exact:true}).fill('1');
    await page.getByRole('spinbutton',{name:'Source Y',exact:true}).fill('2');
    await page.getByRole('spinbutton',{name:'Direction dx/dz',exact:true}).fill('0.1');
    await page.getByRole('spinbutton',{name:'Direction dy/dz',exact:true}).fill('-0.05');
    await run.click(); await expect(real).toBeVisible();
    await expect(real.getByRole('rowheader',{name:'Image',exact:true})).toBeVisible();
    assert.ok(Math.abs(lastUiResult('trace_inspect').ray.object_point[2]-(-80-Math.sqrt(395)))<1e-12);
    await page.screenshot({path:resolve(target,'inspection-source.png'),fullPage:true});
    system.image_surface.clear_aperture=true;system.image_surface.aperture=.1;
    saved=await optical('system_set',{system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBe(saved.revision);
    await expect(real).toHaveCount(0);
    await run.click();
    await expect(page.getByRole('alert')).toContainText('Ray failed at Image');
    await expect(real.getByRole('rowheader',{name:'Surface 1',exact:true})).toBeVisible();
    await expect(real.locator('tr.failed')).toHaveCount(1);
    assert.equal(lastUiResult('trace_inspect').ray.image_hit,null);
    await page.screenshot({path:resolve(target,'inspection-failure.png'),fullPage:true});
    await renameDraft('Unapplied inspector draft');
    await page.locator('.view-list').getByRole('tab',{name:'Ray inspection',exact:true}).click();
    await expect(page.getByText(/Results use the saved system \(revision/)).toBeVisible();
    await page.getByRole('button',{name:'Revert',exact:true}).click();
    await page.getByRole('button',{name:'Run inspection',exact:true}).click();
    await expect(axis).toBeVisible();
    const before=lastUiResult('paraxial_trace');
    engine.kill(); await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(axis).toHaveCount(0);
    await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await page.getByRole('button',{name:'Run inspection',exact:true}).click();
    await expect(axis).toBeVisible();
    const after=lastUiResult('paraxial_trace');
    assert.notEqual(after.revision,before.revision);assert.deepEqual(after.axis,before.axis);
    assert.deepEqual(errors,[]);
    console.log('PASS: real inspection tables and source/failure coordinates; finite-only launch, numeric required controls, explicit submit, stale response/revision guards, saved draft semantics, and restart recovery; no browser exceptions');
  } else if (process.argv.includes('--mirrors')) {
    let current=await optical('system_get');
    const system=structuredClone(current.system),surface=structuredClone(system.surfaces[0]);
    Object.assign(surface,{radius:-100,thickness:-50,material:'N-BK7_SCHOTT',interaction:'refract',conic:-1,even:[],odd:[],aperture:10,gap_solve:{kind:'fixed'}});
    Object.assign(system,{surfaces:[surface],fields:[{x:0,y:0,weight:1,vignetting:[0,0,0,0],color:[.2,.5,.8,1]}],stop_index:0,object_distance:null,object_material:'AIR',temperature:25,pupil_mapping:'reference_entrance_pupil',pupil:{kind:'entrance_pupil_diameter',value:10}});
    await optical('system_set',{system,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    const interaction=page.getByRole('combobox',{name:'Surface 1 interaction',exact:true});
    await interaction.selectOption('reflect');
    await expect(page.getByRole('spinbutton',{name:'Surface 1 thickness',exact:true})).toHaveValue('-50');
    await expect(page.getByRole('spinbutton',{name:'Surface 1 radius',exact:true})).toHaveValue('-100');
    await expect(page.getByRole('spinbutton',{name:'Surface 1 conic constant',exact:true})).toHaveValue('-1');
    await expect(page.getByRole('textbox',{name:/^Surface 1 material: keeps/})).toBeDisabled();
    await expect(page.getByRole('textbox',{name:/^Surface 1 material: keeps/})).toHaveValue('AIR');
    assert.equal((await optical('system_get')).system.surfaces[0].interaction,'refract');
    await interaction.selectOption('refract');
    await expect(page.getByRole('combobox',{name:'Surface 1 material',exact:true})).toHaveValue('N-BK7_SCHOTT');
    await interaction.selectOption('dummy');
    await expect(page.getByRole('textbox',{name:/^Surface 1 material: keeps/})).toHaveValue('AIR');
    await interaction.selectOption('reflect');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(()=>lastUiResult('paraxial')?.efl).toBe(50);
    const stored=await optical('system_get');
    assert.equal(stored.system.surfaces[0].material,'N-BK7_SCHOTT');
    assert.equal(stored.system.surfaces[0].thickness,-50);
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    await expect(page.locator('.metrics')).toContainText('image light ← −z');
    const layout=page.getByRole('img',{name:/^Meridional ray layout/});
    await expect(layout.locator('polyline[stroke="var(--optic-reflect)"]')).toBeVisible();
    const arrowAngles=async()=>Promise.all((await layout.locator('polygon').all()).map(async a=>Number((await a.getAttribute('transform'))!.match(/rotate\(([^)]+)\)/)![1])));
    await expect.poll(async()=>(await arrowAngles()).some(deg=>Math.cos(deg*Math.PI/180)<-.99)).toBe(true);
    await page.screenshot({path:resolve(target,'mirror-parabola-layout.png'),fullPage:true});
    // A virtual gap extrapolates opposite the physical ray direction; arrows must still point -z.
    await tab('Edit');
    await page.getByRole('spinbutton',{name:'Surface 1 thickness',exact:true}).fill('20');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[0].thickness).toBe(20);
    await tab('Optical layout');
    await expect(page.getByRole('list',{name:'Layout legend',exact:true})).toContainText('physical travel direction');
    await expect.poll(()=>lastUiResult('layout')?.revision).toBe((await optical('system_get')).revision);
    await expect.poll(async()=>(await arrowAngles()).some(deg=>Math.cos(deg*Math.PI/180)<-.99)).toBe(true);
    const path=layout.locator('polyline[stroke-width="1.15"]').nth(3);
    const points=(await path.getAttribute('points'))!.split(' ').map(p=>p.split(',').map(Number));
    assert.ok(points.at(-1)![0]>points.at(-2)![0]);
    await page.screenshot({path:resolve(target,'mirror-virtual-layout.png'),fullPage:true});
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('checkbox',{name:'Object at infinity',exact:true}).uncheck();
    await page.getByRole('spinbutton',{name:'Object distance (mm)',exact:true}).fill('300');
    await page.getByRole('combobox',{name:'Field type',exact:true}).selectOption('object_height');
    await page.getByRole('spinbutton',{name:'Surface 1 radius',exact:true}).fill('0');
    await page.getByRole('spinbutton',{name:'Surface 1 conic constant',exact:true}).fill('0');
    await page.getByRole('spinbutton',{name:'Entrance pupil diameter (mm)',exact:true}).fill('2');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(()=>lastUiResult('paraxial')?.efl).toBe(null);
    await expect(page.locator('.metrics div').filter({has:page.getByText('Effective focal length',{exact:true})}).locator('dd')).toContainText('—');
    await page.getByRole('button',{name:'Paraxial focus',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[0].thickness).toBeCloseTo(300,8);
    await openExchange();
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('geopter');
    await expect(page.getByRole('button',{name:'Export saved system',exact:true})).toBeDisabled();
    await expect(page.getByText(/Geopter supports refracting surfaces only:/)).toBeVisible();
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('hissabeth');
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    const native=page.getByRole('textbox',{name:'Project text',exact:true});
    await expect.poll(async()=>(await native.inputValue()).length).toBeGreaterThan(100);
    assert.equal(JSON.parse(await native.inputValue()).surfaces[0].interaction,'reflect');
    await page.getByRole('button',{name:'Import & replace',exact:true}).click();
    await expect(page.getByRole('status').filter({hasText:'Imported hissabeth project'})).toBeVisible();
    await tab('Edit');
    await page.getByRole('combobox',{name:'Solve',exact:true}).selectOption('edge_thickness');
    await page.getByRole('spinbutton',{name:'Edge semi-height',exact:true}).fill('3');
    await page.getByRole('spinbutton',{name:'Solve target',exact:true}).fill('-30');
    await expect(page.getByRole('button',{name:'Install solve',exact:true})).toBeEnabled();
    await page.getByRole('button',{name:'Install solve',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[0].thickness).toBeCloseTo(-30,8);
    await expect(page.getByRole('spinbutton',{name:/^Surface 1 thickness \(solved:/})).toHaveAttribute('readonly','');
    await page.getByRole('spinbutton',{name:'Surface 1 radius',exact:true}).fill('-100');
    await page.getByRole('spinbutton',{name:'Surface 1 conic constant',exact:true}).fill('-1');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[0].thickness).toBeCloseTo(-30-9/200,8);
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('diffraction_psf');
    await expect(page.getByRole('img',{name:/^Diffraction PSF/})).toBeVisible();
    const stable=await optical('system_get');
    engine.kill();await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(page.getByRole('img',{name:/^Diffraction PSF/})).toHaveCount(0);
    await unlink(resolve(workspace,'endpoint.json'));await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(page.getByRole('img',{name:/^Diffraction PSF/})).toBeVisible();
    current=await optical('system_get');
    assert.ok(Math.abs(current.system.surfaces[0].thickness-stable.system.surfaces[0].thickness)<1e-10);
    assert.equal(current.system.surfaces[0].interaction,'reflect');
    // Display both direction parities for a two-mirror telescope.
    const telescope=structuredClone(system);telescope.surfaces[0].interaction='reflect';
    Object.assign(telescope.surfaces[0],{radius:-200,conic:0,thickness:-80});
    telescope.surfaces.push({...structuredClone(telescope.surfaces[0]),radius:-50,thickness:100});
    await optical('system_set',{system:telescope,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await expect(page.getByText('← −z (negative gap)',{exact:true})).toBeVisible();
    await expect(page.getByText('→ +z (positive gap)',{exact:true})).toBeVisible();
    await expect.poll(()=>lastUiResult('paraxial')?.efl).toBeCloseTo(500,8);
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    await expect(page.locator('.metrics')).toContainText('image light → +z');
    assert.deepEqual(errors,[]);
    console.log('PASS: reflection draft/type changes preserve stored gaps/materials, retained-medium cells, signed direction cues, physical arrows on real/virtual paths, nullable finite-object afocal metrics/focus, native exchange/Geopter preflight, signed edge solve/profile updates, actual PSF and restart recovery, two-mirror parity');
  } else if (process.argv.includes('--endpoints')) {
    let saved=await optical('system_get');
    saved.system.object_distance=300;saved.system.temperature=25;saved.system.pupil_mapping='reference_entrance_pupil';
    saved.system.field_type='object_height';saved.system.fields=[{x:1,y:2,weight:1,vignetting:[0,0,0,0],color:[.2,.5,.8,1]}];
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(saved.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    const endpoint=(name: string)=>page.locator('details.endpoint').filter({has:page.getByRole('heading',{name:`${name} surface`,exact:true})});
    const openEndpoint=async (name: string)=>{const d=endpoint(name);if(await d.getAttribute('open')===null)await d.locator('summary').click();};
    await openEndpoint('Object');await openEndpoint('Image');
    await page.getByRole('spinbutton',{name:'Object surface radius',exact:true}).fill('50');
    await page.getByRole('spinbutton',{name:'Image surface radius',exact:true}).fill('20');
    await page.getByRole('spinbutton',{name:'Image surface conic constant',exact:true}).fill('-1');
    await page.getByRole('textbox',{name:'Image surface even asphere coefficients',exact:true}).fill('0.0001');
    await page.getByRole('spinbutton',{name:'Image surface clear radius',exact:true}).fill('0.6');
    await page.getByRole('checkbox',{name:'Image surface clip rays outside the clear radius',exact:true}).check();
    assert.equal((await optical('system_get')).system.object_surface.radius,0);
    await expect(page.getByRole('spinbutton',{name:/^Image surface draw semi-diameter/})).toHaveAttribute('readonly','');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.image_surface.even).toEqual([.0001]);
    saved=await optical('system_get');
    assert.equal(saved.system.object_surface.radius,50);assert.equal(saved.system.image_surface.radius,20);
    const ray=await optical('trace_ray',{field_index:0});
    assert.ok(Math.abs(ray.object_point[2]-(-300+50-Math.sqrt(2495)))<1e-11);
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    const layout=page.getByRole('img',{name:/^Meridional ray layout/});
    const paths=layout.locator('polyline[stroke-width="1.15"]');
    await expect(paths.first()).toBeVisible();
    const beforeCount=(await paths.first().getAttribute('points'))!.split(' ').length;
    await page.getByRole('checkbox',{name:/^Include object/}).check();
    await expect.poll(async()=>(await paths.first().getAttribute('points'))!.split(' ').length).toBe(beforeCount+1);
    const curve=layout.locator('polyline[stroke="var(--optic-endpoint)"]').last();
    const xs=(await curve.getAttribute('points'))!.split(' ').map(p=>Number(p.split(',')[0]));
    assert.ok(Math.max(...xs)-Math.min(...xs)>1e-4);
    await expect(layout).toContainText('curved image surface');
    await page.screenshot({path:resolve(target,'endpoint-layout.png'),fullPage:true});
    await openExchange();
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('geopter');
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    const projectText=page.getByRole('textbox',{name:'Project text',exact:true});
    await expect.poll(async()=>(await projectText.inputValue()).length).toBeGreaterThan(100);
    const exported=JSON.parse(await projectText.inputValue());
    assert.equal(exported.Assembly['0'].Curvature,.02);
    assert.equal(exported.Assembly['3'].Type,'ASP');assert.deepEqual(exported.Assembly['3'].Coefs,[.0001,...Array(9).fill(0)]);
    await page.getByRole('button',{name:'Import & replace',exact:true}).click();
    await expect(page.getByRole('status').filter({hasText:'Imported geopter project'})).toBeVisible();
    let current=await optical('system_get');
    for(const key of ['object_surface','image_surface']){
      const expected=structuredClone(saved.system[key]);
      for(const terms of ['even','odd'])if(expected[terms].length)expected[terms].push(...Array(10-expected[terms].length).fill(0));
      assert.deepEqual(current.system[key],expected);
    }
    const exchangeState=structuredClone(current.system);
    for(const [label,key] of [['Object','object_surface'],['Image','image_surface'],['Surface 1',null]]){
      const trial=structuredClone(exchangeState);const shape=key?trial[key]:trial.surfaces[0];
      shape.even=Array(11).fill(0);shape.odd=[];
      current=await optical('system_get');await optical('system_set',{system:trial,revision:current.revision});
      await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
      await expect(page.getByRole('button',{name:'Export saved system',exact:true})).toBeDisabled();
      await expect(exchangeDialog().locator('p.note',{hasText:new RegExp(`${label}.*10|10.*${label}`,'i')})).toBeVisible();
      await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('hissabeth');
      await expect(page.getByRole('button',{name:'Export saved system',exact:true})).toBeEnabled();
      await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('geopter');
    }
    current=await optical('system_get');await optical('system_set',{system:exchangeState,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
    await tab('Edit');
    await openEndpoint('Object');await openEndpoint('Image');
    await page.getByRole('checkbox',{name:'Object at infinity',exact:true}).check();
    await expect(endpoint('Object').getByRole('alert')).toContainText('planar object surface');
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    await expect(page.getByRole('spinbutton',{name:'Object surface radius',exact:true})).toHaveValue('50');
    assert.equal((await optical('system_get')).system.object_distance,300);
    await page.getByRole('checkbox',{name:'Object at infinity',exact:true}).uncheck();
    await expect(page.getByRole('spinbutton',{name:'Object distance (mm)',exact:true})).toHaveValue('300');
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    await page.locator('summary').filter({hasText:'Aperture coverage'}).click();
    const coverage=page.getByRole('table',{name:'Saved drawing semi-diameter, clear radius and reached rays for the object, each surface and the image',exact:true});
    await expect(coverage.getByRole('rowheader',{name:'Object',exact:true})).toBeVisible();
    await expect(coverage.getByRole('rowheader',{name:'Image',exact:true})).toBeVisible();
    await page.getByRole('combobox',{name:'Gap after surface',exact:true}).selectOption('2');
    await page.getByRole('combobox',{name:'Solve',exact:true}).selectOption('edge_thickness');
    await page.getByRole('spinbutton',{name:'Edge semi-height',exact:true}).fill('3');
    await page.getByRole('spinbutton',{name:'Solve target',exact:true}).fill('5');
    await expect(page.getByRole('button',{name:'Install solve',exact:true})).toBeEnabled();
    await page.getByRole('button',{name:'Install solve',exact:true}).click();
    const expectedGap=(coefficient: number)=>5-50+Math.sqrt(2491)-9/40-coefficient*81;
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[1].thickness).toBeCloseTo(expectedGap(.0001),10);
    await expect(page.getByRole('spinbutton',{name:/^Surface 2 thickness \(solved:/})).toHaveAttribute('readonly','');
    await page.getByRole('textbox',{name:'Image surface even asphere coefficients',exact:true}).fill('0.0002');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.surfaces[1].thickness).toBeCloseTo(expectedGap(.0002),10);
    current=await optical('system_get');
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('diffraction_psf');
    await expect(page.locator('.analysis-body .note').filter({hasText:'Planar lateral analysis grid'})).toBeVisible();
    const stable=await optical('system_get');
    engine.kill();await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(page.getByRole('img',{name:/^Diffraction PSF/})).toHaveCount(0);
    const stale=structuredClone(stable.system);stale.object_surface.semi_diameter=stale.image_surface.semi_diameter=999;stale.surfaces[1].thickness=999;
    await writeFile(resolve(workspace,'system.json'),JSON.stringify(stale));await unlink(resolve(workspace,'endpoint.json'));await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(page.locator('.analysis-body .note').filter({hasText:'Planar lateral analysis grid'})).toBeVisible();
    const recovered=(await optical('system_get')).system;
    assert.ok(Math.abs(recovered.surfaces[1].thickness-stable.system.surfaces[1].thickness)<1e-11);
    recovered.surfaces[1].thickness=stable.system.surfaces[1].thickness;
    for(const [actual,expected] of [[recovered.object_surface,stable.system.object_surface],[recovered.image_surface,stable.system.image_surface],...recovered.surfaces.map((s: any,i: number)=>[s,stable.system.surfaces[i]])]){
      assert.ok(Math.abs(actual.semi_diameter-expected.semi_diameter)<1e-11);
      actual.semi_diameter=expected.semi_diameter;
    }
    assert.deepEqual(recovered,stable.system);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('button',{name:'Remove solve on gap after surface 2',exact:true}).click();
    current=await optical('system_get');current.system.image_surface={...current.system.image_surface,radius:.1,conic:0,even:[],odd:[],clear_aperture:false};
    await optical('system_set',{system:current.system,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(current.revision);
    await page.locator('summary').filter({hasText:'Aperture coverage'}).click();
    const failures=page.getByRole('table',{name:/^Geometric failures \(/});
    await expect(failures.locator('tbody tr').first()).toBeVisible();
    assert.deepEqual(await failures.locator('tbody tr td:nth-child(3)').allTextContents(),Array(4).fill('Image surface'));
    await page.screenshot({path:resolve(target,'endpoint-coverage.png'),fullPage:true});
    current=await optical('system_get');await optical('system_set',{system:stable.system,revision:current.revision});
    await expect.poll(()=>lastUiResult('system_get')?.system.image_surface.radius).toBe(20);
    assert.deepEqual(errors,[]);
    console.log('PASS: real endpoint editor/draft/apply, actual source/sensor coordinates, full-distance layout toggle, curved Geopter exchange, infinity correction without reset, endpoint coverage/failures, final image-edge solve/profile reapplication, strict JSON, planar FFT disclosure and saved-geometry restart recovery');
  } else if (process.argv.includes('--duplicate-analysis')) {
    const saved=await optical('system_get');
    saved.system.wavelengths=[{value:486.133,weight:1,color:[0,0,1,1]},
      {value:587.562,weight:1,color:[0,1,0,.25]}, {value:587.562,weight:2,color:[1,0,1,0]}];
    saved.system.reference_wavelength=1;
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(saved.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('diffraction_mtf');
    const wavelength=page.getByRole('combobox',{name:'Wavelength',exact:true});
    await wavelength.selectOption('2');
    const color=page.locator('.ledger tbody tr circle');
    await expect(color).toHaveAttribute('fill','rgb(255,0,255)');
    const current=await optical('system_get');current.system.name='Duplicate analysis selection';
    await optical('system_set',{system:current.system,revision:current.revision});
    await expect(page.locator('.doc-inline strong')).toHaveText('Duplicate analysis selection');
    await expect(wavelength).toHaveValue('2');
    await expect(color).toHaveAttribute('fill','rgb(255,0,255)');
    const reordered=await optical('system_get');
    reordered.system.wavelengths=[reordered.system.wavelengths[1],reordered.system.wavelengths[2],reordered.system.wavelengths[0]];
    reordered.system.reference_wavelength=0;
    await optical('system_set',{system:reordered.system,revision:reordered.revision});
    await expect(wavelength).toHaveValue('0');
    await expect(color).toHaveAttribute('fill','rgb(0,255,0)');
    assert.deepEqual(errors,[]);
    console.log('PASS: Analysis duplicate wavelength selection and saved color survive an unrelated revision; value-based remapping still follows reordered entries');
  } else if (process.argv.includes('--silica-export')) {
    const saved=await optical('system_get');
    saved.system.object_distance=300;saved.system.temperature=25;saved.system.pupil_mapping='reference_entrance_pupil';
    saved.system.object_material='FUSED_SILICA';
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(saved.revision);
    await openExchange();
    const format=page.getByRole('combobox',{name:'Format',exact:true});
    const button=page.getByRole('button',{name:'Export saved system',exact:true});
    await format.selectOption('geopter');
    await expect(button).toBeDisabled();
    await expect(page.locator('.note').filter({hasText:/Object material.*FUSED_SILICA/})).toBeVisible();
    const current=await optical('system_get');current.system.object_material='AIR';current.system.surfaces[0].material='FUSED_SILICA';
    await optical('system_set',{system:current.system,revision:current.revision});
    await expect(page.locator('.note').filter({hasText:/Surface 1 material.*FUSED_SILICA/})).toBeVisible();
    await expect(button).toBeDisabled();
    assert.equal(uiCalls.get('project_export')||0,0);
    await format.selectOption('hissabeth');
    await expect(button).toBeEnabled();await button.click();
    await expect.poll(()=>page.getByRole('textbox',{name:'Project text',exact:true}).inputValue()).toContain('FUSED_SILICA');
    assert.deepEqual(errors,[]);
    console.log('PASS: silica object/surface Geopter export preflight identifies the medium and prevents dispatch; native export remains available');
  } else if (process.argv.includes('--sphero-clipping')) {
    const saved=await optical('system_get');
    saved.system.pupil.value=4;saved.system.surfaces[0].aperture=.6;
    saved.system.wavelengths.push({...saved.system.wavelengths[1],weight:0,color:[.8,.2,.7,0]});
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await expect.poll(()=>lastUiResult('system_get')?.revision).toBeGreaterThan(saved.revision);
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('spherochromatism');
    const chart=page.getByRole('img',{name:/^Spherochromatism:/});
    await expect(chart).toBeVisible();
    const data=lastUiResult('spherochromatism');
    const invalid=data.curves.flatMap((c: any)=>c.points.filter((p: any)=>p.error));
    assert.ok(invalid.length>0);
    assert.ok(data.curves.every((c: any)=>c.points.some((p: any)=>p.error)&&c.points.some((p: any)=>p.focus!==null)));
    await expect(page.locator('.problem-list tbody tr')).toHaveCount(invalid.length);
    for(let i=0;i<4;i++)await expect(page.locator('.problem-list tbody tr').filter({hasText:`${i+1}: ${data.curves[i].wavelength} nm`}).first()).toBeVisible();
    const unique=new Set(invalid.map((p: any)=>p.pupil));
    await expect(chart).toHaveAttribute('aria-label',new RegExp(`; \\d+ valid samples, ${unique.size} invalid$`));
    const legend=page.getByRole('list',{name:'Spherochromatism legend',exact:true});
    await expect(legend.locator('li.reflect-key')).toContainText(`▲ ${unique.size} `);
    await expect(page.locator('.ledger tbody tr')).toHaveCount(4);
    await expect(legend.locator('li',{hasText:'╌╌'})).toHaveCount(1);
    await page.screenshot({path:resolve(target,'project-metadata-clipped-sphero.png'),fullPage:true});
    assert.deepEqual(errors,[]);
    console.log(`PASS: four real clipped sphero curves retain valid prefixes; ${invalid.length} wavelength-indexed errors and ${unique.size} invalid pupil markers, including a zero-weight entry`);
  } else if (process.argv.includes('--project-metadata')) {
    const rgba = [[.923456789012345,.123456789012345,.2,0],[.1,.812345678901234,.2,.25],[.9,.7,.1,.5],[.1,.2,.9,1]];
    let saved = await optical('system_get');
    saved.system.object_distance=300; saved.system.temperature=25;
    saved.system.pupil_mapping='reference_entrance_pupil';
    saved.system.pupil.value=2;
    saved.system.wavelengths=[656.273,587.562,587.562,486.133].map((value,i)=>({value,weight:[1,1,2,0][i],color:rgba[i]}));
    saved.system.reference_wavelength=1;
    saved.system.fields=[0,1].map((i)=>({x:0,y:0,weight:1,vignetting:[0,0,0,0],color:rgba[i]}));
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await expect(page.getByLabel('Wavelength 4 color',{exact:true})).toBeVisible();
    await page.getByLabel('Object material',{exact:true}).fill('1.500000:60.000000');
    await page.getByLabel('Object label',{exact:true}).fill('Submerged emitter');
    await page.getByLabel('Image label',{exact:true}).fill('Measured detector');
    assert.equal((await optical('system_get')).system.object_material,'AIR');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.object_material).toBe('1.500000:60.000000');
    saved=await optical('system_get');
    assert.deepEqual(saved.system.wavelengths.map((w: any)=>w.color),rgba);
    assert.deepEqual(saved.system.fields.map((f: any)=>f.color),rgba.slice(0,2));
    const colorInput=page.getByLabel('Wavelength 1 color',{exact:true});
    await colorInput.evaluate(el=>el.dispatchEvent(new Event('input',{bubbles:true})));
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    await colorInput.evaluate(el=>{(el as HTMLInputElement).value='#2468ac';el.dispatchEvent(new Event('input',{bubbles:true}));});
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    rgba[0]=[36/255,104/255,172/255,0];
    await expect.poll(async()=>(await optical('system_get')).system.wavelengths[0].color).toEqual(rgba[0]);
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    const layout=page.getByRole('img',{name:/^Meridional ray layout/});
    await expect(layout).toContainText('Submerged emitter in 1.500000:60.000000');
    await expect(layout).toContainText('Measured detector');
    const strokes=await layout.locator('polyline[stroke-width="1.15"]').evaluateAll(els=>els.map(el=>el.getAttribute('stroke')));
    assert.deepEqual(strokes,Array(7).fill('rgb(235,31,51)').concat(Array(7).fill('rgb(26,207,51)')));
    await page.locator('.view-list').getByRole('tab',{name:'Spot diagram',exact:true}).click();
    await page.getByRole('combobox',{name:'Wavelength',exact:true}).selectOption('2');
    const mono=page.getByRole('img',{name:/^Spot diagram of/});
    await expect(mono).toBeVisible();
    await expect(page.locator('.legend[role="status"]')).toContainText('587.562');
    await expect.poll(()=>mono.evaluate(el=>(el as HTMLCanvasElement).getContext('2d')!.fillStyle)).toBe('#e6b31a');
    await page.getByRole('combobox',{name:'View',exact:true}).selectOption('all');
    await expect(page.getByRole('img',{name:/^Polychromatic spot diagram/})).toBeVisible();
    await expect(page.locator('.ledger tbody tr')).toHaveCount(3);
    assert.deepEqual(lastUiResult('polychromatic_spot').failures.map((c: any)=>c.color),rgba.slice(0,3));
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('spherochromatism');
    const sphero=()=>page.getByRole('img',{name:/^Spherochromatism:/});
    await expect(sphero()).toBeVisible();
    for(const name of ['Field','Wavelength','Spectral mode']) await expect(page.getByRole('combobox',{name,exact:true})).toHaveCount(0);
    await expect(page.locator('.ledger tbody tr')).toHaveCount(4);
    const data=lastUiResult('spherochromatism');
    assert.equal(data.curves.length,4);
    assert.deepEqual(data.curves.map((c: any)=>c.color),rgba);
    // The chart is a canvas: its legend names each curve and marks the zero-weight one dashed.
    const keys=(await page.getByRole('list',{name:'Spherochromatism legend',exact:true}).locator('li').allTextContents()).map(k=>k.trim());
    assert.equal(keys.length,4);
    assert.ok(keys.slice(0,3).every(k=>k.startsWith('━━'))&&keys[3].startsWith('╌╌'),JSON.stringify(keys));
    // Curves are plotted against the common reference focus, so duplicate wavelengths coincide and others do not.
    const y=(i: number)=>data.curves[i].points[0].focus-data.reference_focus;
    assert.notEqual(y(0),y(1));
    assert.equal(y(1),y(2));
    assert.ok(Math.abs(data.curves[0].points[0].focus-data.reference_focus)>1e-5);
    await page.screenshot({path:resolve(target,'project-metadata-spherochromatism.png'),fullPage:true});
    // A response computed for the old selection cannot replace a newer view.
    analysisGate={name:'spherochromatism',stage:'after'};
    await page.getByRole('button',{name:'Recompute',exact:true}).click();
    await expect.poll(()=>gatedAnalysis?.name).toBe('spherochromatism');
    await pickAnalysis('longitudinal_aberration');
    await expect(page.getByRole('img',{name:/^Longitudinal spherical aberration:/})).toBeVisible();
    resumeAnalysis();
    await expect.poll(()=>gatedAnalysis).toBe(null);
    await expect(sphero()).toHaveCount(0);
    await pickAnalysis('spherochromatism');
    await expect(sphero()).toBeVisible();
    holdUiReads=true;
    await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={name:'spherochromatism',stage:'before'};
    await page.getByRole('button',{name:'Recompute',exact:true}).click();
    await expect.poll(()=>gatedAnalysis?.name).toBe('spherochromatism');
    saved=await optical('system_get');saved.system.name='Immersed project revision race';
    await optical('system_set',{system:saved.system,revision:saved.revision});
    resumeAnalysis();
    await expect(page.getByRole('alert').filter({hasText:/saved system is at revision/})).toBeVisible();
    await expect(sphero()).toHaveCount(0);
    resumeUiReads();
    await expect(sphero()).toBeVisible();
    engine.kill();await new Promise(r=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible();
    await expect(sphero()).toHaveCount(0);
    await unlink(resolve(workspace,'endpoint.json'));await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await expect(page.locator('#an-kind-spherochromatism')).toHaveAttribute('aria-checked','true');
    await expect(sphero()).toBeVisible();
    saved=await optical('system_get');
    assert.equal(saved.system.object_label,'Submerged emitter');
    assert.deepEqual(saved.system.wavelengths.map((w: any)=>w.color),rgba);
    await openExchange();
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('geopter');
    await page.getByRole('button',{name:'Export saved system',exact:true}).click();
    const text=page.getByRole('textbox',{name:'Project text',exact:true});
    await expect.poll(async()=>(await text.inputValue()).length).toBeGreaterThan(100);
    await page.getByRole('button',{name:'Import & replace',exact:true}).click();
    await expect(page.getByRole('status').filter({hasText:'Imported geopter project'})).toBeVisible();
    let current=await optical('system_get');
    for(const key of ['object_material','object_label','image_label','fields','wavelengths']) assert.deepEqual(current.system[key],saved.system[key]);
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('hissabeth');
    for(const key of ['object_material','color']) {
      const broken=structuredClone(current.system);
      if(key==='object_material')delete broken.object_material;else broken.fields[0].color=[0,0,0,1.1];
      await text.fill(JSON.stringify(broken));
      await page.getByRole('button',{name:'Import & replace',exact:true}).click();
      await expect(page.getByRole('alert').filter({hasText:'Import failed'})).toBeVisible();
      assert.deepEqual(await optical('system_get'),current);
    }
    current.system.temperature=20;
    await optical('system_set',{system:current.system,revision:current.revision});
    await expect.poll(()=>uiResults.findLast(r=>r.name==='system_get')?.result.system.temperature).toBe(20);
    await page.getByRole('combobox',{name:'Format',exact:true}).selectOption('geopter');
    await expect(page.getByRole('button',{name:'Export saved system',exact:true})).toBeDisabled();
    assert.deepEqual(errors,[]);
    console.log('PASS: real project editor draft/save, RGB edit with alpha/precision retention, indexed duplicate-field layout colors, duplicate spectral colors, four sphero curves/common reference/zero-weight styling, late-response and revision rejection, offline/restart, Geopter exchange and atomic invalid native imports');
  } else if (process.argv.includes('--spectrum-sampling') || process.argv.includes('--spectrum-maximum') || process.argv.includes('--spot-aspect')) {
    const spotSvg = () => page.getByRole('img', {name:/^Spot diagram of/});
    const polySvg = () => page.getByRole('img', {name:/^Polychromatic spot diagram/});
    const geoSvg = () => page.getByRole('img', {name:/^Geometric MTF along/});
    const setNumber = async (locator: import('@playwright/test').Locator, value: number) => { await locator.fill(String(value)); await locator.press('Tab'); };
    if (!process.argv.includes('--spectrum-maximum') && !process.argv.includes('--spot-aspect')) {
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    const mapping=page.getByRole('combobox',{name:'Pupil ray mapping',exact:true});
    await expect(mapping).toHaveValue('real_stop');
    await page.getByLabel('Surface 2 is the aperture stop',{exact:true}).check();
    await mapping.selectOption('reference_entrance_pupil');
    assert.equal((await optical('system_get')).system.pupil_mapping,'real_stop');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.pupil_mapping).toBe('reference_entrance_pupil');
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    const firstOrder=await optical('paraxial');
    const chiefReference=(await optical('system_get')).system;
    const referenceWavelength=chiefReference.wavelengths[chiefReference.reference_wavelength].value;
    const referenceRay=await optical('trace_ray',{x:0,y:.8*firstOrder.entrance_pupil_radius,field_index:0,wavelength:referenceWavelength});
    await mapping.selectOption('real_stop');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.pupil_mapping).toBe('real_stop');
    await expect(page.getByRole('button',{name:'Apply changes',exact:true})).toBeDisabled();
    const realStopRay=await optical('trace_ray',{x:0,y:.8*firstOrder.entrance_pupil_radius,field_index:0,wavelength:referenceWavelength});
    assert.ok(Math.abs(realStopRay.segments[1].point[1]-referenceRay.segments[1].point[1])>1e-5);
    assert.ok(Math.abs((await optical('paraxial')).efl-firstOrder.efl)<1e-12);
    await page.locator('.view-list').getByRole('tab',{name:'Spot diagram',exact:true}).click();
    await expect(spotSvg()).toBeVisible();
    await page.getByRole('combobox',{name:'Ray pattern',exact:true}).selectOption('hexapolar');
    await expect(spotSvg()).toHaveAttribute('aria-label', /of 217 transmitted rays/);
    // Hold a real computed response while a newer sampling request completes.
    analysisGate={name:'spot_diagram',stage:'after'};
    await setNumber(page.getByRole('spinbutton',{name:/^Rings/}),4);
    await expect.poll(()=>gatedAnalysis?.name).toBe('spot_diagram');
    await expect(spotSvg()).toHaveCount(0);
    await setNumber(page.getByRole('spinbutton',{name:/^Rings/}),5);
    await expect(spotSvg()).toHaveAttribute('aria-label', /of 91 transmitted rays/);
    resumeAnalysis();
    await expect.poll(()=>gatedAnalysis).toBe(null);
    await page.evaluate(()=>new Promise(requestAnimationFrame));
    await expect(spotSvg()).toHaveAttribute('aria-label', /of 91 transmitted rays/);
    await page.getByRole('combobox',{name:'View',exact:true}).selectOption('all');
    await expect(polySvg()).toHaveAttribute('aria-label', /of 273 transmitted rays/);
    await expect(page.locator('.ledger tbody tr')).toHaveCount(3);
    const poly=lastUiResult('polychromatic_spot');
    assert.equal(poly.sampling.kind,'hexapolar');
    assert.equal(poly.sampled_rays,273);
    assert.ok(Math.abs(poly.weights.reduce((a: number,b: number)=>a+b,0)-poly.transmitted_weight)<1e-12);
    await page.getByRole('combobox',{name:'View',exact:true}).selectOption('single');
    await page.getByRole('combobox',{name:'Wavelength',exact:true}).selectOption('2');
    await expect(spotSvg()).toBeVisible();
    // Preserve wavelength by value and ray sampling while the saved spectrum is reordered.
    let saved=await optical('system_get');
    const selected=saved.system.wavelengths[2].value;
    saved.system.wavelengths=[{value:selected,weight:1,color:[1,0,0,1]},{value:selected,weight:2,color:[0,1,0,.25]},{value:486.1327,weight:.5,color:[0,0,1,.5]},{value:435.834,weight:0,color:[.5,0,.8,1]}];
    saved.system.reference_wavelength=1;
    saved.system.fields[2].x=3;saved.system.fields[2].y=4;
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await expect(page.getByRole('combobox',{name:'Wavelength',exact:true})).toHaveValue('0');
    await expect(page.getByRole('combobox',{name:'Ray pattern',exact:true})).toHaveValue('hexapolar');
    await expect(page.getByRole('spinbutton',{name:/^Rings/})).toHaveValue('5');
    await expect(spotSvg()).toHaveAttribute('aria-label', /of 91 transmitted rays/);
    await page.getByRole('combobox',{name:'View',exact:true}).selectOption('all');
    await expect(polySvg()).toHaveAttribute('aria-label', /of 273 transmitted rays/);
    await expect(page.locator('.ledger tbody tr')).toHaveCount(3); // duplicate λ entries plus one distinct active λ
    assert.equal(lastUiResult('polychromatic_spot').failures.length,3); // zero weight is absent

    await page.locator('.view-list').getByRole('tab',{name:'MTF',exact:true}).click();
    await expect(geoSvg()).toBeVisible();
    await page.getByRole('combobox',{name:'Spectral mode',exact:true}).selectOption('poly');
    await expect(page.locator('.ledger tbody tr')).toHaveCount(3);
    await expect(page.getByRole('combobox',{name:'Wavelength',exact:true})).toHaveCount(0);
    await page.getByRole('combobox',{name:'Ray pattern',exact:true}).selectOption('hexapolar');
    await setNumber(page.getByRole('spinbutton',{name:/^Rings/}),3);
    await expect(geoSvg()).toBeVisible();
    // Replies can arrive out of order (the 8-ring run outlasts the 3-ring one); the view keeps only the latest request.
    await expect.poll(()=>uiResults.findLast(r=>r.name==='geometric_mtf'&&r.args.sampling.rings===3)?.result.rays).toBe(111);
    const maximum=page.getByRole('spinbutton',{name:/^Max frequency/});
    await setNumber(maximum,.25);
    await expect.poll(()=>lastUiResult('geometric_mtf')?.frequencies.at(-1)).toBe(.25);
    await expect(geoSvg().locator('text[text-anchor="middle"]').filter({hasText:/^0\.25$/})).toBeVisible();
    const callsBeforeInvalid=uiCalls.get('geometric_mtf');
    await setNumber(maximum,0);
    await expect(maximum).toHaveValue('0.25');
    assert.equal(uiCalls.get('geometric_mtf'),callsBeforeInvalid);
    // Old axis response must never replace the current curve or its provenance.
    analysisGate={name:'geometric_mtf',stage:'after'};
    await page.getByRole('combobox',{name:/^Axis/}).selectOption('x');
    await expect.poll(()=>gatedAnalysis?.name).toBe('geometric_mtf');
    await expect(geoSvg()).toHaveCount(0);
    await page.getByRole('combobox',{name:/^Axis/}).selectOption('y');
    await expect(geoSvg()).toHaveAttribute('aria-labelledby','mtf-svg-title');
    await expect(geoSvg().locator('title')).toContainText('global y');
    resumeAnalysis();
    await expect.poll(()=>gatedAnalysis).toBe(null);
    await page.evaluate(()=>new Promise(requestAnimationFrame));
    await expect(geoSvg().locator('title')).toContainText('global y');
    // Dispatch the captured request only after another real writer advances the engine.
    holdUiReads=true;
    await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={name:'geometric_mtf',stage:'before'};
    await setNumber(maximum,50);
    await expect.poll(()=>gatedAnalysis?.name).toBe('geometric_mtf');
    saved=await optical('system_get');saved.system.name='Spectrum revision race';
    await optical('system_set',{system:saved.system,revision:saved.revision});
    resumeAnalysis();
    await expect(page.getByRole('alert').filter({hasText:/MTF: the saved system is at revision/})).toBeVisible();
    await expect(geoSvg()).toHaveCount(0);
    resumeUiReads();
    await expect(page.locator('.doc-inline strong')).toHaveText('Spectrum revision race');
    await expect(geoSvg()).toBeVisible();
    saved=await optical('system_get');
    await expect(page.getByText(new RegExp(`Revision ${saved.revision} · Field`))).toBeVisible();
    await expect(page.getByRole('combobox',{name:'Spectral mode',exact:true})).toHaveValue('poly');
    await expect(page.getByRole('spinbutton',{name:/^Rings/})).toHaveValue('3');

    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    await pickAnalysis('diffraction_mtf');
    await page.getByRole('combobox',{name:'Field',exact:true}).selectOption('2');
    await page.getByRole('combobox',{name:'Spectral mode',exact:true}).selectOption('poly');
    await expect(page.locator('.analysis-body')).toHaveAttribute('aria-busy','false');
    await expect(page.getByRole('img',{name:/^Diffraction MTF/})).toBeVisible();
    await expect(page.locator('.ledger tbody tr')).toHaveCount(3);
    await expect(page.getByRole('combobox',{name:'Ray pattern',exact:true})).toHaveCount(0);
    await expect(page.getByRole('combobox',{name:'Wavelength',exact:true})).toHaveCount(0);
    await expect(page.getByText(/Local basis:/)).toBeVisible();
    await expect(page.getByText('Sampling limit',{exact:true})).toBeVisible();
    const diffraction=lastUiResult('diffraction_mtf');
    assert.equal(diffraction.components.length,3);
    assert.equal(diffraction.pupil_grid,32);
    assert.equal(diffraction.max_frequency,diffraction.sampling_limit);
    assert.ok(Math.abs(diffraction.frame.tangential[0])>.1);
    assert.ok(Math.abs(diffraction.frame.tangential[1])>.1);
    await page.screenshot({path:resolve(target,'spectrum-sampling-diffraction.png'),fullPage:true});
    await pickAnalysis('encircled_energy');
    await page.getByRole('combobox',{name:'Ray pattern',exact:true}).selectOption('hexapolar');
    await setNumber(page.getByRole('spinbutton',{name:/^Rings/}),2);
    await expect(page.getByRole('img',{name:/^Encircled energy/})).toBeVisible();
    await expect.poll(()=>uiResults.findLast(r=>r.name==='encircled_energy'&&r.args.sampling?.rings===2)?.result.sampled_rays).toBe(19);
    // Every AnalysisPanel outcome uses actual reply revision, not the header's live value.
    holdUiReads=true;
    await expect.poll(()=>dispatchingUiReads).toBe(0);
    analysisGate={name:'encircled_energy',stage:'before'};
    await setNumber(page.getByRole('spinbutton',{name:/^Rings/}),3);
    await expect.poll(()=>gatedAnalysis?.name).toBe('encircled_energy');
    saved=await optical('system_get');saved.system.name='Energy revision race';
    await optical('system_set',{system:saved.system,revision:saved.revision});
    resumeAnalysis();
    await expect(page.getByRole('alert').filter({hasText:/^Encircled energy: the saved system is at revision/})).toBeVisible();
    await expect(page.getByRole('img',{name:/^Encircled energy/})).toHaveCount(0);
    resumeUiReads();
    await expect(page.locator('.doc-inline strong')).toHaveText('Energy revision race');
    await expect(page.getByRole('img',{name:/^Encircled energy/})).toBeVisible();
    await expect(page.getByRole('spinbutton',{name:/^Rings/})).toHaveValue('3');
    await expect.poll(()=>lastUiResult('encircled_energy')?.sampled_rays).toBe(37);
    await page.locator('.view-list').getByRole('tab',{name:'MTF',exact:true}).click();
    await expect(geoSvg()).toBeVisible();
    engine.kill();await new Promise((r)=>engine.once('exit',r));
    await expect(page.getByText('Engine offline',{exact:true})).toBeVisible({timeout:5000});
    await expect(geoSvg()).toHaveCount(0);
    await unlink(resolve(workspace,'endpoint.json')).catch(()=>{});
    await startEngine();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible({timeout:5000});
    await expect(geoSvg()).toBeVisible();
    saved=await optical('system_get');
    await expect(page.getByText(new RegExp(`Revision ${saved.revision} · Field`))).toBeVisible();
    await expect(page.getByRole('combobox',{name:'Spectral mode',exact:true})).toHaveValue('poly');
    await expect(page.getByRole('spinbutton',{name:/^Rings/})).toHaveValue('3');
    await page.screenshot({path:resolve(target,'spectrum-sampling-mtf.png'),fullPage:true});
    }
    if (process.argv.includes('--spectrum-maximum') || process.argv.includes('--spot-aspect')) {
    // Exercise the largest grid with all 32 active wavelengths through Rust and canvas.
    const wide=process.argv.includes('--spot-aspect');
    const waveCount=wide?1:32, grid=wide?65:129;
    let saved=await optical('system_get');
    const plane={...saved.system.surfaces[0],radius:0,thickness:10,material:'AIR',aperture:2,clear_aperture:false,conic:0,even:[],odd:[],gap_solve:{kind:'fixed'}};
    saved.system.surfaces=[plane,{...plane}];saved.system.stop_index=0;
    saved.system.object_distance=null;saved.system.fields=[{x:0,y:0,weight:1,vignetting:[0,0,0,0],color:[.2,.5,.8,1]}];
    saved.system.pupil={kind:'entrance_pupil_diameter',value:2};
    saved.system.wavelengths=Array.from({length:waveCount},()=>({value:587.562,weight:1,color:[.85,.8,0,0]}));saved.system.reference_wavelength=0;
    await optical('system_set',{system:saved.system,revision:saved.revision});
    await page.locator('.view-list').getByRole('tab',{name:'Spot diagram',exact:true}).click();
    await page.getByRole('combobox',{name:'Ray pattern',exact:true}).selectOption('grid');
    await setNumber(page.getByRole('spinbutton',{name:/^Diameter points/}),grid);
    await page.getByRole('combobox',{name:'View',exact:true}).selectOption('all');
    let gridCount=0;
    for(let i=0;i<grid;i++)for(let j=0;j<grid;j++)if((2*i/(grid-1)-1)**2+(2*j/(grid-1)-1)**2<=1)gridCount++;
    await expect(polySvg()).toHaveAttribute('aria-label',new RegExp(`of ${waveCount*gridCount} transmitted rays`),{timeout:60000});
    const pixels=await polySvg().evaluate(async(el)=>{await new Promise(requestAnimationFrame);const canvas=el as HTMLCanvasElement;const ctx=canvas.getContext('2d')!;return ctx.getImageData(0,0,canvas.width,canvas.height).data.reduce((n: number,v: number,i: number)=>n+(i%4===3&&v>0?1:0),0);});
    assert.ok(pixels>1000);
    if(wide) {
      const picture=await polySvg().screenshot({path:resolve(target,'spectrum-spot-wide.png')});
      const bounds=await page.evaluate(async(base64)=>{
        const img=new Image();img.src='data:image/png;base64,'+base64;await img.decode();
        const c=document.createElement('canvas');c.width=img.width;c.height=img.height;const ctx=c.getContext('2d')!;ctx.drawImage(img,0,0);
        const pixels=ctx.getImageData(0,0,c.width,c.height).data;let x0=c.width,x1=0,y0=c.height,y1=0;
        for(let y=0;y<c.height;y++)for(let x=0;x<c.width;x++){const i=4*(y*c.width+x);if(pixels[i]>pixels[i+2]+50&&pixels[i+1]>pixels[i+2]+50&&pixels[i+3]>0){x0=Math.min(x0,x);x1=Math.max(x1,x);y0=Math.min(y0,y);y1=Math.max(y1,y);}}
        return {ratio:x1>x0&&y1>y0?(x1-x0)/(y1-y0):null,width:c.width,height:c.height};
      },picture.toString('base64'));
      assert.ok(bounds.width/bounds.height>2,JSON.stringify(bounds));assert.ok(bounds.ratio!==null&&Math.abs(bounds.ratio-1)<.03,JSON.stringify(bounds));
      console.log('PASS: wide CSS canvas '+bounds.width+'x'+bounds.height+', rendered circular spot aspect '+bounds.ratio);
    } else {
      await page.screenshot({path:resolve(target,'spectrum-sampling-maximum-spot.png'),fullPage:true});
      console.log('PASS: maximum 129 grid / 32 wavelengths, '+waveCount*gridCount+' actual Rust intercepts drawn on canvas');
    }
    }
    for(const request of uiRequests) {
      if(['spot_diagram','polychromatic_spot','geometric_mtf','encircled_energy'].includes(request.name)) {
        assert.ok(request.args.sampling);assert.ok(!('grid' in request.args));
      }
      if(['geometric_mtf','diffraction_mtf'].includes(request.name)) {
        assert.ok(request.args.spectrum);assert.ok(!('wavelength' in request.args));
      }
    }
    assert.deepEqual(errors,[]);
    if (!process.argv.includes('--spectrum-maximum') && !process.argv.includes('--spot-aspect')) console.log('PASS: grid/hex sampling and weighted spots/energy; duplicate and zero spectral weights; mono/poly geometric and oblique diffraction MTF; sub-unit frequency labels; late-response cancellation; real engine-ahead revisions discarded then recovered; selection preservation and restart/offline recovery; no browser exceptions');
  } else if (process.argv.includes('--apertures')) {
    const initial = await optical('system_get');
    const plane = { ...structuredClone(initial.system.surfaces[0]), radius: 0, thickness: 10, material: 'AIR', aperture: 1, clear_aperture: false, semi_diameter: 999, conic: 0, even: [], odd: [] };
    const second = { ...structuredClone(plane), aperture: 2, clear_aperture: true };
    const system = { ...initial.system, surfaces: [plane, second], fields: [{ x: 0, y: Math.atan(.1) * 180 / Math.PI, weight: 1, vignetting: [0,0,0,0],color:[.2,.5,.8,1] }], pupil: {kind: 'entrance_pupil_diameter', value: 10}, object_distance: null, stop_index: 0 };
    await optical('system_set', {system, revision: initial.revision});
    await page.reload();
    await expect(page.getByText('Engine connected', {exact:true})).toBeVisible();
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    const drawing = page.getByLabel('Surface 2 draw semi-diameter (derived, read-only)', {exact:true});
    await expect(drawing).toHaveAttribute('readonly','');
    assert.ok(Math.abs(Number(await drawing.inputValue())-6)<1e-8);
    const coverage = page.locator('details').filter({has:page.locator('summary').filter({hasText:/^Aperture coverage$/})});
    await coverage.locator('summary').click();
    await expect(coverage.getByText('No geometric failures.',{exact:true})).toBeVisible();
    await expect(coverage).toContainText('5 of 5 rays traced completely');
    failRefreshAfter = 'vignetting_update';
    await page.getByRole('button',{name:'Auto vignetting',exact:true}).click();
    const pending = page.getByRole('alert').filter({ hasText: /Your change was saved, but the view could not refresh/ });
    await expect(pending).toBeVisible();
    await expect(page.getByRole('heading',{name:/Computed boundaries/})).toBeVisible();
    await expect(coverage).not.toContainText('5 of 5 rays traced completely');
    await expect(page.getByRole('button',{name:'Auto vignetting',exact:true})).toBeDisabled();
    const updated = await optical('system_get');
    const expected = [.8,.4,1-Math.sqrt(3)/5,1-Math.sqrt(3)/5];
    updated.system.fields[0].vignetting.forEach((v: number,i: number)=>assert.ok(Math.abs(v-expected[i])<2e-9));
    assert.equal(uiCalls.get('vignetting_update'),1);
    resumeUiReads();
    await expect(pending).not.toBeVisible();
    await expect.poll(async()=>Number(await drawing.inputValue())).toBeLessThan(6);
    await expect(coverage.getByText('No geometric failures.',{exact:true})).toBeVisible();
    await expect(page.getByLabel('Surface 2 clear radius',{exact:true})).toHaveValue('2');
    await page.getByRole('button',{name:'Clear vignetting',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.fields[0].vignetting).toEqual([0,0,0,0]);
    // A dirty draft no longer blocks vignetting (it is applied first); enlarged boundaries have no input floor.
    await page.getByLabel('Surface 2 clear radius',{exact:true}).fill('10');
    await expect(page.getByRole('button',{name:'Auto vignetting',exact:true})).toBeEnabled();
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect(page.getByRole('button',{name:'Auto vignetting',exact:true})).toBeEnabled();
    await page.getByRole('button',{name:'Auto vignetting',exact:true}).click();
    await expect.poll(async()=>(await optical('system_get')).system.fields[0].vignetting[1]).toBeLessThan(-1);
    const vig = page.getByLabel('Field 1 vignetting lower y',{exact:true});
    await expect(vig).not.toHaveAttribute('min', /.+/);
    await expect(vig).not.toHaveAttribute('max', /.+/);
    // A blocked chief rejects the whole automatic update and retains the saved revision.
    await page.getByLabel('Surface 2 clear radius',{exact:true}).fill('0.5');
    await page.getByRole('button',{name:'Apply changes',exact:true}).click();
    await expect(page.getByRole('button',{name:'Auto vignetting',exact:true})).toBeEnabled();
    const beforeFailure=await optical('system_get');
    await page.getByRole('button',{name:'Auto vignetting',exact:true}).click();
    await expect(page.getByRole('alert').filter({hasText:'chief ray'})).toBeVisible();
    assert.deepEqual(await optical('system_get'),beforeFailure);
    // Geometric failures report reached prefixes; the clipping radius remains independent.
    const bad=structuredClone(beforeFailure.system);
    bad.fields=[{x:0,y:0,weight:1,vignetting:[0,0,0,0],color:[.2,.5,.8,1]}];
    bad.surfaces[1].radius=1; bad.surfaces[1].clear_aperture=false;
    await optical('system_set',{system:bad,revision:beforeFailure.revision});
    await page.reload();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await coverage.locator('summary').click();
    await expect(coverage).toContainText('1 of 5 rays traced completely');
    await expect(coverage.getByRole('heading',{name:'Geometric failures (4)',exact:true})).toBeVisible();
    await expect(page.getByLabel('Surface 2 draw semi-diameter (derived, read-only)',{exact:true})).toHaveValue('0');
    await page.screenshot({path:resolve(target,'apertures-coverage.png'),fullPage:true});
    // Render all analyses changed by this batch against a finite, skew-field prescription.
    const now=await optical('system_get');
    const local=structuredClone(initial.system);
    local.object_distance=200; local.fields=[{x:1.8,y:2.4,weight:1,vignetting:[0,0,0,0],color:[.2,.5,.8,1]}];
    local.surfaces[1].thickness=70;
    await optical('system_set',{system:local,revision:now.revision});
    await page.reload();
    await expect(page.getByText('Engine connected',{exact:true})).toBeVisible();
    await page.locator('.view-list').getByRole('tab',{name:'Analysis',exact:true}).click();
    for(const kind of ['ray_fan','opd_fan','astigmatism','diffraction_mtf','distortion','wavefront','diffraction_psf']) {
      await pickAnalysis(kind);
      await expect(page.locator('.analysis-body')).toHaveAttribute('aria-busy','false');
      await expect(page.locator('.analysis-body').getByRole('alert')).toHaveCount(0);
      if(['ray_fan','opd_fan','astigmatism','diffraction_mtf'].includes(kind)) await expect(page.getByText(/Local basis:/)).toBeVisible();
      if(kind==='distortion') await expect(page.getByText(/paraxial chief-ray intercept at the stored image plane/).last()).toBeVisible();
    }
    await pickAnalysis('ray_fan');
    await expect(page.locator('.analysis-body')).toHaveAttribute('aria-busy','false');
    await page.screenshot({path:resolve(target,'apertures-local-fan.png'),fullPage:true});
    assert.deepEqual(errors,[]);
    console.log('PASS: separate physical/drawing radii; revision-matched partial coverage; auto/clear, negative factors, dirty guard, atomic chief rejection, confirmed-write refresh recovery without duplicate; finite skew-field local analyses and wavefront/PSF; no browser exceptions');
  } else if (process.argv.includes('--layout-wavelength')) {
    const snapshot = await optical('system_get');
    const reference = snapshot.system.wavelengths[snapshot.system.reference_wavelength].value;
    await expect(page.getByText(`λ ${reference} nm`, { exact: true })).toBeVisible();
    await page.locator('.view-list').getByRole('tab', { name: 'Spot diagram', exact: true }).click();
    const wavelength = page.getByRole('combobox', { name: 'Wavelength', exact: true });
    await expect(wavelength).toHaveValue(String(snapshot.system.reference_wavelength));
    await wavelength.selectOption('0');
    snapshot.system.name = 'Wavelength selection preserved';
    await optical('system_set', { system: snapshot.system, revision: snapshot.revision });
    // The toolbar shows the adopted system's name.
    await expect(page.locator('.doc-inline strong')).toHaveText(snapshot.system.name);
    await expect(wavelength).toHaveValue('0');
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    await expect(page.getByText(`λ ${reference} nm`, { exact: true })).toBeVisible();
    assert.deepEqual(errors, []);
    console.log('PASS: initial wavelength is reference; saved-system adoption preserves selection; layout label remains reference after spot wavelength change');
  } else if (process.argv.includes('--solve-recovery')) {
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('combobox', { name: 'Source gap', exact: true }).selectOption('2');
    await page.getByLabel('Pickup scale', { exact: true }).fill('0.05');
    await page.getByLabel('Pickup offset', { exact: true }).fill('2.5');
    const initial = await optical('system_get');
    await page.getByLabel('Surface 1 radius', { exact: true }).fill('60');
    freezeAfterRevision = initial.revision;
    initial.system.name = 'External revision while editing';
    await optical('system_set', { system: initial.system, revision: initial.revision });
    await expect(page.getByRole('button', { name: 'Discard draft and reload', exact: true })).toBeVisible();
    await page.getByLabel('Surface 1 radius', { exact: true }).fill(String(initial.system.surfaces[0].radius));
    await expect(page.getByRole('button', { name: 'Install solve', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Paraxial focus', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Apply changes', exact: true })).toBeDisabled();
    resumeUiReads();
    await expect(page.locator('.doc-inline strong')).toHaveText(initial.system.name);
    await expect(page.getByRole('button', { name: 'Install solve', exact: true })).toBeEnabled();

    const pending = page.getByRole('alert').filter({ hasText: /Your change was saved, but the view could not refresh/ });
    failRefreshAfter = 'solve';
    await page.getByRole('button', { name: 'Install solve', exact: true }).click();
    await expect(pending).toBeVisible();
    assert.equal(uiCalls.get('solve'), 1);
    let saved = await optical('system_get');
    assert.equal(saved.system.surfaces[0].gap_solve.kind, 'pickup');
    await expect(page.getByRole('button', { name: 'Install solve', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Paraxial focus', exact: true })).toBeDisabled();
    resumeUiReads();
    await expect(pending).not.toBeVisible();
    await expect(page.getByText(`Revision ${saved.revision}`, { exact: true })).toBeVisible();
    await expect(page.getByRole('spinbutton',{name:/^Surface 1 thickness/})).toHaveAttribute('readonly', '');

    await page.getByLabel('Surface 2 thickness', { exact: true }).fill('40');
    failRefreshAfter = 'system_set';
    await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
    await expect(pending).toBeVisible();
    saved = await optical('system_get');
    assert.equal(saved.system.surfaces[1].thickness, 40);
    await expect(page.getByRole('button', { name: 'Apply changes', exact: true })).toBeDisabled();
    resumeUiReads();
    await expect(pending).not.toBeVisible();
    await expect(page.getByRole('button', { name: 'Apply changes', exact: true })).toBeDisabled();
    await expect.poll(async () => Number(await page.getByRole('spinbutton',{name:/^Surface 1 thickness/}).inputValue())).toBeCloseTo(4.5, 10);

    failRefreshAfter = 'autofocus';
    await page.getByRole('button', { name: 'Paraxial focus', exact: true }).click();
    await expect(pending).toBeVisible();
    assert.equal(uiCalls.get('autofocus'), 1);
    saved = await optical('system_get');
    const focus = await optical('paraxial');
    assert.ok(Math.abs(saved.system.surfaces[1].thickness - focus.image_distance) < 1e-8);
    resumeUiReads();
    await expect(pending).not.toBeVisible();

    await page.getByLabel('Surface 2 thickness', { exact: true }).fill('42');
    failRefreshAfter = 'system_set';
    await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
    await expect(pending).toBeVisible();
    await page.getByLabel('Surface 2 thickness', { exact: true }).fill('43');
    saved = await optical('system_get');
    assert.equal(saved.system.surfaces[1].thickness, 42);
    resumeUiReads();
    await expect(page.getByRole('button', { name: 'Discard draft and reload', exact: true })).toBeVisible();
    await expect(page.getByLabel('Surface 2 thickness', { exact: true })).toHaveValue('43');
    await page.getByRole('button', { name: 'Discard draft and reload', exact: true }).click();
    await expect(pending).not.toBeVisible();
    await expect(page.getByLabel('Surface 2 thickness', { exact: true })).toHaveValue('42');
    // A newer edit made while the write response is in flight also survives a successful refresh.
    await page.getByLabel('Surface 2 thickness', { exact: true }).fill('44');
    holdWriteReply = 'system_set';
    await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
    await expect.poll(() => writeReplyHeld).toBe(true);
    await page.getByLabel('Surface 2 thickness', { exact: true }).fill('45');
    resumeUiWrite();
    await expect(page.getByRole('button', { name: 'Discard draft and reload', exact: true })).toBeVisible();
    await expect(page.getByLabel('Surface 2 thickness', { exact: true })).toHaveValue('45');
    assert.equal((await optical('system_get')).system.surfaces[1].thickness, 44);
    await page.getByRole('button', { name: 'Discard draft and reload', exact: true }).click();
    await expect(pending).not.toBeVisible();
    await expect(page.getByLabel('Surface 2 thickness', { exact: true })).toHaveValue('44');
    await page.getByRole('button', { name: 'Remove solve on gap after surface 1', exact: true }).click();
    await expect(page.getByLabel('Surface 1 thickness', { exact: true })).not.toHaveAttribute('readonly', '');
    await page.getByRole('combobox', { name: 'Gap after surface', exact: true }).selectOption('2');
    await page.getByRole('combobox', { name: 'Solve', exact: true }).selectOption('marginal_height');
    await page.getByLabel('Pupil zone', { exact: true }).fill('1.5');
    await page.getByLabel('Solve target', { exact: true }).fill('0');
    await page.getByRole('button', { name: 'Install solve', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[1].gap_solve.zone).toBe(1.5);
    const paraxial = await optical('paraxial');
    const ray = await optical('trace_ray', { x: 0, y: 1.5 * paraxial.entrance_pupil_radius, field_index: 0 });
    assert.ok(Math.abs(ray.points.at(-1)[1]) < 1e-8);
    assert.deepEqual(errors, []);
    console.log('PASS: stale-but-clean actions blocked; solve/save/autofocus confirmed commits survive refresh failures without retries; safe polling recovery preserves newer drafts; overfilled zone works in UI and real tracing');
  } else if (process.argv.includes('--persistent-solves')) {
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('combobox', { name: 'Gap after surface', exact: true }).selectOption('2');
    await page.getByRole('combobox', { name: 'Solve', exact: true }).selectOption('pickup');
    await page.getByRole('combobox', { name: 'Source gap', exact: true }).selectOption('1');
    await page.getByLabel('Pickup scale', { exact: true }).fill('2');
    await page.getByLabel('Pickup offset', { exact: true }).fill('1');
    await page.getByRole('button', { name: 'Install solve', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[1].thickness).toBe(11);
    await expect(page.getByRole('spinbutton',{name:/^Surface 2 thickness/})).toHaveAttribute('readonly', '');
    await expect(page.getByRole('button', { name: 'Paraxial focus', exact: true })).toBeDisabled();
    await page.getByRole('button', { name: 'Remove surface 1', exact: true }).click();
    await expect(page.getByRole('alert').filter({ hasText: /Cannot remove gap 1:.*surface 2/ })).toBeVisible();
    assert.equal((await optical('system_get')).system.surfaces.length,2);
    await page.getByLabel('Surface 1 thickness', { exact: true }).fill('7');
    // Solve actions chain after the draft commits, so a dirty draft no longer blocks them.
    await expect(page.getByRole('button', { name: 'Recalculate all', exact: true })).toBeEnabled();
    await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[1].thickness).toBe(15);
    await page.getByRole('button', { name: 'Edit solve on gap after surface 2', exact: true }).click();
    await expect(page.getByLabel('Pickup scale', { exact: true })).toHaveValue('2');
    await page.getByLabel('Pickup scale', { exact: true }).fill('3');
    await page.getByRole('button', { name: 'Update solve', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[1].thickness).toBe(22);
    await page.getByRole('button', { name: 'Recalculate all', exact: true }).click();
    await expect(page.getByRole('status').filter({ hasText: 'Recalculated 1 active solve.' })).toBeVisible();
    await openExchange();
    await page.getByRole('combobox', { name: 'Format', exact: true }).selectOption('hissabeth');
    await page.getByRole('button', { name: 'Export saved system', exact: true }).click();
    await expect(page.getByLabel('Project text', { exact: true })).toHaveValue(/"gap_solve"/);
    const exported = JSON.parse(await page.getByLabel('Project text', { exact: true }).inputValue());
    assert.deepEqual(exported.surfaces[1].gap_solve, { kind: 'pickup', source: 0, scale: 3, offset: 1 });
    const spacer = structuredClone(exported.surfaces[0]);
    Object.assign(spacer, { label: 'Entrance spacer', radius: 0, thickness: 1, material: 'AIR', interaction: 'dummy', gap_solve: { kind: 'fixed' } });
    exported.surfaces.unshift(spacer);
    exported.surfaces[2].gap_solve.source = 1;
    exported.surfaces[2].thickness = 999;
    exported.stop_index += 1;
    exported.name = 'Persistent solve restored';
    await page.getByLabel('Project text', { exact: true }).fill(JSON.stringify(exported));
    await page.getByRole('button', { name: 'Import & replace', exact: true }).click();
    await expect(page.locator('.doc-inline strong')).toHaveText(exported.name);
    await expect.poll(async () => (await optical('system_get')).system.surfaces[2].thickness).toBe(22);
    await tab('Edit');
    await page.getByRole('button', { name: 'Remove surface 1', exact: true }).click();
    await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces.length).toBe(2);
    assert.equal((await optical('system_get')).system.surfaces[1].gap_solve.source, 0);
    await page.getByRole('button', { name: 'Remove solve on gap after surface 2', exact: true }).click();
    await expect(page.getByLabel('Surface 2 thickness', { exact: true })).not.toHaveAttribute('readonly', '');
    await expect(page.getByRole('button', { name: 'Paraxial focus', exact: true })).toBeEnabled();
    // Re-mount the editor with an active relation on its initial first gap.
    const snapshot = await optical('system_get');
    await optical('solve', { gap: 0, definition: { kind: 'pickup', source: 1, scale: 0.05, offset: 2.5 }, revision: snapshot.revision });
    await page.locator('.view-list').getByRole('tab',{name:'Optical layout',exact:true}).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[0].thickness).toBeCloseTo(3.6);
    await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
    await page.getByRole('button', { name: 'Edit solve on gap after surface 1', exact: true }).click();
    await expect(page.getByRole('combobox', { name: 'Source gap', exact: true })).toHaveValue('2');
    await expect(page.getByLabel('Pickup scale', { exact: true })).toHaveValue('0.05');
    await expect(page.getByLabel('Pickup offset', { exact: true })).toHaveValue('2.5');
    const changed = await optical('system_get');
    await optical('solve', { gap: 0, definition: { kind: 'pickup', source: 1, scale: 0.06, offset: 2.5 }, revision: changed.revision });
    await expect(page.getByLabel('Pickup scale', { exact: true })).toHaveValue('0.06');
    await page.getByLabel('Pickup offset', { exact: true }).fill('2.8');
    const recalculated = await optical('solve_recalculate', { revision: (await optical('system_get')).revision });
    // An unrelated revision must not replace an unfinished solve form.
    await expect(page.getByText(`Revision ${recalculated.revision}`, { exact: true })).toBeVisible();
    await expect(page.getByLabel('Pickup offset', { exact: true })).toHaveValue('2.8');
    await page.getByRole('button', { name: 'Update solve', exact: true }).click();
    await expect.poll(async () => (await optical('system_get')).system.surfaces[0].gap_solve.offset).toBe(2.8);
    await page.getByRole('button', { name: 'Paraxial focus', exact: true }).click();
    await expect.poll(async () => {
      const s = (await optical('system_get')).system;
      const p = await optical('paraxial');
      return Math.abs(s.surfaces[1].thickness - p.image_distance) + Math.abs(s.surfaces[0].thickness - 0.06 * s.surfaces[1].thickness - 2.8);
    }).toBeLessThan(1e-8);
    await page.screenshot({ path: resolve(target, 'persistent-solves.png'), fullPage: true });
    engine.kill();
    await new Promise((r) => engine.once('exit', r));
    await expect(page.getByText('Engine offline', { exact: true })).toBeVisible({ timeout: 5000 });
    await unlink(resolve(workspace, 'endpoint.json'));
    await startEngine();
    await expect(page.getByText('Engine connected', { exact: true })).toBeVisible({ timeout: 5000 });
    await expect(page.getByRole('spinbutton',{name:/^Surface 1 thickness/})).toHaveAttribute('readonly', '');
    assert.deepEqual(errors, []);
    console.log('PASS: persistent solve UI install/edit/recalculate/remove, readonly thickness, dirty-draft block, autofocus block, native import/export, dependency-preserving deletion, initial selected definition, and recovery; no browser exceptions');
  } else {
  await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
  await page.getByLabel('Surface 1 radius', { exact: true }).fill('55');
  await page.getByRole('button', { name: 'Apply changes', exact: true }).click();
  await expect.poll(async () => (await optical('system_get')).system.surfaces[0].radius).toBe(55);
  await page.getByRole('combobox', { name: /^Gap after surface/ }).selectOption('2');
  await page.getByRole('combobox', { name: 'Solve', exact: true }).selectOption('overall_length');
  await page.getByRole('combobox', { name: 'Last gap', exact: true }).selectOption('2');
  await page.getByLabel('Solve target', { exact: true }).fill('57');
  await page.getByRole('button', { name: 'Install solve', exact: true }).click();
  await expect.poll(async () => (await optical('system_get')).system.surfaces[1].thickness).toBe(52);
  await page.locator('.view-list').getByRole('tab', { name: 'Analysis', exact: true }).click();
  for (const kind of ['ray_fan', 'opd_fan', 'chromatic_focus', 'longitudinal_aberration', 'astigmatism', 'distortion', 'wavefront', 'diffraction_psf', 'diffraction_mtf', 'encircled_energy']) {
    await pickAnalysis(kind);
    await expect(page.locator('.analysis-body')).toBeVisible();
    await expect(page.locator('.analysis-body')).toHaveAttribute('aria-busy', 'false');
    assert.equal(await page.locator('.analysis-body').getByRole('alert').count(), 0);
  }
  await page.screenshot({ path: resolve(target, 'workbench-analysis.png'), fullPage: true });
  await page.locator('.view-list').getByRole('tab', { name: 'Materials', exact: true }).click();
  await page.getByLabel('Search', { exact: true }).fill('N-BK7');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByText('N-BK7_SCHOTT', { exact: true }).first()).toBeVisible({ timeout: 10000 });
  await page.locator('.view-list').getByRole('tab',{name:'Edit',exact:true}).click();
  await page.getByLabel('Surface 1 radius', { exact: true }).fill('60');
  const snapshot = await optical('system_get');
  snapshot.system.name = 'Agent changed this optical system';
  await optical('system_set', { system: snapshot.system, revision: snapshot.revision });
  await expect(page.getByRole('button', { name: 'Discard draft and reload', exact: true })).toBeVisible({ timeout: 5000 });
  await page.getByRole('button', { name: 'Discard draft and reload', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('Agent changed this optical system');
  await page.locator('.view-list').getByRole('tab', { name: 'Optical layout', exact: true }).click();
  await page.screenshot({ path: resolve(target, 'workbench-layout.png'), fullPage: true });
  engine.kill();
  await new Promise((r) => engine.once('exit', r));
  await expect(page.getByText('Engine offline', { exact: true })).toBeVisible({ timeout: 5000 });
  await unlink(resolve(workspace, 'endpoint.json'));
  await startEngine();
  await expect(page.getByText('Engine connected', { exact: true })).toBeVisible({ timeout: 5000 });
  assert.deepEqual(errors, []);
  console.log('PASS: production Vue with real Rust bridge: edit/save, gap solve, ten analysis views, material search, MCP draft conflict, saved-state reconnection; no browser exceptions');
  }
} catch(e) {
  if(page){await page.screenshot({path:resolve(target,'workbench-failure.png'),fullPage:true});await writeFile(resolve(target,'ui-failure.html'),await page.content());}
  throw e;
} finally {
  resumeAnalysis();
  resumeUiWrite();
  resumeUiReads();
  await browser.close();
  server.close();
  if (engine.exitCode === null) { engine.kill(); await new Promise((r) => engine.once('exit', r)); }
}
