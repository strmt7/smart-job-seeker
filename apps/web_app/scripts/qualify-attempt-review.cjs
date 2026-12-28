// Fictional compiled-app records only. Explicit disposable headless browser.
const {spawn}=require('node:child_process'),fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),os=require('node:os'),assert=require('node:assert/strict'),{parseArgs}=require('node:util');
const {values:options}=parseArgs({options:{browser:{type:'string'},executable:{type:'string'}}});
for(const key of ['browser','executable'])if(!options[key]||!path.isAbsolute(options[key])||!fs.existsSync(options[key]))throw Error('Explicit absolute '+key+' required');
if(os.freemem()<6*1024**3)throw Error('Insufficient available RAM');
const repo=path.resolve(__dirname,'../../..'),folder=fs.mkdtempSync(path.join(repo,'target/attempt-review-ui-')),{chromium}=require(path.join(repo,'target/layout-qa/node_modules/playwright-core'));
const sha=p=>crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const sources=['apps/web_app/src/main.rs','apps/web_app/src/attempt_record.rs','apps/web_app/src/attempt_review.rs','apps/web_app/web/app.js','apps/web_app/web/workspace-theme.css','apps/web_app/scripts/qualify-attempt-review.cjs'];
const evidence={complete:false,scope:'compiled application-record review summary and nested page controls; fictional logs and timed local read replies, no employer forms or model calls',sources:Object.fromEntries(sources.map(p=>[p,sha(path.join(repo,p))])),executable_sha256:sha(options.executable),cases:[],errors:[],blocked:[]};
const privatePaths={APPDATA:path.join(folder,'appdata'),LOCALAPPDATA:path.join(folder,'localappdata'),USERPROFILE:path.join(folder,'profile'),HOME:path.join(folder,'profile'),TEMP:path.join(folder,'temp'),TMP:path.join(folder,'temp'),TMPDIR:path.join(folder,'temp')};
for(const directory of new Set(Object.values(privatePaths)))fs.mkdirSync(directory,{recursive:true});
const app=spawn(options.executable,['--headless'],{windowsHide:true,env:{...process.env,...privatePaths,WAYPOINT_WORKSPACE_DIR:path.join(folder,'workspace'),WAYPOINT_NO_BROWSER:'1',WAYPOINT_NO_TRAY:'1'},stdio:['pipe','pipe','pipe']});
let browser,context,page;
async function bounded(promise,ms){let timer;try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('Qualification timed out')),ms);})]);}finally{clearTimeout(timer);}}
/**
 * Checks nested archive pagination using timed, fictional local read responses.
 * @param {import('playwright-core').Page} page - Disposable workspace page.
 * @param {string} origin - Owned loopback app origin.
 * @param {import('playwright-core').Locator} entry - One fictional archive record.
 * @param {string} jobId - Saved fixture job.
 * @param {string} attempt - Saved fixture attempt.
 * @param {'answers'|'screenshots'} kind - Read endpoint and pager type.
 * @returns {Promise<void>} Verifies focus, retained evidence, retry and request scope.
 */
