const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const test=require('node:test');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=source.split('\n').find(item=>item.startsWith('function listingObservationText('));
assert.ok(line);
const find=name=>source.split('\n').find(item=>item.startsWith(`function ${name}(`));
const text=vm.runInNewContext(`${find('currentListingObservation')}\n(${line})`);
assert.match(text({status:'recent',age_seconds:10}),/less than an hour ago.*availability unverified/);
assert.match(text({status:'old',age_seconds:259201}),/3 days ago.*refresh recommended.*availability unverified/);
for(const value of [null,{}, {status:'recent',age_seconds:-1}, {status:'old',age_seconds:NaN}])assert.match(text(value),/Availability unknown/);
const filter={checked:true},query={value:''},review={checked:false};
const context={jobObservationSnapshotAt:1000000,Date:{now:()=>1000000},document:{querySelector:s=>({'#filter':query,'#review-only':review,'#observation-filter':filter})[s]},state:{reviews:[],jobs:[
 {job:{id:'recent',title:'Engineer',employer:'Example',location:''},observation:{status:'recent',age_seconds:1}},
 {job:{id:'old',title:'Engineer',employer:'Example',location:''},observation:{status:'old',age_seconds:300000}},
 {job:{id:'unknown',title:'Engineer',employer:'Example',location:''},observation:{status:'unknown'}},
 {job:{id:'bad',title:'Engineer',employer:'Example',location:''},observation:{status:'recent',age_seconds:-1}}
]}};
const filteredJobs=source.match(/^function filteredJobRows\([^]*?^}/m)?.[0];
assert.ok(filteredJobs);
vm.runInNewContext([find('observationElapsedSeconds'),find('currentListingObservation'),find('jobObservationNeedsReview'),find('jobNeedsAvailabilityReview'),find('activeWorkspaceJob'),filteredJobs,'this.filtered=filteredJobRows'].join('\n'),context);
assert.equal(context.filtered().map(row=>row.job.id).join(','),'old,unknown,bad');
context.state.jobs[0].observation.age_seconds=259200;
assert.equal(context.filtered().map(row=>row.job.id).join(','),'old,unknown,bad');
context.Date.now=()=>1001000;
assert.equal(context.filtered().map(row=>row.job.id).join(','),'recent,old,unknown,bad');
assert.match(text({status:'recent',age_seconds:259200},1),/refresh recommended/);
assert.match(text({status:'recent',age_seconds:1},null),/Availability unknown/);
context.Date.now=()=>999000;
assert.equal(context.filtered().length,4);
filter.checked=false;assert.equal(context.filtered().length,4);
const panels=[{},{}];
const calls=[];
const refreshBoard=vm.runInNewContext(`(${find('refreshSourceBoard')})`,{
 element:(tag,label)=>({tag,label,addEventListener:(event,handler)=>{assert.equal(event,'click');calls.push(handler);}}),
 document:{querySelector:selector=>panels[selector==='details.job-tools'?0:1]},
 notify:()=>{},
 startDiscovery:(targets,plan,id)=>calls.push(JSON.stringify({targets,plan,id}))
});
const selectedJob={id:'fictional',source:'lever',canonical_url:'https://jobs.eu.lever.co/example/role'};
assert.equal(refreshBoard(selectedJob,null),null);
assert.equal(refreshBoard(selectedJob,{source:'lever-eu',board:'example'}).label,'Refresh source board');
calls.shift()();
assert.ok(panels.every(panel=>panel.open));
assert.deepEqual(JSON.parse(calls.shift()),{targets:[{source:'lever-eu',board:'example'}],plan:null,id:'fictional'});
const resultText=vm.runInNewContext(`(${source.match(/^function listingBoardCheckText\([^]*?^}/m)[0]})`);
assert.match(resultText({status:'found'}),/exact link.*haven’t checked whether you can apply/i);
assert.match(resultText({status:'not_seen'}),/missing.*may still be open/i);
assert.match(resultText({status:'unavailable'}),/couldn’t check/i);

test('Jobicy publisher availability is not presented as an employer vacancy check', () => {
 const note = source.match(/^function jobicyAvailabilityNote\([^]*?^}/m)?.[0];
 assert.ok(note);
 const render = vm.runInNewContext(`(${note})`, {element:(tag,text,className)=>({tag,text,className})});
 assert.equal(render(null), null);
 assert.equal(render({source:'lever'}), null);
 const notice = render({source:'jobicy'});
 assert.equal(notice.tag, 'p');
 assert.equal(notice.className, 'footnote');
 assert.match(notice.text, /Publisher availability does not verify an active vacancy or an application route/);
 assert.equal(source.match(/jobicyAvailabilityNote\(job\)/g).length, 4);
});

test('Jobicy retries interrupted local reads with the same admission identity', async () => {
 const match = source.match(/^function jobicyStatusButton\([^]*?^}/m)?.[0];
 assert.ok(match);
 for (const refused of [false, true]) {
  const requests = [], notices = [];
  let starting = 0, checking = 0, refreshed = 0;
  const button = {dataset: {}, setAttribute() {}, removeAttribute() {},
   addEventListener(event, callback) { this[event] = callback; }};
  const publicChecks = source.slice(source.indexOf('async function startPublicCheck('), source.indexOf('function pendingApplicationCheck('));
  const render = vm.runInNewContext(`${publicChecks}\n(${match})`, {
   checkingJobicy: false, element: () => button,
   document: {querySelector: () => button},
   crypto: {getRandomValues: bytes => bytes.fill(17)},
   notify: text => notices.push(text), refresh: async () => { refreshed++; },
   setTimeout: resolve => resolve(),
   api: async (path, body) => {
    requests.push({path, body: {...body}});
    if (path === '/api/jobicy-status/start') {
     if (refused) throw Object.assign(new Error('Check once per hour'), {httpStatus: 429});
     if (++starting === 1) throw new TypeError('The start response was interrupted');
     return {task_id: 'accepted-task', listings: 1};
    }
    assert.equal(path, '/api/jobicy-status/poll');
    if (++checking === 1) throw new TypeError('The poll response was interrupted');
    return {status: 'complete'};
   },
  });
  await render({job: {id: 'selected-role'}, jobicy_status_supported: true}).click();
  const admission = {path: '/api/jobicy-status/start', body: {id: 'selected-role', request_id: '11'.repeat(16)}};
  const poll = {path: '/api/jobicy-status/poll', body: {task_id: 'accepted-task'}};
  assert.deepEqual(requests, refused ? [admission] : [admission, admission, poll, poll]);
  assert.equal(refreshed, refused ? 0 : 1);
  assert.equal(notices.at(-1), refused ? 'Check once per hour' : 'Jobicy availability check complete.');
 }
});
console.log('Listing observation UI checks passed.');
