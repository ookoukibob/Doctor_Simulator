// Exhaustive ordinary-treatment score and feedback regression against shipped WASM.
// Optional JSON report: node tests/ordinary-feedback-matrix.cjs /tmp/report.json
'use strict';
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path'), zlib=require('node:zlib'), crypto=require('node:crypto');
const root=path.resolve(__dirname,'..'), reportPath=process.argv[2];
const bundle=fs.readFileSync(path.join(root,'engine.js'),'utf8');
const wasm=zlib.gunzipSync(Buffer.from(bundle.match(/\bconst data\s*=\s*"([A-Za-z0-9+/=]+)"/)[1],'base64'));
const wasmHash=crypto.createHash('sha256').update(wasm).digest('hex');
let e,response,lastSave,seed=0x61756474;
const read=(p,l)=>Buffer.from(e.memory.buffer,p,l).toString('utf8');
e=new WebAssembly.Instance(new WebAssembly.Module(wasm),{browser:{
 random_bytes(p,l){const bytes=new Uint8Array(e.memory.buffer,p,l);for(let i=0;i<l;i++){seed^=seed<<13;seed^=seed>>>17;seed^=seed<<5;bytes[i]=seed&255}},
 reply(p,l){response=JSON.parse(read(p,l));},persist(p,l){lastSave=read(p,l);return true;}
}}).exports;
function input(x){const b=Buffer.from(JSON.stringify(x)),p=e.input(b.length);new Uint8Array(e.memory.buffer,p,b.length).set(b);response=null;}
function act(x){input(x);e.action();assert(response);return response;}
function must(x){const r=act(x);assert(!r.error,r.error);return r;}
function restore(g){input(g);assert(e.restore(),response?.error||'restore failed');assert.equal(response.skipped,null);}
const cat=must({kind:'view'}), cases=cat.cases, allDevices=cat.devices;
assert.equal(cases.length,1082);
const deptRules=Object.fromEntries(cat.departments.map(d=>[d.id,JSON.parse(fs.readFileSync(path.join(root,'database',d.id,'drugs.json'),'utf8')).rules||[]]));
const ordinary=cases.map((c,index)=>({c,index})).filter(({c})=>!c.wardPlan&&(['correctDrugIds','effectiveRegimens','effectiveDrugIds','secondaryDrugIds'].some(k=>c[k]?.length)||deptRules[c.department].some(r=>r.reviewedForGame&&r.caseId===c.id&&r.diagnosisId===c.correctDiagnosisId)));
assert.equal(ordinary.length,502);
must({kind:'start',department:'general_surgery',difficulty:'hard',mode:'endless',level:1});
const template=JSON.parse(lastSave), src=template.patients.find(p=>p.status==='active');assert(src);
const report={wasmSha256:wasmHash,catalogCases:cases.length,ordinaryRoutes:ordinary.length,difficulty:'hard',syntheticFixture:'actual shipped case data, engine-generated initial save, isolated patient, timing disabled, real diagnosis and real drug/device actions, exercise both order sequences',counts:{},results:[],failures:[],observations:{completeRiskNotExplicitlyWarned:[],pureDrugOmissionUnavailable:[],deviceOmissionRequiresSubstitute:[],riskNotOffered:[],noIncompatibleNondecoy:[],unavailableAlternate:[],monitorCategoryCatalogMismatch:[]},perCase:[]};
const add=(o,k,n=1)=>o[k]=(o[k]||0)+n, array=x=>x||[];
const uniq=x=>[...new Set(x)], contained=(a,b)=>a.every(x=>b.includes(x)), key=a=>[...a].sort().join('|');
function fixture(c,index,hints=false){
 const p={...src,case:index,variant:0,name:'测试患者',age:c.ageRange[0],slot:'wd-01',status:'active',critical:false,unstable:false,stabilized:false,countdown:0,
  complexity:c.initialComplexity,severity:[-15,-30,-50,-70,-90].filter(x=>c.initialComplexity<x).length,
  face:c.initialFace||'F0',progression:1e6,deterioration:1e6,diagnosis:'',correct:null,physical:false,interviewed:true,needs_admission:true,admitted:true,
  outcome:'',drugs:[],devices:[],drugs_confirmed:false,devices_confirmed:false,settled_drugs:[],settled_devices:[],settled_score:0,treatment_tier:'',
  exams:[],pending_exams:[],exam_batch_done:[],exam_returning:false,exam_followthrough:false,surgery_until:0,ward_plan_due_at:0,followup:0,followup_done:false,carried:false,
  spawn:template.now,visit:template.now,first_wrong_tx_forgiven:false,referral:'',harmful:0,extras:0,helpful_extras:0};
 return {...template,department:c.department,difficulty:'hard',phase:'game',next_arrival:0,critical_enabled:false,patients:[p],settings:{...template.settings,hintsEnabled:hints},used_hints:hints,tutorial:false,notices:[],notice_log:[],next_notice_id:0};
}
const known=new Set(cat.drugs.map(d=>d.id));
function plansFor(c){
 const decoys=array(c.decoyDrugIds);
 const rules=deptRules[c.department].filter(r=>r.reviewedForGame&&r.caseId===c.id&&r.diagnosisId===c.correctDiagnosisId);
 const restricted=new Set(rules.flatMap(r=>r.drugIds));
 // Independent expectation over authored game routes; only validated reviewed
 // rules with enough chart-recorded evidence, with the fixture interviewed, but no physical exam.
 const eligible=rules.filter(r=>[2,3].includes(r.line)&&r.drugIds?.length&&r.drugIds.every(d=>known.has(d)&&!decoys.includes(d)&&d!=='no_drug')&&
  new Set(r.trials.filter(t=>t.evidence?.length&&t.evidence.every(ev=>c.formalChart?.[ev.field]?.includes(ev.excerpt))).map(t=>t.drugId)).size>=r.line-1);
 const plans=[];
 const push=(drugs,penalty,tier)=>{
   if(!drugs.length||drugs.some(d=>decoys.includes(d)))return;
   plans.push({drugs,penalty,tier});
 };
 if(!rules.some(r=>r.replaceLegacy)&&array(c.correctDrugIds).every(d=>!restricted.has(d)))push(array(c.correctDrugIds),0,'first_line');
 for(const r of eligible)push(r.drugIds,0,'effective');
 for(const ds of array(c.effectiveRegimens))if(ds.every(d=>!restricted.has(d)))push(ds,0,'effective');
 for(const d of array(c.effectiveDrugIds))if(!restricted.has(d))push([d],0,'effective');
 for(const d of array(c.secondaryDrugIds))if(!restricted.has(d))push([d],10,'secondary');
 return plans;
}
const primaryNoDrug=c=>array(c.correctDrugIds).length===1&&c.correctDrugIds[0]==='no_drug';
const drugLabel=/药物方案/;
const monitorLabel='缺少必需的监护类仪器', otherLabel='缺少必需的其他仪器', riskLabel='处方包含不适用或存在风险';
function coverage(c,plans,drugs,devices){
 const req=array(c.correctDeviceIds);
 const drugMatches=plans.filter(p=>contained(p.drugs,drugs)).sort((a,b)=>a.penalty-b.penalty||b.drugs.length-a.drugs.length);
 const compatible=plans.filter(p=>contained(drugs,p.drugs));
 const missedDev=req.filter(d=>!devices.includes(d)), missingMonitor=missedDev.filter(id=>allDevices.find(x=>x.id===id)?.category==='监护'), missingOther=missedDev.filter(id=>allDevices.find(x=>x.id===id)?.category!=='监护');
 const risk=drugs.some(d=>array(c.decoyDrugIds).includes(d))||devices.some(d=>array(c.decoyDeviceIds).includes(d));
 const complete=drugMatches.length>0&&missedDev.length===0;
 const partial=!risk&&!complete&&compatible.length>0&&contained(devices,req);
 return {drugMatches,compatible,missedDev,missingMonitor,missingOther,risk,complete,partial};
}
function scenario(c,base,options,plans,{name,drugs,devices,hints,deviceFirst=false}){
 const q={id:c.id,department:c.department,name,hints,drugOrder:drugs,deviceOrder:devices,deviceFirst};
 const ex=coverage(c,plans,drugs,devices); q.expected={complete:ex.complete,partial:ex.partial,risk:ex.risk,drugGap:!ex.drugMatches.length,monitorGap:ex.missingMonitor.length>0,otherGap:ex.missingOther.length>0};
 let stage='restore';
 try {
  const before={...base,settings:{...base.settings,hintsEnabled:hints},used_hints:hints};
  restore(before);
  assert(drugs.length&&contained(drugs,options.drug.map(x=>x.id)),'unoffered drugs');
  assert(contained(devices,options.device.map(x=>x.id)),'unoffered devices');
  assert(options.treatment.selectionMode!=='single'||drugs.length===1,'illegal multiple choice in single mode');
  const sequence=devices.length?(deviceFirst?[['device',devices],['drug',drugs]]:[['drug',drugs],['device',devices]]):[['drug',drugs]];
  let state;
  for(const [n,[kind,choices]] of sequence.entries()){
   stage=kind;state=must({kind,i:0,choices});
   assert.equal(state.phase,'game');assert.equal(state.patients[0].status,'active');
   if(n!==sequence.length-1){
    assert.equal(state.stats.correct_treatments,before.stats.correct_treatments,'first side prematurely settled positive');
    assert.equal(state.stats.wrong_treatments,before.stats.wrong_treatments,'first side prematurely settled negative');
    assert.equal(state.patients[0].drugs_confirmed,kind==='drug');
    assert.equal(state.patients[0].devices_confirmed,kind==='device');
   }
  }
  stage='settlement';const p=state.patients[0], msg=state.notice_log.findLast(x=>x.kind==='change'&&x.patient===0&&x.id>before.next_notice_id)?.text;
  assert(msg,'no settled treatment feedback');
  q.actual={outcome:p.outcome,score:p.settled_score,tier:p.treatment_tier,feedback:msg,correction:p.clinical_feedback,harmful:p.harmful,helpfulExtras:p.helpful_extras,extras:p.extras};
  assert.equal(p.drugs_confirmed,false);assert.equal(p.devices_confirmed,false);
  assert.deepEqual(p.drugs,[]);assert.deepEqual(p.devices,[]);
  assert.deepEqual(p.settled_drugs,drugs);assert.deepEqual(p.settled_devices,devices);
  if(ex.complete){
   assert.equal(p.outcome,'improved');
   assert.equal(state.stats.correct_treatments,before.stats.correct_treatments+1);
   assert.equal(state.stats.wrong_treatments,before.stats.wrong_treatments);
   const selected=ex.drugMatches[0], useful=uniq(plans.flatMap(x=>x.drugs)).filter(d=>d!=='no_drug'&&!array(c.decoyDrugIds).includes(d));
   const harmful=drugs.filter(d=>array(c.decoyDrugIds).includes(d)).length+devices.filter(d=>array(c.decoyDeviceIds).includes(d)).length;
   const bonus=drugs.filter(d=>!selected.drugs.includes(d)&&useful.includes(d)).length;
   const extras=drugs.filter(d=>!selected.drugs.includes(d)&&!useful.includes(d)&&!array(c.decoyDrugIds).includes(d)&&d!=='no_drug').length;
   let expected=Math.max(selected.penalty>0?10:20,Math.min(45,45-selected.penalty+Math.min(bonus*2,5))-Math.min(harmful*10,20)-Math.min(extras*3,9));
   assert.equal(p.settled_score,expected,'score changed');
   assert.equal(p.harmful,harmful,'risk accounting changed');
   if(c.treatmentFeedbackKind==='support') {assert.match(msg,/支持|处置/);assert(!msg.includes('病因治疗好转'));}
   else if(primaryNoDrug(c)) {assert.match(msg,/无需|暂不|处置/);assert(!msg.includes('病因治疗好转'));}
   else assert.match(msg,/病因治疗好转/);
   assert(msg.includes(String(expected)+'/45'),'feedback score mismatch');
   if(ex.risk){assert(p.clinical_feedback?.text,'completed risk missing structured correction');assert.match(p.clinical_feedback.text,/风险|不适用/);assert.match(msg,/风险|不适用/);}
   else if(p.extras>0||devices.some(d=>!array(c.correctDeviceIds).includes(d))) {assert(p.clinical_feedback?.text,'extra order missing structured correction');assert.match(p.clinical_feedback.text,/额外|多余|不适用|风险/);}
   else assert(p.clinical_feedback==null,'correct clean order retained correction');

   assert(!drugLabel.test(msg)&&!msg.includes(monitorLabel)&&!msg.includes(otherLabel),'complete route received missing feedback');
   if(ex.risk&&!/风险|不适用/.test(msg)){
    report.observations.completeRiskNotExplicitlyWarned.push({id:c.id,name,hints,drugOrder:drugs,score:expected,feedback:msg});
   }
  }else{
   assert.equal(p.outcome,ex.partial?'partial':'worsened');
   assert.equal(state.stats.correct_treatments,before.stats.correct_treatments);
   assert.equal(state.stats.wrong_treatments,before.stats.wrong_treatments+(ex.partial?0:1));
   assert.equal(p.settled_score,0);
   assert(p.clinical_feedback?.text,'missing structured correction');
   assert.equal(p.clinical_feedback.kind,'treatment');
   const shown=hints&&p.clinical_feedback.hint_text?p.clinical_feedback.hint_text:p.clinical_feedback.text;
   assert(shown.includes(drugLabel.test(msg)?'药物方案':ex.risk?'风险':msg.includes(monitorLabel)?monitorLabel:otherLabel),'correction differs from latest notice');
   if(ex.partial)assert.equal(state.coins,before.coins,'partial charged coins');
   if(ex.risk){
    assert(msg.includes(riskLabel),'missing risk warning');
    assert(!drugLabel.test(msg)&&!msg.includes(monitorLabel)&&!msg.includes(otherLabel),'risk warning not prioritized');
   }else{
    assert.equal(drugLabel.test(msg),!ex.drugMatches.length,'drug gap feedback mismatch');
    assert.equal(msg.includes(monitorLabel),!!ex.missingMonitor.length,'monitor gap feedback mismatch');
    assert.equal(msg.includes(otherLabel),!!ex.missingOther.length,'other-device gap feedback mismatch');
    if(!ex.drugMatches.length)assert(msg.includes(ex.compatible.length?'药物方案不完整':'重新配伍'),'compatible vs incompatible feedback wrong');
   }
   // Names must be absent if hints disabled, and if hints are on no unrelated
   // or already selected items may appear as missing.
   const drugNames=Object.fromEntries(options.drug.map(d=>[d.id,d.displayName])), devNames=Object.fromEntries(options.device.map(d=>[d.id,d.displayName]));
   const validIds=uniq(plans.flatMap(p=>p.drugs));
   if(!hints||ex.risk){
    for(const id of validIds){const n=drugNames[id];if(n)assert(!msg.includes(n),'unexpected drug answer name '+n);}
    for(const id of array(c.correctDeviceIds)){const n=devNames[id];if(n)assert(!msg.includes(n),'unexpected device answer name '+n);}
   }else{
    const hintPrefix='当前可补齐的游戏方案缺项：';
    if(!ex.drugMatches.length&&ex.compatible.length){
     const possible=ex.compatible.map(p=>p.drugs.filter(d=>!drugs.includes(d)).map(d=>drugNames[d]).filter(Boolean).join('、'));
     assert(possible.some(ns=>ns&&msg.includes('（'+hintPrefix+ns+'）')),'no one-regimen missing-drug name hint');
     const missingHint=msg.split(hintPrefix)[1]?.split('；')[0]?.replace(/[。]$/,'').replace(/）$/,'');
     assert(possible.includes(missingHint),'hint unioned or contains extra drug names');
    }else assert(!msg.includes(hintPrefix),'unexpected additions suggested');
    for(const group of [ex.missingMonitor,ex.missingOther])if(group.length){
      const names=group.map(d=>devNames[d]).filter(Boolean);
      assert(msg.includes('（'+names.join('、')+'）'),'exact missing-device names absent');
    }
    for(const d of devices)if(array(c.correctDeviceIds).includes(d)&&devNames[d])assert(!msg.includes(devNames[d]),'selected required device named missing');
   }
  }
  q.pass=true;
 }catch(err){q.pass=false;q.stage=stage;q.error=err.message;report.failures.push(q)}
 add(report.counts,'total');add(report.counts,q.pass?'pass':'fail');add(report.counts,name+(hints?':on':':off'));report.results.push(q);
 return q;
}
function searchPureGap(plans,options){
 // Look for a legal, nonempty strict subset of a valid combination which
 // isn't itself any alternate full route; no empty selection can be confirmed.
 const single=options.treatment.selectionMode==='single';
 for(const plan of plans)for(let n=plan.drugs.length-1;n>0;n--){
  if(single&&n!==1)continue;
  const choose=(arr,k,from=0,sofar=[])=>{
    if(!k)return !plans.some(p=>contained(p.drugs,sofar))&&contained(sofar,options.drug.map(x=>x.id))?sofar:null;
    for(let i=from;i<=arr.length-k;i++){const result=choose(arr,k-1,i+1,[...sofar,arr[i]]);if(result)return result;}
    return null;
  };
  const gap=choose(plan.drugs,n);
  if(gap)return gap;
 }
 return null;
}
for(const [num,{c,index}] of ordinary.entries()){
 const recordsBefore=report.results.length;
 try{
  restore(fixture(c,index));const state=must({kind:'diagnosis',i:0,choices:[c.correctDiagnosisId]});
  assert.equal(state.patients[0].correct,true);const base=JSON.parse(lastSave),options=state.options[0];
  assert(options.treatment.hasDrugRoute&&options.treatment.canOrderDrug,'ordinary route unavailable');
  const plans=plansFor(c);
  assert(plans.length,'no expected valid plan');
  const legal=p=>contained(p.drugs,options.drug.map(x=>x.id))&&(options.treatment.selectionMode!=='single'||p.drugs.length===1);
  const legalPlans=plans.filter(legal), unofferedPlans=plans.filter(p=>!legal(p));
  for(const plan of unofferedPlans)report.observations.unavailableAlternate.push({id:c.id,plan});
  assert(legalPlans.length,'no legal full route');assert.equal(unofferedPlans.length,0,'authored alternate cannot be submitted');
  const primary=legalPlans[0].drugs, req=array(c.correctDeviceIds);
  assert(contained(req,options.device.map(x=>x.id)),'authored required device not offered');
  const deviceAlt=options.device.find(x=>!req.includes(x.id)&&!array(c.decoyDeviceIds).includes(x.id))?.id;
  const authoredDecoys=array(c.decoyDrugIds), validDrugIds=new Set(plans.flatMap(x=>x.drugs));
  const wrongDrug=options.drug.find(x=>!validDrugIds.has(x.id)&&!authoredDecoys.includes(x.id)&&x.id!=='no_drug')?.id;
  const permittedRisk=options.drug.find(x=>authoredDecoys.includes(x.id)&&!validDrugIds.has(x.id))?.id;
  const pureGap=searchPureGap(legalPlans,options);
  if(!pureGap)report.observations.pureDrugOmissionUnavailable.push(c.id);
  const drugGap=pureGap|| (wrongDrug?[wrongDrug]:null);
  if(!drugGap)report.observations.noIncompatibleNondecoy.push(c.id);
  const variants=[{name:'complete',drugs:primary,devices:req}];
  if(drugGap)variants.push({name:pureGap?'drug_gap_pure':'drug_gap_substitute',drugs:drugGap,devices:req});
  if(wrongDrug&&pureGap)variants.push({name:'incompatible_drug',drugs:[wrongDrug],devices:req});
  if(req.length){
   if(req.length===1)report.observations.deviceOmissionRequiresSubstitute.push(c.id);
   const deviceGaps=[];
   for(const category of ['monitor','other']){
    const id=req.find(d=>(allDevices.find(x=>x.id===d)?.category==='监护')===(category==='monitor'));
    if(!id)continue;
    const devices=req.filter(d=>d!==id);
    if(!devices.length&&deviceAlt)devices.push(deviceAlt);
    if(devices.length)deviceGaps.push({name:category,devices,pure:contained(devices,req)});
   }
   // With both types present, additionally omit the entire device side using
   // one legal unrelated substitute. This tests the grouped feedback.
   if(deviceGaps.length>1&&deviceAlt)deviceGaps.push({name:'all',devices:[deviceAlt],pure:false});
   for(const gap of deviceGaps){
    variants.push({name:'device_gap_'+gap.name+(gap.pure?'_pure':'_substitute'),drugs:primary,devices:gap.devices,deviceFirst:true});
    if(drugGap)variants.push({name:'both_gap_'+gap.name,drugs:drugGap,devices:gap.devices,deviceFirst:true});
   }
   for(const id of req)if(['bp_monitor','pulse_oximeter'].includes(id)&&allDevices.find(x=>x.id===id).category!=='监护')report.observations.monitorCategoryCatalogMismatch.push({id:c.id,device:id,category:allDevices.find(x=>x.id===id).category});
  }
  if(permittedRisk){
   variants.push({name:'risk_only',drugs:[permittedRisk],devices:req});
   if(options.treatment.selectionMode!=='single')variants.push({name:'complete_plus_risk',drugs:[...primary,permittedRisk],devices:req});
  }else if(authoredDecoys.length)report.observations.riskNotOffered.push({id:c.id,decoys:authoredDecoys});
  const unique=new Set([key(primary)]);
  for(const alt of legalPlans){
   if(unique.has(key(alt.drugs)))continue;unique.add(key(alt.drugs));
   variants.push({name:'alternate_complete_'+alt.tier,drugs:alt.drugs,devices:req});
  }
  for(const variant of variants)for(const hints of [false,true])scenario(c,base,options,plans,{...variant,hints});
  report.perCase.push({id:c.id,department:c.department,primary,plans:plans.length,uniqueLegalPlans:unique.size,requiredDevices:req,selection:options.treatment.selectionMode,pureDrugGap:!!pureGap,tests:report.results.length-recordsBefore});
 }catch(err){report.failures.push({id:c.id,department:c.department,name:'fixture',error:err.message});console.error(c.id+':'+err.message)}
 if((num+1)%50===0){console.log(JSON.stringify({cases:num+1,counts:report.counts.total,failures:report.failures.length}));if(reportPath)fs.writeFileSync(reportPath,JSON.stringify(report));}
}
report.summary={testedCases:report.perCase.length,testedOrdinaryRoutes:ordinary.length,perDepartment:Object.fromEntries(cat.departments.map(d=>[d.id,report.perCase.filter(c=>c.department===d.id).length])),failures:report.failures.length,observations:Object.fromEntries(Object.entries(report.observations).map(([k,v])=>[k,{records:v.length,uniqueCases:new Set(v.map(x=>typeof x==='string'?x:x.id)).size}]))};
if(reportPath)fs.writeFileSync(reportPath,JSON.stringify(report,null,2)+'\n');
console.log(JSON.stringify(report.summary)); console.log(JSON.stringify(report.counts));console.log('failure examples: '+JSON.stringify(report.failures.slice(0,4)));
const allowedObservations=new Set(['pureDrugOmissionUnavailable','deviceOmissionRequiresSubstitute']);
const unexpectedObservations=Object.entries(report.observations).filter(([name,items])=>items.length&&!allowedObservations.has(name));
if(report.failures.length||unexpectedObservations.length)process.exitCode=1;
