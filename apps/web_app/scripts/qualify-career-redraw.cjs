// Real workspace controls and synthetic delayed advice. No employer or model.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

async function checkCareer(browser, file, result) {
  const asset = name => fs.readFileSync(path.join(__dirname, '../web', name), 'utf8');
  const app = asset('app.js');
  const section = (start,end) => {
    const from = app.indexOf(start), to = app.indexOf(end,from);
    assert.ok(from>=0 && to>from);
    return app.slice(from,to);
  };
  const review = [section('function element(', '\n'),
    section('function formRescanDifference(', 'async function followFormNavigation('),
    section('function trackManualEdits(', 'function createFormMultiSelect(')].join('\n');
  const context = await browser.newContext({viewport:{width:1440,height:844},serviceWorkers:'block'});
  try {
    await context.route('**/*', route => {
      result.errors.push('Unexpected request');
      return route.abort();
    });
    const page = await context.newPage();
    page.setDefaultTimeout(7500);
    page.on('pageerror', error => result.errors.push(error.name));
    // Commit a fresh offline document before installing the review controllers.
    // The initial blank target may still be replacing its execution context.
    await page.goto('about:blank', {waitUntil:'load'});
    await page.setContent('<!doctype html><meta charset="utf-8"><style>'+asset('style.css')+
      '</style><style>'+asset('workspace-theme.css')+
      '</style><section style="max-width:620px;margin:auto;padding:16px"></section>'+
      '<script>'+review+'</script><script>'+asset('history-mapping.js')+'</script>');
    for (const width of [1440, 390]) {
      if (page.viewportSize().width !== width) await page.setViewportSize({width,height:844});
      for (const phase of ['pending', 'selected']) {
        console.log('Checking career review', width, phase);
        await page.evaluate(phase => {
          const root = document.querySelector('section');
          root.replaceChildren();
          delete window.release;
          delete window.original;
          const fields = ['first','second'].map(id => ({
            selector:'#'+id, label:'Employer', field_type:'text', sensitive:false,
            context:{sections:[{id,label:'Employment'}]}
          }));
          const answers = fields.map(({selector}, i) => {
            const input = document.createElement('input');
            input.id = selector.slice(1);
            const label = document.createElement('label');
            label.textContent = 'Employer '+(i+1);
            label.append(input);
            root.append(label);
            return {selector,input};
          });
          const manualEdits = new Map();
          trackManualEdits(manualEdits,fields,answers,[]);
          window.earlier = {manualEdits,fields,jobId:'sample',origin:'https://fixture.invalid'};
          window.CandidateHistory = {parse:()=>({employment:[{id:'one',employer:'Oak Books',reviewed:true}],education:[]})};
          window.notify = message => {throw Error(message);};
          let calls = 0;
          window.api = async route => {
            if (route === '/api/form/history-advice-pending') return {
              active:true,task_id:'fixture',binding:{session_id:'fixture',entry_id:'all',selectors:['#first','#second']}
            };
            if (route !== '/api/form/history-advice-status') throw Error('Unexpected operation');
            if (++calls === (phase === 'pending' ? 1 : 2)) {
              await new Promise(resolve => {window.release = resolve;});
            }
            return {status:'complete',advice:{mode:'form',proposals:fields.map(({selector},i)=>({
              selector,label:'Employer',entry_id:'one',component:'employer',source_sha256:'a'.repeat(64),review_sha256:'f'.repeat(64),
              value:{text:i?'River Press':'Oak Books'}
            }))}};
          };
          const panel = HistoryMapping.control({session_id:'fixture',fields},answers,{});
          panel.open = true;
          root.append(panel);
        }, phase);
        await page.getByText('Check pending suggestions',{exact:true}).click();
        if (phase === 'selected') {
          await page.getByLabel('Select all shown suggestions').check();
          assert.deepEqual(await page.locator('.history-proposal-label').allTextContents(),
            ['Employment · Section 1 — Employer','Employment · Section 2 — Employer']);
          assert.ok(await page.locator('.history-mapping').evaluate(el =>
            el.scrollWidth <= el.clientWidth+1 && el.getBoundingClientRect().right <= innerWidth));
          await page.screenshot({path:file(width+'-choices.png')});
          await page.getByText('Use selected suggestions',{exact:true}).click();
        }
        await page.waitForFunction(()=>typeof window.release==='function');
        await page.locator('#second').fill('Manual edit');
        await page.evaluate(()=>{
          const old = document.querySelector('#first');
          window.original = old;
          old.replaceWith(old.cloneNode(true));
          window.release();
        });
        await page.getByText(/The form changed\. Inspect the form again/).waitFor();
        assert.equal(await page.evaluate(()=>window.original.value),'');
        const values = await page.locator('#first,#second').evaluateAll(nodes=>nodes.map(el=>el.value));
        const retired = await page.locator('.history-proposal').count() === 0 &&
          await page.getByText('Check pending suggestions',{exact:true}).isDisabled();
        if (phase === 'selected') await page.screenshot({path:file(width+'-retired.png')});
        await page.evaluate(() => {
          const root = document.querySelector('section');
          const current = {origin:earlier.origin,review_mode:'active',fields:structuredClone(earlier.fields)};
          current.fields[1].context.sections[0].id = 'replacement';
          root.replaceChildren(element('p',formRescanDifference(earlier,current)));
          if (!appendEarlierEdits(root,earlier,current,'sample')) throw Error('Missing earlier edits');
          for (const field of current.fields) {
            const label=element('label',field.label);
            label.append(document.createElement('input'));
            root.append(label);
          }
        });
        await page.getByText('Your edits from the previous inspection').click();
        await page.getByText(/1 new or changed field\. 1 earlier field no longer matches/).waitFor();
        await page.getByText(/Review Employment — Employer \(field 2\)/).waitFor();
        await page.getByText('Earlier field 2 · Employment › Employer').waitFor();
        assert.equal(await page.locator('.earlier-answer').innerText(),'Manual edit');
        assert.deepEqual(await page.locator('input').evaluateAll(nodes=>nodes.map(el=>el.value)),['','']);
        assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
        if (phase === 'selected') await page.screenshot({path:file(width+'-notes.png')});
        result.cases.push({width,phase,values,retired,referenceOnly:true});
      }
    }
  } finally {await context.close();}
}

module.exports = {checkCareer};
