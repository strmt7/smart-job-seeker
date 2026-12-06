const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/scripts/qualify-layout.cjs','utf8');
const start = source.indexOf('function accessibleControlNames(');
const end = source.indexOf('async function auditAccessibleNames(',start);
assert.ok(start >= 0 && end > start);
const names = vm.runInNewContext(`${source.slice(start,end)}\naccessibleControlNames`);
const node = (role, name, extras = {}) => ({
  role:{value:role}, name:{value:name}, properties:[{name:'focusable',value:{value:true}}],
  ...extras,
});
const result = names([
  node('button','Save'), node('textbox','   '), node('checkbox',''),
  node('link','Job details'), node('DisclosureTriangle','Local tools'),
  node('button','',{ignored:true}),
  node('button','',{properties:[{name:'focusable',value:{value:true}},{name:'disabled',value:{value:true}}]}),
  node('textbox','',{properties:[]}), node('paragraph',''),
]);
assert.deepEqual(JSON.parse(JSON.stringify(result)),{controls:5,unnamed:['textbox','checkbox']});
assert.deepEqual(JSON.parse(JSON.stringify(names([]))),{controls:0,unnamed:[]});
console.log('Rendered accessible-name inventory excludes hidden, disabled and nonfocusable controls.');
