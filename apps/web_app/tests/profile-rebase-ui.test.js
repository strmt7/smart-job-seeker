const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('apps/web_app/web/app.js','utf8');
const line = name => source.split('\n').find(value=>value.startsWith(`function ${name}(`)||value.startsWith(`async function ${name}(`));
function node(tag,text=''){return {tag,textContent:text,children:[],listeners:{},setAttribute(){},append(...children){this.children.push(...children)},replaceChildren(...children){this.children=children},addEventListener(name,fn){this.listeners[name]=fn},remove(){}}}
function fixture(missingOption=false, latestName='Other edit'){
  const fields={first_name:{value:'My edit',labels:[{textContent:'First name'}]},city:{value:'Old city',labels:[{textContent:'City'}]},cv_template_id:{tagName:'SELECT',value:'old',options:[{value:'old'},...(missingOption?[]:[{value:'new'}])],labels:[{textContent:'CV template'}]}};
  const document={activeElement:null};
  fields.first_name.focus=()=>{document.activeElement=fields.first_name;};
  const save={focus(){document.activeElement=this;}};
  const form={elements:fields,children:[],querySelector(selector){return selector==='button[type=submit]'?save:null;},append(item){this.children.push(item)}};
  const latest={profile_revision:'b'.repeat(64),profile:{first_name:latestName,city:'New city',cv_template_id:'new'}};
  const ctx={document,profileEditRevision:'a'.repeat(64),profileEditBaseline:{first_name:'Original',city:'Old city',cv_template_id:'old'},api:async(path)=>{assert.equal(path,'/api/profile');return latest;},element:node,FormData:function(){return Object.entries(fields).map(([key,field])=>[key,field.value]);}};
  const offerProfileRebase = source.match(/^async function offerProfileRebase\([^]*?^}/m)?.[0];
  assert.ok(offerProfileRebase);
  vm.createContext(ctx);vm.runInContext(`${line('planProfileRebase')}\n${offerProfileRebase}`,ctx);
  return {ctx,form,fields,save};
}
async function chooseRebase({ctx,form}) {
  await ctx.offerProfileRebase(form);
  const box=form.children[0];
  const button=box.children.find(item=>item.tag==='button');
  ctx.document.activeElement=button;
  button.listeners.click();
  return box;
}
(async()=>{
  const x=fixture();assert.throws(()=>x.ctx.planProfileRebase({}, {}, []),/unavailable/);const box=await chooseRebase(x);
  assert.equal(x.fields.first_name.value,'My edit');assert.equal(x.fields.city.value,'New city');assert.equal(x.fields.cv_template_id.value,'new');
  assert.equal(x.ctx.profileEditRevision,'b'.repeat(64));assert.match(box.children[0].textContent,/conflicting fields.*First name/);
  assert.equal(x.ctx.document.activeElement,x.fields.first_name);
  const y=fixture(true);const failure=await chooseRebase(y);
  assert.equal(y.fields.city.value,'Old city');assert.equal(y.ctx.profileEditRevision,'a'.repeat(64));assert.match(failure.children[0].textContent,/selection is unavailable/);
  assert.equal(y.ctx.document.activeElement,y.save);
  const z=fixture(false,'Original');const same=await chooseRebase(z);
  assert.match(same.children[0].textContent,/no conflicting fields/);
  assert.equal(z.ctx.document.activeElement,z.save);
  console.log('Profile rebase checks passed.');
})().catch(error=>{console.error(error);process.exitCode=1});