async function qualifyNestedArchivePager(page, origin, entry, jobId, attempt, kind) {
 const answers=kind==='answers', url=origin+'/api/attempts/'+kind;
 const initial=entry.getByRole('button',{name:answers?'View answer history':'View saved screenshots',exact:true});
 const panel=initial.locator('xpath=following-sibling::div[1]');
 const label=answers?'history':'capture', calls=[];
 const marker=value=>answers?'Fixture marker: '+value:value+' screenshot files referenced';
 const response=(value,after)=>answers?{
  available:true,items:[{file:'answers/0000.json',data:{type:'fields_requested',fields:[{question:'Fixture marker',value:{text:String(value)}}]}}],
  unreadable:0,truncated:false,next_after:after===0?4:null,
 }:{items:[],contexts:{},context_status:'available',missing_references:value,next_after:after===0?4:null};
 let awaiting=Promise.withResolvers();
 const handler=route=>{calls.push(route.request().postDataJSON());awaiting.resolve(route);};
 await page.route(url,handler);
 try {
  await initial.press('Enter');
  await (await bounded(awaiting.promise,8000)).fulfill({json:response(11,0)});
  await panel.getByText(marker(11),{exact:false}).waitFor();
  const next=panel.getByRole('button',{name:'Next '+label+' page',exact:true});
  awaiting=Promise.withResolvers();await next.press('Enter');
  const failing=await bounded(awaiting.promise,8000);
  assert.equal(await next.evaluate(el=>el===document.activeElement),true);
  assert.equal(await next.getAttribute('aria-disabled'),'true');
  assert.equal(await panel.getAttribute('aria-busy'),'true');
  assert.equal(await panel.getByText(marker(11),{exact:false}).isVisible(),true);
  await next.evaluate(el=>el.click());
  await failing.fulfill({status:500,json:{error:'Fictional saved page unavailable'}});
  await panel.getByText('Fictional saved page unavailable',{exact:false}).waitFor();
  assert.equal(await next.evaluate(el=>el===document.activeElement),true);
  assert.equal(await next.getAttribute('aria-disabled'),null);
  assert.equal(await panel.getAttribute('aria-busy'),null);
  assert.equal(await panel.getByText(marker(11),{exact:false}).isVisible(),true);
  awaiting=Promise.withResolvers();await next.press('Enter');
  await (await bounded(awaiting.promise,8000)).fulfill({json:{available:true,items:null}});
  await panel.getByText(answers?'Invalid answer history':'Invalid screenshot list',{exact:true}).waitFor();
  assert.equal(await panel.getByText(marker(11),{exact:false}).isVisible(),true);
  assert.equal(await next.evaluate(el=>el===document.activeElement),true);
  awaiting=Promise.withResolvers();await next.press('Enter');
  await (await bounded(awaiting.promise,8000)).fulfill({json:response(22,4)});
  await panel.getByText(marker(22),{exact:false}).waitFor();
  const first=panel.getByRole('button',{name:'First '+label+' page',exact:true});
  assert.equal(await first.evaluate(el=>el===document.activeElement),true);
  awaiting=Promise.withResolvers();await first.press('Enter');
  await initial.focus();
  await (await bounded(awaiting.promise,8000)).fulfill({json:response(33,0)});
  await panel.getByText(marker(33),{exact:false}).waitFor();
  assert.equal(await initial.evaluate(el=>el===document.activeElement),true);
  assert.equal(await panel.getAttribute('aria-busy'),null);
  assert.deepEqual(calls.map(body=>body.after),[0,4,4,4,0]);
  assert.ok(calls.every(body=>body.id===jobId&&body.attempt_id===attempt));
 } finally {
  await page.unroute(url,handler);
 }
}
app.stderr.on('data',()=>{});
(async()=>{try{
 const address=await bounded(new Promise((resolve,reject)=>{let out='';app.stdout.on('data',data=>{out+=data;if(out.length>100000)return reject(Error('Startup output budget'));const found=out.match(/^Smart Jobseeker: (http:\/\/127\.0\.0\.1:\d+\/#([a-f0-9]{64}))/m);if(found)resolve(found[1]);});app.once('error',reject);app.once('exit',()=>reject(Error('App exited before startup')));}),30000);
 const origin=new URL(address).origin;
 browser=await chromium.launch({executablePath:options.browser,headless:true,args:['--disable-gpu']});evidence.browser_version=browser.version();
 context=await browser.newContext({viewport:{width:1440,height:1000}});
 await context.route('**/*',route=>{const url=new URL(route.request().url());if(url.origin===origin||url.protocol==='data:')return route.continue();evidence.blocked.push(url.origin);return route.abort();});
 page=await context.newPage();page.on('pageerror',error=>evidence.errors.push(error.message));await page.goto(address);await page.waitForFunction(()=>typeof api==='function'&&typeof refresh==='function');
 const job=await page.evaluate(()=>api('/api/jobs/add',{url:'https://fixture.invalid/job',title:'Fictional engineering role',employer:'Fictional Works'}));
 const attempt='a'.repeat(32),prefix=crypto.createHash('sha256').update(job.id).digest('hex').slice(0,16),directory=path.join(folder,'workspace/application-records',prefix+'-'+attempt);
 fs.mkdirSync(directory,{recursive:true});fs.writeFileSync(path.join(directory,'attempt.json'),JSON.stringify({attempt_id:attempt,job_id:job.id,status:'manual_review',started_at:1750000000,submitted:null,submitted_by_waypoint:false,page_capture_available:false}));
 const events=path.join(directory,'events.jsonl');fs.writeFileSync(events,[{type:'fields_requested',time:1750000000},{type:'fill_incomplete',time:1750000001,error:'fictional-private-answer'},{type:'capture_incomplete',time:1750000002},{type:'review_interrupted',time:1750000003},{type:'future_event',note:'fictional-private-answer'}].map(v=>JSON.stringify(v)+'\n').join(''));
 const secondAttempt='b'.repeat(32),secondDirectory=path.join(folder,'workspace/application-records',prefix+'-'+secondAttempt);
 fs.mkdirSync(secondDirectory,{recursive:true});fs.writeFileSync(path.join(secondDirectory,'attempt.json'),JSON.stringify({attempt_id:secondAttempt,job_id:job.id,status:'manual_review',started_at:1750000000,submitted:null,submitted_by_waypoint:false,page_capture_available:false}));
 fs.writeFileSync(path.join(secondDirectory,'events.jsonl'),JSON.stringify({type:'review_interrupted',time:1750000001})+'\n');
 const before=sha(events);await page.evaluate(async()=>{await refresh();setWorkspaceView('applications');});
 await page.locator('#jobs summary').filter({hasText:/^More options$/}).click();const summary=page.locator('summary').filter({hasText:/^Application records$/});await summary.click();const details=summary.locator('..');
 const entry=details.locator('.attempt-entry').filter({hasText:attempt}),secondEntry=details.locator('.attempt-entry').filter({hasText:secondAttempt});
 await entry.waitFor();await secondEntry.waitFor();const names=await Promise.all([entry.getAttribute('aria-label'),secondEntry.getAttribute('aria-label')]);
 assert.equal(new Set(names).size,2);for(const name of names){assert.match(name,/^Application record [12] on page 1: /);assert.equal(await details.getByRole('group',{name,exact:true}).count(),1);}
 const button=entry.getByRole('button',{name:'View review summary',exact:true});
 const held=Promise.withResolvers();let firstRead=true,requests=0;
 await page.route(origin+'/api/attempts/review-summary',route=>{requests++;if(firstRead){firstRead=false;held.resolve(route);return;}return route.continue();});
 await button.press('Enter');const pending=await bounded(held.promise,8000);assert.equal(pending.request().postDataJSON().attempt_id,attempt);
 assert.equal(await button.evaluate(el=>el===document.activeElement&&!el.disabled),true);assert.equal(await button.getAttribute('aria-disabled'),'true');
 assert.equal(await entry.locator('.answer-draft').first().getAttribute('aria-busy'),'true');
 await button.evaluate(el=>el.click());await pending.continue();
 await entry.getByText('Review interrupted',{exact:true}).waitFor();assert.equal(requests,1);assert.equal(await button.isEnabled(),true);assert.equal(await button.evaluate(el=>el===document.activeElement),true);
 assert.equal(await entry.locator('.answer-draft').first().getAttribute('aria-busy'),null);evidence.cases.push('same-time records have distinct named groups; pending read preserves focus and suppresses duplicate activation');
 let text=await details.innerText();assert.ok(text.includes('current form and submission status are not assessed'));assert.ok(text.includes('Field entry stopped'));assert.ok(text.includes('1 other log event is'));assert.ok(!text.includes('fictional-private-answer'));assert.equal(sha(events),before);evidence.cases.push('actual history button, production endpoint, selective private-value-free summary');
 for(const width of [320,390,768,1440,1920]){await page.setViewportSize({width,height:1000});await button.scrollIntoViewIfNeeded();await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));assert.equal(await details.evaluate(el=>el.scrollWidth>el.clientWidth+1),false,'History overflow at '+width);assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth>innerWidth+1),false,'Page overflow at '+width);evidence.cases.push('history width '+width);if(width<=390){const last=details.locator('.attempt-review-activity').last().locator('p').last();await last.scrollIntoViewIfNeeded();assert.equal(await last.evaluate(el=>{const r=el.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2,hit=document.elementFromPoint(x,y);return y>=0&&y<innerHeight&&(hit===el||el.contains(hit));}),true,'Last activity guidance remains reachable below fixed navigation');evidence.cases.push('last guidance reachable '+width);}if([390,1440].includes(width)){await page.screenshot({path:path.join(folder,'review-'+width+'.png')});await entry.locator('.answer-draft').first().screenshot({path:path.join(folder,'summary-'+width+'.png')});}}
 fs.appendFileSync(events,'{unfinished');await button.click();await details.getByText('Only part of the activity log could be summarized.',{exact:false}).waitFor();assert.ok((await details.innerText()).includes('1 entry could not be read completely'));evidence.cases.push('refresh exposes truncated log without changing review or submission status');
 const saved=await page.evaluate(({id,attempt})=>api('/api/attempts/review-summary',{id,attempt_id:attempt}),{id:job.id,attempt});assert.equal(saved.resolution_status,'not_assessed');assert.equal(saved.submission_status,'not_assessed');
 fs.unlinkSync(events);await button.click();await details.getByText('No activity log is available for this attempt.',{exact:false}).waitFor();evidence.cases.push('legacy missing activity log remains explicit');
 for(const width of [1280,412]){
  await page.setViewportSize({width,height:1000});
  for(const kind of ['answers','screenshots']){
   await qualifyNestedArchivePager(page,origin,entry,job.id,attempt,kind);
   evidence.cases.push(kind+' nested pager focus, failed and malformed read retention, retry and scoped responses at '+width);
  }
 }
 assert.deepEqual(evidence.errors,[]);assert.deepEqual(evidence.blocked,[]);
 assert.deepEqual(Object.fromEntries(sources.map(p=>[p,sha(path.join(repo,p))])),evidence.sources);evidence.complete=true;console.log('Headless saved review summary passed: '+folder);
 }catch(error){evidence.error=error.stack;if(page)await page.screenshot({path:path.join(folder,'failure.png')}).catch(()=>{});console.error(error);process.exitCode=1;}
 finally{if(context)await context.close().catch(()=>{});if(browser)await browser.close().catch(()=>{});let forced=false;if(app.exitCode===null){app.stdin.end();try{await bounded(new Promise(resolve=>{app.once('exit',resolve);if(app.exitCode!==null)resolve();}),10000);}catch(error){forced=true;app.kill();await bounded(new Promise(resolve=>{app.once('exit',resolve);if(app.exitCode!==null)resolve();}),5000).catch(()=>{});}}evidence.teardown={exitCode:app.exitCode,forced};if(forced||app.exitCode!==0){evidence.complete=false;evidence.errors.push('Owned app did not exit normally');process.exitCode=1;}fs.writeFileSync(path.join(folder,'result.private.json'),JSON.stringify(evidence,null,2));}})();
