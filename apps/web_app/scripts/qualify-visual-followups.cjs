// Fictional, headless UI qualification. Model/API correctness is measured separately.
const {spawn}=require('node:child_process'),{pathToFileURL}=require('node:url'),fs=require('node:fs'),path=require('node:path'),os=require('node:os'),assert=require('node:assert/strict'),crypto=require('node:crypto'),{parseArgs}=require('node:util');
const {values:options}=parseArgs({options:{browser:{type:'string'},executable:{type:'string'},'source-assets':{type:'boolean'}}});
if(process.platform==='win32'&&process.env.WAYPOINT_LAYOUT_CONTAINED!=='1')throw Error('Use tools/qualify_layout.py --flow visual-followups for owned Windows execution');
if(!options.browser||!fs.existsSync(options.browser))throw Error('Pass the selected headless browser executable with --browser');
if(os.freemem()<6*1024**3)throw Error('Insufficient free RAM for qualification');
const repo=path.resolve(__dirname,'../../..'),{chromium}=require(path.join(repo,'target/layout-qa/node_modules/playwright-core')),folder=fs.mkdtempSync(path.join(repo,'target/visual-followups-ui-')),exe=options.executable||path.join(repo,'target/debug/waypoint_web.exe'),digest=p=>crypto.createHash('sha256').update(fs.readFileSync(p)).digest('hex');
const sources=['apps/web_app/web/source-copy.js','apps/web_app/web/app.js','apps/web_app/web/workspace-theme.css','apps/web_app/src/main.rs','apps/web_app/src/visual_review.rs','apps/web_app/scripts/qualify-visual-followups.cjs'];
const evidence={complete:false,scope:'fictional rendered advice with intercepted responses; owned file fixture screenshots; no employer forms or model calls',sources:Object.fromEntries(sources.map(p=>[p,digest(path.join(repo,p))])),executable_sha256:digest(exe),source_assets:options['source-assets']===true,cases:[],errors:[],cleanup:{errors:[],appExited:false,contextClosed:false,browserDisconnected:false}};
const app=spawn(exe,[],{windowsHide:true,env:{...process.env,APPDATA:path.join(folder,'appdata'),WAYPOINT_WORKSPACE_DIR:path.join(folder,'workspace'),WAYPOINT_NO_BROWSER:'1',WAYPOINT_NO_TRAY:'1'},stdio:['ignore','pipe','pipe']});
let context,browser;
async function bounded(promise,label,ms=15000){let timer;try{return await Promise.race([promise,new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error(label+' timed out')),ms);})]);}finally{clearTimeout(timer);}}
(async()=>{try{
 const address=await bounded(new Promise((resolve,reject)=>{let output='';app.stdout.on('data',data=>{output+=data.toString();if(output.length>100000)return reject(Error('Startup output exceeded its bound'));const match=output.match(/http:\/\/127\.0\.0\.1:\d+\/#([a-f0-9]{64})/);if(match)resolve(match[0]);});app.once('error',reject);app.once('exit',()=>reject(Error('App exited before startup')));}), 'App startup',30000);app.stderr.on('data',()=>{});
 const origin=new URL(address).origin,extensionPath=path.join(folder,'extension'),profile=path.join(folder,'browser');fs.mkdirSync(extensionPath);fs.writeFileSync(path.join(extensionPath,'manifest.json'),JSON.stringify({manifest_version:3,name:'Smart Jobseeker visual follow-up qualification',version:'1.0',permissions:['tabs']}));fs.writeFileSync(path.join(extensionPath,'control.html'),'<!doctype html><title>Headless layout controller</title>');
 context=await chromium.launchPersistentContext(profile,{executablePath:options.browser,headless:true,viewport:{width:1440,height:1000},args:['--disable-gpu','--enable-unsafe-extension-debugging'],ignoreDefaultArgs:['--disable-extensions']});browser=context.browser();evidence.browser_version=browser.version();
 await context.route('**/*',route=>{const u=new URL(route.request().url());return ['file:','chrome-extension:','data:'].includes(u.protocol)||u.origin===origin?route.continue():route.abort();});
 const extension=await (await browser.newBrowserCDPSession()).send('Extensions.loadUnpacked',{path:extensionPath});
 const fixture=await context.newPage();await fixture.goto(pathToFileURL(path.join(repo,'apps/web_app/tests/form-career-repeated.html')).href);for(const [selector,value] of [['#candidate-name','Avery'],['#work-company','Fictional Engineering'],['#past-company','Fictional Prior Works'],['#school-name','Fictional Institute'],['#candidate-email','avery@example.invalid']])await fixture.locator(selector).fill(value);await fixture.addStyleTag({content:'input{caret-color:transparent}'});
 const full=await fixture.screenshot({path:path.join(folder,'fixture-full.png')}),crops=[];for(const selector of ['#work-company','#past-company','#school-name','#candidate-email'])crops.push((await fixture.locator(selector).locator('xpath=ancestor::fieldset').screenshot()).toString('base64'));await fixture.close();
 if(options['source-assets'])await context.route(origin+'/app.js',route=>route.fulfill({status:200,contentType:'application/javascript; charset=utf-8',body:fs.readFileSync(path.join(repo,'apps/web_app/web/app.js'))}));
 const page=await context.newPage();page.setDefaultTimeout(12000);page.on('pageerror',e=>evidence.errors.push(e.message));await page.goto(address);await page.waitForFunction(()=>typeof visualAutoRetryCandidates==='function');
 const served=await page.evaluate(async()=>{const response=await fetch('/app.js');return {status:response.status,body:await response.text()};});assert.equal(served.status,200);assert.equal(crypto.createHash('sha256').update(served.body).digest('hex'),digest(path.join(repo,'apps/web_app/web/app.js')),options['source-assets']?'explicit source app.js is served':'compiled app serves current UI source');
 const copyAsset=await page.evaluate(async()=>{const response=await fetch('/source-copy.js');return {status:response.status,body:await response.text()};});
 assert.equal(copyAsset.status,200);
 assert.equal(crypto.createHash('sha256').update(copyAsset.body).digest('hex'),digest(path.join(repo,'apps/web_app/web/source-copy.js')),'compiled app serves current saved-page renderer');
 async function captureViewport(name){
  await page.bringToFront();await bounded(page.evaluate(async()=>{await document.fonts.ready;await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));}),'Screenshot paint');
  const session=await context.newCDPSession(page);let capture,metrics;try{metrics=await session.send('Page.getLayoutMetrics');capture=await session.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});}finally{await session.detach();}
  const pixels=await bounded(page.evaluate(data=>new Promise((resolve,reject)=>{const image=new Image();image.onerror=()=>reject(Error('Native screenshot could not be decoded'));image.onload=()=>{if(image.width<1||image.height<1||image.width>4096||image.height>4096)return reject(Error('Native screenshot dimensions exceed the fixture budget'));const canvas=document.createElement('canvas');canvas.width=image.width;canvas.height=image.height;const context=canvas.getContext('2d');context.drawImage(image,0,0);const pixels=context.getImageData(0,0,image.width,image.height).data,colors=new Set();for(let i=0;i<pixels.length&&colors.size<4;i+=4)colors.add((pixels[i]<<16)|(pixels[i+1]<<8)|pixels[i+2]);resolve({width:image.width,height:image.height,distinct_colors_at_least:colors.size});};image.src='data:image/png;base64,'+data;}),capture.data),'Native screenshot pixels');
  assert.ok(pixels.distinct_colors_at_least>=4,'Native zoom screenshot is blank or lacks rendered content');const bytes=Buffer.from(capture.data,'base64');fs.writeFileSync(path.join(folder,name),bytes);(evidence.viewport_captures??=[]).push({name,method:'Page.captureScreenshot',fromSurface:true,captureBeyondViewport:false,clip:'omitted_native_viewport',sha256:crypto.createHash('sha256').update(bytes).digest('hex'),pixels,metrics});
 }
 async function resizeViewport(size){await page.setViewportSize(size);await page.bringToFront();await bounded(page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))),'Viewport paint');}

 const source=fs.readFileSync(path.join(repo,'apps/web_app/web/app.js'),'utf8'),focus=source.slice(source.indexOf('async function focusFieldVision('),source.indexOf('\n fieldVisionButton.addEventListener',source.indexOf('async function focusFieldVision('))),visual=source.slice(source.indexOf(' async function inspectVisual('),source.indexOf('\n async function reviewAfterFillFailure(',source.indexOf(' async function inspectVisual(')));
 const receiptHelpers=source.slice(source.indexOf('const formVisualReceiptKey ='),source.indexOf('async function captureFilledFieldViews('));
 await page.evaluate(async({focus,visual,receiptHelpers,full,crops})=>{
  setWorkspaceView('applications');const host=document.createElement('section');host.id='visual-followup-qualification';const title=document.createElement('h2');title.textContent='Application review';host.append(title);const visualPanel=element('div','','answer-draft');host.append(visualPanel);document.querySelector('#workspace-pane').append(host);
  const labels=['Applicant contact — Given name','Current employment — Employer name','Most recent completed employment — Employer name','Education history — Institution name','Applicant contact — Email'],values=['Avery','Fictional Engineering','Fictional Prior Works','Fictional Institute','avery@example.invalid'],expected=labels.map((label,i)=>({label,expected:values[i],status:i===0?'matches_transcription':'differs_from_transcription',dom_status:'matches'})),result={session_id:'fictional',fields:labels.map((label,i)=>({label,selector:'#f'+i}))},calls=[];
  expected[1].status='unobserved';delete expected[1].dom_status;const visualButton=element('button'),fieldVisionButton=element('button'),fieldFocusSelect=document.createElement('select');for(let i=0;i<labels.length;i++)fieldFocusSelect.append(new Option(labels[i],'#f'+i));let fillInProgress=false,fillButton=null,fillCompleted=true;const refresh=async()=>{},recoverFormVision=()=>{};
  // Hold a real pending state while checking the Stop button at each zoom.
  const pause=new Promise(resolve=>{host.releaseFocus=resolve;});
  const captures=new Map();const api=async(path,body)=>{calls.push({path,body});
   if(path.endsWith('visual-focus')&&body.selector==='#f3'){host.dataset.focusPending='true';await pause;}
   if(path.endsWith('visual-focus'))return {value_retained:true,unverified_count:0,failed_fields:[],record_saved:true,failed_attachments:0,unverified_attachments:0};if(path.endsWith('visual-review-start')){const task=`form-visual-review-${body.request_id}`;captures.set(task,body);return {task_id:task,segments:1,segment:0,half:null,target_selector:body.target_selector,coverage_complete:!body.target_selector,page_signature:'fictional',screenshot:body.target_selector?crops[Number(body.target_selector.slice(2))-1]:full,record_saved:true};}const capture=captures.get(body.task_id),selected=capture.target_selector===null?null:Number(capture.target_selector.slice(2)),items=selected===null?expected:[{...expected[selected],status:'matches_transcription',dom_status:'matches'}];return {task_id:body.task_id,page_signature:'fictional',status:'complete',session_id:'fictional',segment:0,half:null,target_selector:capture.target_selector,visual_freshness:'same',record_saved:true,freshness_record_saved:true,visual_review:{comparisons:items,observations:items.filter(item=>selected!==null||item!==expected[1]).map(item=>({label:item.label,visible_value:selected===null&&expected.indexOf(item)>0?'misread':item.expected}))}};};
  const {formVisualReceiptKey,visualReviewDeadline,savedFormVisualReceipt,ownsFormVisualReceipt,clearFormVisualReceipt,collectFormVisualStatus,formVisualStatus,formVisualReceiptEnded}=eval('(()=>{'+receiptHelpers+';return {formVisualReceiptKey,visualReviewDeadline,savedFormVisualReceipt,ownsFormVisualReceipt,clearFormVisualReceipt,collectFormVisualStatus,formVisualStatus,formVisualReceiptEnded}})()');
  const execute=eval('('+visual.trim()+')'),focusExecute=eval('('+focus.trim()+')');
  // Scope names match the actual form-review closure; no production API is replaced.
  const inspectVisual=execute,focusFieldVision=focusExecute;
  host.finished=inspectVisual().then(outcome=>({calls,outcome}));
 },{focus,visual,receiptHelpers,full:full.toString('base64'),crops});
 const host=page.locator('#visual-followup-qualification');
 await page.locator('#visual-followup-qualification[data-focus-pending=true]').waitFor({state:'attached',timeout:15000});
 const controller=await context.newPage();await controller.goto('chrome-extension://'+extension.id+'/control.html');
 for(const width of [1280,1920]){await resizeViewport({width,height:1000});for(const factor of [0.8,1,1.25,1.5,2,4]){const applied=await controller.evaluate(async({origin,factor})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});if(tabs.length!==1)throw Error('Ambiguous app tab');await chrome.tabs.setZoomSettings(tabs[0].id,{mode:'automatic',scope:'per-tab'});await chrome.tabs.setZoom(tabs[0].id,factor);return chrome.tabs.getZoom(tabs[0].id);},{origin,factor});assert.ok(Math.abs(applied-factor)<0.01);await page.bringToFront();await page.waitForTimeout(80);const control=host.getByRole('button',{name:'Stop remaining close-ups',exact:true});assert.ok(await control.isEnabled());await control.evaluate(el=>el.scrollIntoView({block:'center',behavior:'instant'}));await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));const hit=await control.evaluate(el=>{const r=el.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2;const hit=document.elementFromPoint(x,y);return {visible:r.width>0&&r.height>0&&x>=0&&y>=0&&x<innerWidth&&y<innerHeight,unobstructed:hit===el||el.contains(hit)};});if(!hit.visible||!hit.unobstructed){const session=await context.newCDPSession(page),capture=await session.send('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});fs.writeFileSync(path.join(folder,'zoom-failure.png'),Buffer.from(capture.data,'base64'));fs.writeFileSync(path.join(folder,'zoom-failure.private.json'),JSON.stringify({width,factor,hit,dom:await control.evaluate(el=>({rect:el.getBoundingClientRect().toJSON(),viewport:[innerWidth,innerHeight],scroll:[scrollX,scrollY],parents:[...function*(node){while(node){yield {tag:node.tagName,id:node.id,scroll:[node.scrollTop,node.scrollHeight,node.clientHeight],rect:node.getBoundingClientRect().toJSON()};node=node.parentElement;}}(el.parentElement)]}))},null,2));await session.detach();}assert.deepEqual(hit,{visible:true,unobstructed:true},`control at ${width}px and ${factor} zoom`);assert.equal(await host.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false);evidence.cases.push(`actual browser zoom ${factor} at ${width}px`);if(width===1280&&factor===4)await captureViewport('followups-zoom-400.png');}}
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 const result=await host.evaluate(el=>{el.releaseFocus();return el.finished;});
 assert.equal(result.outcome.comparisons[1].status,'not uniquely observed');assert.equal(result.outcome.followup.checks[0].selector,'#f1');assert.equal(result.outcome.followup.checked,4);
 assert.equal(result.outcome.followup.resolved,4);
 assert.equal(result.outcome.followup.remaining,0);
 assert.deepEqual(result.calls.filter(call=>call.path.endsWith('visual-focus')).map(call=>call.body.selector),['#f1','#f2','#f3','#f4']);
 evidence.cases.push('one missing transcription and three mismatches receive distinct sequential close-ups');
 assert.equal(await host.locator('.visual-followup-field').count(),4);
 assert.equal(await host.locator('.visual-followup-field img').count(),3);
 assert.equal(await host.getByText('Image saved in the application record.',{exact:true}).count(),1);
 assert.equal(await host.locator('.visual-followups > button').isHidden(),true);
 assert.equal(await host.locator('.visual-followups > button').isDisabled(),true);
 for(const width of [320,390,768,1440,1920]){await resizeViewport({width,height:1000});assert.equal(await page.evaluate(()=>innerWidth),width);await host.locator('.visual-followups').scrollIntoViewIfNeeded();assert.equal(await host.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`overflow at ${width}`);evidence.cases.push(`follow-up cards at ${width}px`);if(width===390||width===1440)await page.screenshot({path:path.join(folder,`followups-${width}.png`)});}
 // Exercise the actual shared source-copy controls and advice in the compiled UI.
 await host.evaluate(el=>el.remove());
 const servedSource=await page.evaluate(async()=>{const r=await fetch('/source-copy.js');return {status:r.status,body:await r.text()};});assert.equal(servedSource.status,200);assert.equal(crypto.createHash('sha256').update(servedSource.body).digest('hex'),digest(path.join(repo,'apps/web_app/web/source-copy.js')));
 await page.evaluate(()=>{
  const host=element('section','','answer-draft');host.id='public-research-qualification';host.style.padding='20px';host.append(element('h2','Saved application page'));
  host.append(window.WaypointSourceCopies.previewAction('fictional-job','fictional-record',{element,documents:()=>[{id:'fixture-cv',name:'Fictional candidate CV with a deliberately long descriptive filename for resizing.pdf',size:1024},{id:'fixture-letter',name:'Fictional cover letter.pdf',size:2048},{id:'fixture-cert',name:'Fictional professional registration.pdf',size:512}],api:async()=>{throw Error('No request is expected in this visual fixture');}}));
  const view=window.WaypointSourceCopies.previewView({views:[],rehearsal:{scope:'saved_candidate_contacts',halted:true,candidate_source:{scope:'saved_candidate_contacts'},public_research:[{form_actions_authorized:false,source_status:{degraded:true},result:{status:'advice_available',advice:'Check the documented input type and the page validation message before making another change.',evidence:[{url:'https://developer.mozilla.org/en-US/docs/Web/HTML/Element/input'}]}}]}},element,{inline:true});host.append(view);view.querySelector('details').open=true;document.querySelector('#workspace-pane').append(host);
 });
 const researchHost=page.locator('#public-research-qualification'),checkbox=researchHost.getByRole('checkbox',{name:'Research technical issues online'}),contacts=researchHost.getByRole('checkbox',{name:'Use saved contact details'}),history=researchHost.getByRole('checkbox',{name:'Use checked career history'});
 assert.equal(await contacts.isChecked(),false);
 assert.equal(await researchHost.getByText('This saved copy uses a snapshot of your contact details. Candidate documents have not been selected. Later steps and server validation still need review.',{exact:true}).count(),1);
 assert.equal(await checkbox.isChecked(),false);await checkbox.check();assert.equal(await checkbox.isChecked(),true);await checkbox.uncheck();
 assert.equal(await researchHost.getByText('These notes do not approve or retry any application action.',{exact:true}).count(),1);
 assert.equal(await researchHost.getByText('Some search services were unavailable. Results may be incomplete.',{exact:true}).count(),1);
 evidence.research_styles=await researchHost.evaluate(el=>[el,el.querySelector('.source-research'),...el.querySelectorAll('.source-research>p')].map(node=>{const s=getComputedStyle(node);return {tag:node.tagName,font:s.font,display:s.display,gap:s.gap,padding:s.padding,margin:s.margin,height:node.getBoundingClientRect().height};}));
 for(const width of [320,390,768,1440,1920]){await resizeViewport({width,height:1000});assert.equal(await page.evaluate(()=>innerWidth),width);await researchHost.scrollIntoViewIfNeeded();assert.equal(await researchHost.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`research overflow at ${width}`);await checkbox.check();await checkbox.uncheck();await contacts.check();assert.equal(await contacts.isChecked(),true);await contacts.uncheck();await history.check();assert.equal(await history.isChecked(),true);await history.uncheck();evidence.cases.push(`technical research controls and advice at ${width}px`);if(width===390||width===1440)await page.screenshot({path:path.join(folder,`research-${width}.png`)});}
 for(const factor of [0.8,1,1.25,1.5,2,4]){await resizeViewport({width:1440,height:1000});await controller.evaluate(async({origin,factor})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,factor);},{origin,factor});await page.bringToFront();await bounded(page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))),'Research zoom paint');assert.equal(await page.evaluate(()=>document.visibilityState),'visible');await checkbox.scrollIntoViewIfNeeded();await checkbox.check();assert.equal(await checkbox.isChecked(),true);await checkbox.uncheck();await contacts.check();assert.equal(await contacts.isChecked(),true);await contacts.uncheck();await history.check();assert.equal(await history.isChecked(),true);await history.uncheck();assert.equal(await researchHost.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`research overflow at zoom ${factor}`);evidence.cases.push(`technical research mouse toggle at zoom ${factor}`);if(factor===2)await captureViewport('research-zoom-2.png');}
 // Real rendered document picker; only fictional metadata, no model calls or delivery.
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 const picker=researchHost.locator('.source-document-picker');await picker.locator('summary').click();
 const addPdf=picker.getByRole('button',{name:'Add PDF',exact:true});
 await addPdf.click();await picker.getByLabel('Selected PDF',{exact:true}).nth(0).selectOption('fixture-cv');
 await addPdf.click();await picker.getByLabel('Document purpose',{exact:true}).nth(1).selectOption('cover_letter');await picker.getByLabel('Selected PDF',{exact:true}).nth(1).selectOption('fixture-letter');
 await addPdf.click();await picker.getByLabel('Document purpose',{exact:true}).nth(2).selectOption('supporting');await picker.getByLabel('Selected PDF',{exact:true}).nth(2).selectOption('fixture-cert');
 await picker.locator('.source-document-row').nth(2).getByLabel('Supporting document purpose',{exact:true}).fill('Professional registration');
 for(const width of [320,390,768,1440,1920]){
  await resizeViewport({width,height:1000});await picker.scrollIntoViewIfNeeded();
  assert.equal(await picker.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`PDF picker overflow at ${width}`);
  await picker.getByRole('searchbox',{name:'Find a saved PDF'}).fill('cover');
  assert.equal(await picker.getByLabel('Selected PDF',{exact:true}).nth(0).inputValue(),'fixture-cv');
  await picker.getByRole('searchbox',{name:'Find a saved PDF'}).fill('');
  evidence.cases.push(`selected candidate PDFs at ${width}px`);
  if(width===390||width===1440)await captureViewport(`candidate-pdfs-${width}.png`);
 }
 // A dragged pane can be narrow at a wide viewport; test content width independently.
 await resizeViewport({width:1440,height:1000});
 for(const width of [240,280,360,520]){
  await picker.evaluate((el,width)=>{el.style.boxSizing='border-box';el.style.width=width+'px';el.style.maxWidth='100%';},width);
  assert.equal(await picker.evaluate(el=>el.scrollWidth>el.clientWidth+1),false,`PDF picker content overflow at ${width}`);
  evidence.cases.push(`selected candidate PDFs in ${width}px pane`);
 }
 await picker.evaluate(el=>{el.style.width='';el.style.maxWidth='';el.style.boxSizing='';});
 for(const factor of [0.8,1,1.25,1.5,2,4]){
  await resizeViewport({width:1440,height:1000});await controller.evaluate(async({origin,factor})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,factor);},{origin,factor});
  await picker.getByRole('button',{name:'Remove',exact:true}).nth(2).scrollIntoViewIfNeeded();
  await bounded(page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)))),'PDF picker zoom paint');
  assert.equal(await picker.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`PDF picker overflow at zoom ${factor}`);
  evidence.cases.push(`selected candidate PDFs at zoom ${factor}`);
  if(factor===2)await captureViewport('candidate-pdfs-zoom-2.png');
 }
 await picker.getByRole('button',{name:'Remove',exact:true}).nth(2).click();assert.equal(await picker.locator('.source-document-row').count(),2);
 // Display a separately scoped fictional history result and stale-source annotation.
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 await page.evaluate(()=>{
  const host=element('section','','answer-draft');host.id='history-result-qualification';host.style.padding='20px';
  host.append(window.WaypointSourceCopies.previewView({candidate_profile_current:false,views:[{kind:'page',label:'Fictional career history',fields:[{label:'Current employer'}]}],rehearsal:{scope:'saved_candidate_materials',candidate_source:{contacts_selected:false,history_selected:true,documents:[]},history_plans:[{view:1,status:'proposed',plan:{proposals:[{}]},archive:{file:'answers/history-plan-001.json'}}],fields:[{view:1,label:'Current employer',kind:'text',status:'visually_matched',native_verified:true,candidate_history:{proposal:{entry_label:'Quality Engineer at Fictional Works'}}}]}},element,{inline:true}));document.querySelector('#workspace-pane').append(host);
 });
 const historyResult=page.locator('#history-result-qualification');
 for(const width of [320,390,768,1440,1920]){
  await resizeViewport({width,height:1000});await historyResult.scrollIntoViewIfNeeded();
  assert.equal(await historyResult.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`History result overflow at ${width}`);
  assert.equal(await historyResult.getByText('Saved candidate information has changed since this rehearsal. Review the saved answers before using them.',{exact:true}).count(),1);
  assert.equal(await historyResult.getByText('History questions and answers are saved in this application record.',{exact:true}).count(),1);
  assert.equal(await historyResult.getByText('Saved history · Quality Engineer at Fictional Works',{exact:true}).count(),1);
  evidence.cases.push(`checked history provenance and revision warning at ${width}px`);
  if(width===390||width===1440)await captureViewport(`history-result-${width}.png`);
 }

 await page.evaluate(()=>{
  const host=element('section','','answer-draft');host.id='facts-result-qualification';host.style.padding='20px';
  const qualificationPlans = [
   {view:1,status:'proposed',plan:{proposals:[{}, {}, {}, {}]},archive:{file:'answers/facts-plan-001.json'}},
   {view:1,status:'proposed',plan:{proposals:[{}],manual_review:[{}]},archive:{file:'answers/facts-plan-002.json'}},
  ];
  host.append(window.WaypointSourceCopies.previewView({candidate_facts_current:false,views:[{kind:'page',label:'Fictional reviewed qualifications',fields:[{label:'Technical skills'}]}],rehearsal:{scope:'saved_candidate_materials',candidate_source:{contacts_selected:false,facts_selected:true,documents:[]},qualification_plans:qualificationPlans,fields:[{view:1,label:'Technical skills',kind:'text',status:'visually_matched',native_verified:true,candidate_facts:{proposal:{sources:[{id:'fictional-source'}]}}}]}},element,{inline:true}));document.querySelector('#workspace-pane').append(host);
 });
 const factsResult=page.locator('#facts-result-qualification');
 for(const [width,zoom] of [[320,1],[390,1],[768,1],[1440,1],[1920,1],[960,2]]){
  await controller.evaluate(async({origin,zoom})=>{
   const tabs=await chrome.tabs.query({url:origin+'/*'});
   await chrome.tabs.setZoom(tabs[0].id,zoom);
  },{origin,zoom});
  await resizeViewport({width,height:1000});await factsResult.scrollIntoViewIfNeeded();
  assert.equal(await factsResult.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`Qualification result overflow at ${width}px and ${zoom} zoom`);
  assert.equal(await factsResult.getByText('Reviewed qualifications have changed since this rehearsal. Review these saved answers before using them.',{exact:true}).count(),1);
  assert.equal(await factsResult.getByText('1 reviewed qualification source',{exact:true}).count(),1);
  assert.equal(await factsResult.getByText('5 answers prepared from reviewed qualifications.',{exact:true}).count(),1);
  assert.equal(await factsResult.getByText('Some qualification questions need review. See the saved answer plans.',{exact:true}).count(),1);
  evidence.cases.push(`reviewed qualification provenance and revision warning at ${width}px and ${zoom} zoom`);
  if(width===390||width===1440)await captureViewport(`facts-result-${width}.png`);
  if(zoom===2)await captureViewport('facts-result-200.png');
 }
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 const laterImage={name:'0100.png',sha256:crypto.createHash('sha256').update(Buffer.from(crops[0],'base64')).digest('hex'),image_base64:crops[0]};
 await page.evaluate(async image=>{
  const host=element('section','','answer-draft');
  host.id='later-rehearsal-evidence';
  host.style.padding='20px';
  const earlier=Array.from({length:8},(_,index)=>({view:1,label:`Earlier answer ${index+1}`,kind:'text',status:'visually_matched'}));
  const preview={
   views:[
    {kind:'page'},{kind:'unsupported'},
    ...Array.from({length:6},(_,index)=>({kind:'page',section:index+2})),
    {kind:'page',section:8,field_count:2,fields:[{label:'Employer name',required:true},{label:'Job title',required:true}]},
   ],
   rehearsal:{
    scope:'fictional_saved_form',
    fields:[
     ...earlier,
     {view:9,label:'Employer name',kind:'text',status:'visually_matched',native_verified:true,image:image.name,sha256:image.sha256},
     {view:9,label:'Job title',kind:'text',status:'before_entry_review_required'},
    ],
    sections:[{view:9,status:'stopped',reason:'required_fields_unverified'}],
   },
  };
  host.dataset.detailLoads='0';
  const view=window.WaypointSourceCopies.savedPageDetails('fictional-job','fictional-rehearsal',{element,api:async(route,body)=>{
   if(route==='/api/attempts/source-page-details'&&body.id==='fictional-job'&&body.attempt_id==='fictional-rehearsal'){
    host.dataset.detailLoads=String(Number(host.dataset.detailLoads)+1);
    return {job_id:body.id,attempt_id:body.attempt_id,details:{kind:'recorded_preview',preview}};
   }
   if(route!=='/api/attempts/screenshot'||body.id!=='fictional-job'||body.attempt_id!=='fictional-rehearsal'||body.name!==image.name)throw Error('Saved image identity changed');
   return image;
  }});
  host.append(view);
  document.querySelector('#workspace-pane').append(host);
 },laterImage);
 const later=page.locator('#later-rehearsal-evidence');
 assert.equal(await later.getAttribute('data-detail-loads'),'0');
 await later.getByText('Saved page details',{exact:true}).click();
 const savedViews=later.getByRole('combobox',{name:'Saved page view'});
 await savedViews.waitFor();
 assert.equal(await later.getAttribute('data-detail-loads'),'1');
 assert.equal(await savedViews.locator('option').count(),8);
 await savedViews.selectOption('8');
 assert.equal(await later.getByText('Employer name · Text and image match',{exact:true}).count(),1);
 assert.equal(await later.getByText('Job title · Visual review stopped entry before any value was entered',{exact:true}).count(),1);
 assert.equal(await later.getByText('Required fields need review before continuing.',{exact:true}).count(),1);
 assert.equal(await later.getByText('Earlier answer 1',{exact:false}).count(),0);
 await later.getByRole('button',{name:'View field image',exact:true}).click();
 await later.locator('img').evaluate(image=>image.decode());
 for(const width of [320,390,1440]){
  await resizeViewport({width,height:1000});
  await later.scrollIntoViewIfNeeded();
  assert.equal(await later.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`Saved evidence overflow at ${width}`);
  evidence.cases.push(`later saved view and field capture at ${width}px`);
  if(width!==390)await captureViewport(`later-rehearsal-${width}.png`);
 }
 await controller.evaluate(async({origin})=>{
  const tabs=await chrome.tabs.query({url:origin+'/*'});
  await chrome.tabs.setZoom(tabs[0].id,2);
 },{origin});
 await later.scrollIntoViewIfNeeded();
 assert.equal(await savedViews.inputValue(),'8');
 assert.equal(await later.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,'Saved evidence overflow at 200%');
 evidence.cases.push('later saved view and field capture at zoom 2');
 await captureViewport('later-rehearsal-zoom-2.png');
 await controller.evaluate(async({origin})=>{
  const tabs=await chrome.tabs.query({url:origin+'/*'});
  await chrome.tabs.setZoom(tabs[0].id,1);
 },{origin});
 await page.evaluate(()=>{
  const host=element('section','','answer-draft');host.id='terminal-review-evidence';host.style.padding='20px';
  host.append(window.WaypointSourceCopies.previewView({
   views:[
    {kind:'page',section:5,field_count:1,fields:[{label:'Applicant name',required:true}]},
    {kind:'page',section:5,field_count:0,review_observation:true,observed_after_view:1,final_review:false},
   ],
   rehearsal:{scope:'fictional_saved_form',halted:true,fields:[],sections:[{view:1,status:'stopped',reason:'no_editable_fields',review_view:2}]},
  },element,{inline:true}));
  document.querySelector('#workspace-pane').append(host);
  const refusal=element('section','','answer-draft');refusal.id='model-refusal-evidence';refusal.style.padding='20px';
  refusal.append(window.WaypointSourceCopies.previewView({
   views:[{kind:'page',field_count:1,fields:[{label:'Applicant name',required:true}]}],
   model_admission:{mode:'unavailable',reason:'The selected model needs 22,642 MiB of available memory to start.'},
   rehearsal:{scope:'fictional_saved_form',halted:true,visual_gate:{required:true,available:false},fields:[]},
  },element,{inline:true}));
  document.querySelector('#workspace-pane').append(refusal);
 });
 const terminalReview=page.locator('#terminal-review-evidence');
 const modelRefusal=page.locator('#model-refusal-evidence');
 const terminalSelect=terminalReview.getByRole('combobox',{name:'Saved page view'});
 await resizeViewport({width:320,height:1000});
 await terminalReview.getByRole('button',{name:'Open review view',exact:true}).click();
 assert.equal(await terminalSelect.inputValue(),'1');
 assert.equal(await terminalSelect.evaluate(select=>select===document.activeElement),true);
 assert.equal(await terminalReview.getByText('The rehearsal stopped here. Inspect this saved view before continuing.',{exact:true}).count(),1);
 assert.equal(await terminalReview.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false);
 await captureViewport('terminal-review-320.png');
 evidence.cases.push('captured manual-review view at 320px');
 await modelRefusal.scrollIntoViewIfNeeded();
 assert.equal(await modelRefusal.getByText('Model startup stopped. The selected model needs 22,642 MiB of available memory to start.',{exact:true}).count(),1);
 assert.equal(await modelRefusal.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false);
 await captureViewport('model-refusal-320.png');
 evidence.cases.push('read-only view after model refusal at 320px');
 await resizeViewport({width:1440,height:1000});
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,2);},{origin});
 await terminalReview.scrollIntoViewIfNeeded();
 assert.equal(await terminalSelect.inputValue(),'1');
 assert.equal(await terminalReview.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false);
 await captureViewport('terminal-review-zoom-2.png');
 evidence.cases.push('captured manual-review view at zoom 2');
 await modelRefusal.scrollIntoViewIfNeeded();
 assert.equal(await modelRefusal.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false);
 evidence.cases.push('read-only view after model refusal at zoom 2');
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 const correctionId=await page.evaluate(async()=>{
  const value=await api('/api/facts',{text:'Fictional Rust tooling skill'});
  const host=element('section','','answer-draft');host.id='correction-qualification';host.style.padding='20px';
  const editor=qualificationCorrectionControl({id:value.id,text:'Fictional Rust tooling skill'});editor.open=true;host.append(editor);document.querySelector('#workspace-pane').append(host);return value.id;
 });
 const correction=page.locator('#correction-qualification');
 for(const width of [320,390,768,1440,1920]){
  await resizeViewport({width,height:1000});await correction.scrollIntoViewIfNeeded();
  assert.equal(await correction.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,`Qualification editor overflow at ${width}`);
  assert.equal(await correction.getByRole('button',{name:'Save correction',exact:true}).count(),1);
  assert.equal(await correction.getByRole('button',{name:'Cancel',exact:true}).count(),1);
  assert.equal(await correction.evaluate(el=>{const area=el.querySelector('textarea'),label=el.querySelector('label');return getComputedStyle(label).display==='grid'&&getComputedStyle(area).fontFamily===getComputedStyle(document.body).fontFamily&&area.getBoundingClientRect().width>=label.getBoundingClientRect().width*.95;}),true,'Qualification editor must use full-width shared form typography');
  evidence.cases.push(`qualification correction controls at ${width}px`);
  if(width===390||width===1440)await captureViewport(`facts-editor-${width}.png`);
 }
 await resizeViewport({width:1440,height:1000});await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,2);},{origin});
 await correction.scrollIntoViewIfNeeded();assert.equal(await correction.evaluate(el=>el.scrollWidth>el.clientWidth+1||document.documentElement.scrollWidth>innerWidth+1),false,'Qualification editor overflow at 200%');
 evidence.cases.push('qualification correction controls at zoom 2');await captureViewport('facts-editor-zoom-2.png');
 await controller.evaluate(async({origin})=>{const tabs=await chrome.tabs.query({url:origin+'/*'});await chrome.tabs.setZoom(tabs[0].id,1);},{origin});
 await correction.getByRole('textbox',{name:'Qualification',exact:true}).fill('Fictional corrected tooling skill');
 await correction.getByRole('button',{name:'Save correction',exact:true}).click();
 await page.waitForFunction(async id=>{const state=await api('/api/state');return !state.facts.some(f=>f.id===id)&&state.facts.some(f=>f.text==='Fictional corrected tooling skill');},correctionId);
 await correction.getByRole('button',{name:'Save correction',exact:true}).click();
 await correction.getByText('Qualification changed or is no longer active; reload before correcting it',{exact:false}).waitFor();
 evidence.cases.push('compiled correction route saves once and refuses stale editor source');
 assert.deepEqual(evidence.errors,[]);evidence.complete=true;console.log('Headless visual follow-up qualification passed: '+folder);
 }catch(error){evidence.error=error.stack;console.error(error);process.exitCode=1;}finally{
  try{if(context)await bounded(context.close(),'Browser context close',10000);evidence.cleanup.contextClosed=true;}catch(error){evidence.cleanup.errors.push(error.message);}
  try{if(browser?.isConnected())await bounded(browser.close(),'Browser disconnect',10000);evidence.cleanup.browserDisconnected=!browser||!browser.isConnected();}catch(error){evidence.cleanup.errors.push(error.message);}
  try{if(app.exitCode===null){app.kill();await bounded(new Promise(resolve=>{app.once('exit',resolve);if(app.exitCode!==null)resolve();}),'App close',5000);}evidence.cleanup.appExited=app.exitCode!==null||app.signalCode!==null;}catch(error){evidence.cleanup.errors.push(error.message);}
  if(evidence.cleanup.errors.length||!evidence.cleanup.contextClosed||!evidence.cleanup.browserDisconnected||!evidence.cleanup.appExited){evidence.complete=false;process.exitCode=1;}
  fs.writeFileSync(path.join(folder,'result.private.json'),JSON.stringify(evidence,null,2));console.log('Visual follow-up evidence: '+folder);
 }})();
