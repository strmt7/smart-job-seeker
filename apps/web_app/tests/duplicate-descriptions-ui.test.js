const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');

const source = fs.readFileSync('apps/web_app/web/app.js', 'utf8');
const start = source.indexOf('function comparisonPassages(');
const end = source.indexOf('function duplicateReviewPair(', start);
assert.ok(start >= 0 && end > start);
const script = source.slice(start,end);
const requests = [];
function element(tag,textContent='',className='') {
  return {
    tag, textContent, className, children: [], events: {}, isConnected:true,
    addEventListener(event,fn){ this.events[event]=fn; },
    setAttribute(key,value){ this[key]=value; },
    append(...children){ this.children.push(...children); },
    replaceChildren(...children){ this.children=children; },
  };
}
const {comparisonPassages,duplicateDescriptions}=vm.runInNewContext(script+
  '({comparisonPassages,duplicateDescriptions})',{element,api:(path,body)=>new Promise((resolve,reject)=>{
    requests.push({path,body,resolve,reject});
  })});

for (const texts of [
  ['Same. Extra. Same.', 'Same. Extra.'],
  ['Γραφείο στην Αθήνα.\nΑμοιβή 1200 €.', 'Γραφείο στην Αθήνα.\nΑμοιβή 1500 €.'],
  ['職種は開発です。週２日出社。','職種は開発です。週３日出社。'],
  ['المهام\nباريس', 'المهام\nأثينا'],
  ['Offices\nParis\nLondon','Offices\nLondon\nParis'],
  ['Café\r\nHello','Cafe\u0301\nHello'],
  ['\n'.repeat(30000),' '.repeat(30000)],
]) {
  const runs=comparisonPassages(texts);
  for (const [i,list] of runs.entries()) assert.equal(list.map(r=>r.text).join(''),texts[i]);
}
const changes=(a,b)=>comparisonPassages([a,b]).map(r=>r.filter(item=>item.different).map(item=>item.text).join(''));
assert.equal(changes('Common. Common.','Common.')[0],'Common.');
assert.equal(changes('Office in Athens.\nSalary: €1200','Office in Athens.\nSalary: €1500')[0],'Salary: €1200');
assert.equal(changes('職種は開発です。週２日出社。','職種は開発です。週３日出社。')[1],'週３日出社。');
assert.equal(changes('Café\r\nHello','Cafe\u0301\nHello')[0],'');
assert.equal(changes('Paris\nLondon','London\nParis')[1],'');
assert.equal(vm.runInNewContext(script+'comparisonPassages(["a","b"])',{Intl:{}}),null);

const first={id:'a',content_hash:'a1'}, other={id:'b'};
const result={revision:8,first:{job_id:'a',description:'Shared.\n<a>literal</a>',truncated:false},
  second:{job_id:'b',description:'Shared.\nΈδρα: Αθήνα',truncated:false}};
const panel=duplicateDescriptions(first,other,8);
const [,status,versions]=panel.children;
const toggle=open=>{panel.open=open;return panel.events.toggle();};
(async()=>{
  assert.equal(requests.length,0);
  const old=toggle(true);
  assert.equal(requests[0].path,'/api/duplicates/descriptions');
  assert.deepEqual(JSON.parse(JSON.stringify(requests[0].body)),{id:'a',other:'b',revision:8,content_hash:'a1',other_hash:null});
  await toggle(false);
  const fresh=toggle(true);
  requests[1].resolve(result);
  await fresh;
  requests[0].reject(new Error('stale'));
  await old;
  assert.match(status.textContent,/Highlighted/);
  const content=i=>versions.children[i].children[1];
  assert.equal(content(0).children[1].tag,'mark');
  assert.equal(content(0).children[1].textContent,'<a>literal</a>');
  assert.equal(content(1).children[1].textContent,'Έδρα: Αθήνα');
  await toggle(false);
  assert.equal(versions.children.length,0);
  for (const invalid of [{revision:9},{first:result.second},{second:null},
    {second:{...result.second,truncated:null}}, {second:{...result.second,description:'x'.repeat(30001)}}]) {
    const running=toggle(true);
    requests.at(-1).resolve({...result,...invalid});
    await running;
    assert.equal(versions.children.length,0);
    assert.match(status.textContent,/Refresh/);
    await toggle(false);
  }
  for(const partial of [{truncated:true},{description:''}]){
    const running=toggle(true);
    requests.at(-1).resolve({...result,second:{...result.second,...partial}});
    await running;
    assert.match(status.textContent,/incomplete/);
    assert.equal(content(0).textContent,result.first.description);
    assert.equal(content(0).children.length,0);
    assert.equal(content(1).textContent,partial.truncated?result.second.description:'No description saved.');
    await toggle(false);
  }
  const pending=toggle(true);
  panel.isConnected=false;
  requests.at(-1).resolve(result);
  await pending;
  assert.equal(versions.children.length,0);
  console.log('Saved description comparison checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1;});
