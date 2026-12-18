// Exercise the actual UI comparison helper without starting the app or a browser.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '../web/app.js'), 'utf8');
const start = source.indexOf('function visualComparisonStatus(');
const end = source.indexOf('function showAutomaticFit(', start);
assert.ok(start >= 0 && end > start, 'UI comparison helper must be present');
const status = vm.runInNewContext(`${source.slice(start, end)}; visualComparisonStatus`);
const needsRefresh = vm.runInNewContext(`${source.slice(start, end)}; visualReviewNeedsQueueRefresh`);
const autoRetry = vm.runInNewContext(`${source.slice(start, end)}; visualAutoRetryCandidates`);
assert.equal(needsRefresh({comparisons:[{status:'differs_from_transcription'}]}), true);
assert.equal(needsRefresh({comparisons:[{status:'unobserved',dom_status:'unconfirmed'}]}), true);
assert.equal(needsRefresh({comparisons:[{status:'unobserved'}]}), false);
assert.equal(needsRefresh({comparisons:[]}), false);
const field = {label: 'Email', expected: 'candidate@example.invalid', dom_status:'matches'};
const observed = {label: 'email', visible_value: field.expected};
assert.equal(status(field, [field], [observed], true), 'transcription and live value match reviewed answer');
assert.equal(status({...field,dom_status:'unconfirmed'}, [field], [observed], true), 'live field value not confirmed');
assert.equal(status({...field,dom_status:undefined}, [field], [observed], true), 'live field value not confirmed');
const earlier = {label:'Email',expected:field.expected,status:'unobserved'};
for(const conflict of [{ambiguous:true},{expected:'changed'},{label:'Referee — Email'}]){
 assert.equal(autoRetry([earlier],[],true,true,[{...earlier,...conflict}],
  [{label:'Email',selector:'#email'}],[{value:'#email'}]).total,0);
}
const later = {label:'Email',expected:field.expected,status:'matches_transcription',dom_status:'matches'};
assert.equal(status(earlier,[earlier],[observed],true,[later]), 'transcription and live value match reviewed answer');
assert.equal(status(earlier,[earlier],[observed],true,[later,{...later,dom_status:'unconfirmed'}]), 'live field value not confirmed');
assert.equal(status(earlier,[earlier],[observed],true,[{...later,expected:'different'}]), 'reviewed answer changed during inspection');
assert.equal(status(earlier,[earlier],[observed],false,[later]), 'capture changed or freshness could not be confirmed');
const ambiguous = {...field, ambiguous: true};
assert.equal(status(earlier,[earlier],[observed],true,[later,ambiguous]),'not uniquely observed');
assert.equal(status(earlier,[earlier],[observed],true,[later,{...earlier,status:'differs_from_transcription'}]),'transcription differs from reviewed answer');
assert.equal(status(earlier,[earlier],[observed],true,[later,{...later,expected:'changed'}]),'reviewed answer changed during inspection');
assert.equal(status(earlier,[earlier],[observed],true,[later,{...later,label:'Reference — Email'}]),'not uniquely observed');
assert.equal(status(ambiguous, [ambiguous], [observed], true), 'not uniquely observed');
assert.equal(status(ambiguous, [ambiguous], [observed], false), 'capture changed or freshness could not be confirmed');
assert.equal(status(field, [field], [observed], false), 'capture changed or freshness could not be confirmed');
assert.equal(status(field, [field], [], true), 'not uniquely observed');
assert.equal(status(field, [field], [observed, observed], true), 'not uniquely observed');
assert.equal(status(field, [field, field], [observed], true), 'not uniquely observed');
assert.equal(status(field, [field], [{label: 'Email', visible_value: 'other'}], true), 'transcription differs from reviewed answer');
const multiline = {label: 'First name', expected: 'Example', dom_status:'matches'};
assert.equal(status(multiline, [multiline], [{label:'Application — First name',visible_value:'Example'}], true), 'transcription and live value match reviewed answer');
assert.equal(status(multiline, [multiline,{label:'Reference — First name',expected:'Another'}], [{label:'Application — First name',visible_value:'Example'}], true), 'not uniquely observed');
assert.equal(status(multiline, [multiline], [{label:'Application — First name',visible_value:'Example'},{label:'Reference — First name',visible_value:'Another'}], true), 'not uniquely observed');
assert.equal(status({...multiline,label:'Applicant — First name'}, [{...multiline,label:'Applicant — First name'}], [{label:'First name',visible_value:'Example'}], true), 'not uniquely observed');
assert.equal(status(multiline, [multiline], [{label: ' FIRST\n  NAME ', visible_value: 'Example'}], true), 'transcription and live value match reviewed answer');
assert.equal(status(multiline, [multiline, {label: 'FIRST\nNAME', expected: 'Example'}], [{label: 'First name', visible_value: 'Example'}], true), 'not uniquely observed');
assert.equal(status(multiline, [multiline], [{label: 'FIRST NAME', visible_value: 'Example'}, {label: 'First\nname', visible_value: 'Example'}], true), 'not uniquely observed');
assert.equal(status(multiline, [multiline], [{label: '\ufeffFirst name', visible_value: 'Example'}], true), 'not uniquely observed');
const international = {label: 'Prénom complet', expected: 'Élodie', dom_status:'matches'};
const translated = {label: 'PRÉNOM\u00a0COMPLET', visible_value: 'Élodie'};
assert.equal(status(international, [international], [translated], true), 'transcription and live value match reviewed answer');
assert.equal(status(international, [international, {label: 'PRÉNOM\u00a0COMPLET', expected: 'Élodie'}], [translated], true), 'not uniquely observed');
assert.equal(status(international, [international], [translated, {label: 'Prénom complet', visible_value: 'Élodie'}], true), 'not uniquely observed');
console.log('Visual comparison UI checks passed.');

