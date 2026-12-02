const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const line=source.split('\n').find(item=>item.startsWith('function listingObservationText('));
assert.ok(line);
const find=name=>source.split('\n').find(item=>item.startsWith(`function ${name}(`));
const text=vm.runInNewContext(`${find('currentListingObservation')}\n(${line})`);
assert.match(text({status:'recent',age_seconds:10}),/less than an hour ago.*availability unverified/);
assert.match(text({status:'old',age_seconds:259201}),/3 days ago.*refresh recommended.*availability unverified/);
for(const value of [null,{}, {status:'recent',age_seconds:-1}, {status:'old',age_seconds:NaN}])assert.match(text(value),/time unknown/);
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
assert.match(text({status:'recent',age_seconds:1},null),/time unknown/);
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
const resultText=vm.runInNewContext(`(${find('listingBoardCheckText')})`);
assert.match(resultText({status:'found'}),/exact saved listing URL.*availability/i);
assert.match(resultText({status:'not_seen'}),/does not establish closure/i);
assert.match(resultText({status:'unavailable'}),/could not be checked/i);
console.log('Listing observation UI checks passed.');
