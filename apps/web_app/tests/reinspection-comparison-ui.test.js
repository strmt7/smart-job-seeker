const assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const script = fs.readFileSync('apps/web_app/web/app.js','utf8');
const helper = script.slice(script.indexOf('function showReinspectionPreview('), script.indexOf('function showOtherRoles('));
function node(tag,text='',className='') {
  return {tag,textContent:text,className,children:[],append(...items){this.children.push(...items);}};
}
const ctx={element:node};
vm.runInNewContext(helper,ctx);
function compare(before,after,existing=true,section) {
  const panel=node('div');
  ctx.showReinspectionPreview(panel,{saved:{existing},previous_description:{text:before,truncated:false},
    job:{description:after,observed_section:section}});
  return panel.children;
}
const [view]=compare('Old fictional duties','New fictional duties');
assert.match(view.children[1].textContent,/not changed/);
const [before,after]=view.children[2].children;
assert.equal(before.children[1].textContent,'Old fictional duties');
assert.equal(after.children[1].textContent,'New fictional duties');
assert.equal(after.children[1].dir,'auto');
assert.equal(compare('same','same').length,0);
assert.equal(compare('old','new',false).length,0);
const [alternative]=compare('old','',true,{text:'Other duties'});
assert.equal(alternative.children[2].children.length,1);
assert.equal(alternative.children.at(-1).tag,'details');
console.log('Reinspection comparison UI checks passed.');