const twoExpected=[{label:'Applicant — Email',expected:'candidate@example.invalid',dom_status:'matches'},{label:'Reference — Email',expected:'referee@example.invalid',dom_status:'matches'}],twoObserved=[{label:'Applicant — Email',visible_value:'candidate@example.invalid'},{label:'Reference — Email',visible_value:'referee@example invalid'}],fields=[{label:'Applicant — Email',selector:'#a'},{label:'Reference — Email',selector:'#b'}],available=[{value:'#a'},{value:'#b'}];
assert.deepEqual(Array.from(autoRetry(twoExpected,twoObserved,true,true,[],fields,available).selectors),['#b']);
assert.equal(autoRetry(twoExpected,twoObserved,false,true,[],fields,available).total,0);
assert.equal(autoRetry(twoExpected,twoObserved,true,false,[],fields,available).total,0);
assert.equal(autoRetry(twoExpected,[twoObserved[1]],true,true,[],fields,available).total,0);
assert.deepEqual(Array.from(autoRetry(twoExpected,[{...twoObserved[0],visible_value:'wrong'},twoObserved[1]],true,true,[],fields,available).selectors),['#a','#b']);
assert.equal(autoRetry(twoExpected,twoObserved,true,true,[],[...fields,{label:'Reference — Email',selector:'#c'}],[...available,{value:'#c'}]).total,0);
assert.equal(autoRetry(twoExpected,twoObserved,true,true,[{...twoExpected[1],dom_status:'unconfirmed'}],fields,available).total,0);
console.log('Automatic visual retry eligibility checks passed.');

const month={label:'Start month',expected:'2020-06',status:'matches_transcription',dom_status:'matches',normalization:{method:'native_display',field_type:'month',visible_value:'June 2020',canonical_value:'2020-06'}},monthObserved=[{label:'Start month',visible_value:'June 2020'}];
assert.equal(status(month,[month],monthObserved,true),'transcription and live value match reviewed answer');
assert.equal(status({...month,dom_status:'unconfirmed'},[month],monthObserved,true),'live field value not confirmed');
assert.equal(status(month,[month],[{label:'Start month',visible_value:'June 2021'}],true),'transcription differs from reviewed answer');
assert.equal(status({...month,normalization:{...month.normalization,canonical_value:'2020-07'}},[month],monthObserved,true),'transcription differs from reviewed answer');
assert.equal(status({...month,normalization:{...month.normalization,field_type:'text'}},[month],monthObserved,true),'transcription differs from reviewed answer');
assert.equal(status(month,[month],monthObserved,false),'capture changed or freshness could not be confirmed');
console.log('Typed native-display comparison requires exact source observation, canonical value, type and live verification.');

// Treat separators as structure only between exact components of a known scoped label.
const nested = {label:'Applicant — Work history — E-mail',expected:'A@example.invalid',status:'matches_transcription',dom_status:'matches'};
const reading = label => ({label,visible_value:nested.expected});
const confirmed = 'transcription and live value match reviewed answer';
for (const [first,second] of [
 ['Applicant - Email','Applicant — Email'],
 ['Applicant — Work - Email','Applicant - Work — Email'],
 ['Email','Reference — Email']
]){
 const items=[first,second].map(label=>({...nested,label}));
 for(const item of items){
  assert.equal(status(item,items,[reading(item.label)],true),'not uniquely observed');
 }
}
for(const label of ['Applicant—Work history—E-mail','Applicant – Work history - E-mail','Applicant -- Work history — E-mail']){
  assert.equal(status(nested,[nested],[reading(label)],true),confirmed);
}
for(const label of ['Applicant – Employment - E-mail','Reference — Work history — E-mail','Applicant — Work history — Email','Work history — E-mail','Applicant-Work history-E-mail']){
  assert.equal(status(nested,[nested],[reading(label)],true),'not uniquely observed');
}
const alternate = reading('Applicant - Work history - E-mail');
assert.equal(status(nested,[nested],[alternate,reading(nested.label)],true),'not uniquely observed');
assert.equal(status(nested,[nested,{...nested,label:alternate.label}],[alternate],true),'not uniquely observed');
assert.equal(status(nested,[nested],[{...alternate,visible_value:'a@example.invalid'}],true),'transcription differs from reviewed answer');
assert.equal(status(nested,[nested],[alternate],false),'capture changed or freshness could not be confirmed');
const missingScoped = {label:'Candidate — Email',expected:'A@example.invalid',status:'unobserved'};
const otherScoped = {label:'Candidate — Full name',expected:'A Example',status:'unobserved'};
const grouped = [missingScoped,otherScoped];
const groupedFields = grouped.map(({label},i)=>({label,selector:'#contact'+i}));
const groupedOptions = groupedFields.map(({selector})=>({value:selector}));
const misread = grouped.map(({label,expected})=>({label:label.replace('Candidate','Candide'),visible_value:expected}));
assert.deepEqual(Array.from(autoRetry(grouped,misread,true,true,grouped,groupedFields,groupedOptions).selectors),['#contact0','#contact1']);
assert.equal(autoRetry(grouped,misread,false,true,grouped,groupedFields,groupedOptions).total,0);
