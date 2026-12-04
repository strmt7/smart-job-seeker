const assert=require('node:assert/strict');
const fs=require('node:fs');
const vm=require('node:vm');
const source=fs.readFileSync('apps/web_app/web/app.js','utf8');
const controllers=source.slice(source.indexOf('async function startTemplateRedraft('), source.indexOf('\nfunction showLetter('));
function node(tag,text='',className=''){return {tag,text,className,children:[],listeners:{},append(...items){this.children.push(...items)},setAttribute(){},addEventListener(event,fn){this.listeners[event]=fn}}}
const calls=[];let confirmed=false;
const context={TextEncoder,element:node,document:{createElement:node},window:{confirm:()=>confirmed},notify:()=>{},draftPriorities:new Map([['job',new Set(['fact'])]]),startSelectedDraft:async(job,kind,priorities,options)=>calls.push({job,kind,priorities,options})};
const render=vm.runInNewContext(`${controllers}; showTemplateVision`,context);
(async()=>{const panel=node('div');render(panel,{page:1,pages:1,text:'Old',image:'abc',other_pages_not_transcribed:0},{id:'job'},{kind:'cv'},'old-task');const details=panel.children[0],text=details.children.find(item=>item.tag==='textarea'),button=details.children.find(item=>item.tag==='button');text.value='Corrected';await button.listeners.click();assert.equal(calls.length,0);confirmed=true;await button.listeners.click();assert.equal(calls.length,1);assert.equal(calls[0].options.reviewed_template_text,'Corrected');assert.equal(calls[0].options.template_draft_id,'old-task');assert.equal(calls[0].options.template_reviewed,true);assert.equal(calls[0].priorities[0],'fact');assert.equal(calls[0].job,'job');assert.equal(calls[0].kind,'cv');console.log('Reviewed transcription redraft UI checks passed.');})().catch(error=>{console.error(error);process.exitCode=1});
