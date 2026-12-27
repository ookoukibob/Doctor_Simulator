// C2 pre-refactor characterization: deterministic actual shipped WASM, no real
// player data. Source fixtures select authored game cases and valid actions;
// complete raw reply/persisted save/RNG digests include C1 missingCodes unchanged.
'use strict';
const fs=require('node:fs');
const assert=require('node:assert/strict');
const {createHash}=require('node:crypto');
const {loadWasmBundle,createWasmHarness,seededRandom,SAVE_KEY}=require('../support/wasm.cjs');
const bundle=process.argv.find(x=>x.startsWith('--bundle='))?.slice(9),out=process.argv.find(x=>x.startsWith('--out='))?.slice(6);
const artifact=loadWasmBundle(bundle),trace=[];
const hash=b=>createHash('sha256').update(b).digest('hex');
function boot(label,seed=0x1234abcd){
    const storage=new Map(),fill=seededRandom(seed),rng=[];
    const h=createWasmHarness({artifact,storage,randomBytes(bytes){fill(bytes);rng.push([bytes.length,hash(bytes)]);}});
    const record=action=>trace.push({label,action,reply:hash(h.rawReply),save:h.saved===null?null:hash(h.saved),writes:h.writes,rng:rng.splice(0)});
    function act(action,allowError=false){
        const r=h.submit(action);record(action);if(!allowError)assert(!r.error,r.error);
        return r;
    }
    const cat=act({kind:'view'}),cases=cat.cases;
    function restore(g){
        const data=JSON.stringify(g);storage.set(SAVE_KEY,data);
        h.restore(g);record(['restore',hash(data)]);
        return act({kind:'view'});
    }
    function fixture(id,props={},game={}){
        const c=cases.find(c=>c.id===id);assert(c,id);
        const opening=act({kind:'start',mode:'endless',department:c.department,difficulty:'hard',level:1});
        const g=JSON.parse(h.saved),p={...g.patients.find(p=>p.status==='active'),case:cases.indexOf(c),name:'fixture',variant:0,slot:'op-01',status:'active',spawn:480,visit:480,critical:false,countdown:0,stabilized:false,unstable:false,progression:1e6,deterioration:1e6,diagnosis:'',correct:null,pending_exams:[],pending_referral:null,exam_returning:false,referral_returning:false,surgery_until:0,surgery_preparing:false,surgery_prep_until:0,surgery_id:'',ward_plan_due_at:0,...props};
        return {c,s:restore({...g,next_arrival:0,critical_enabled:true,patients:[p],...game})};
    }
    const cmd=(kind,choices=[],i=0,allowError=false)=>act({kind,i,choices},allowError);
    const wait=()=>act({kind:'standby_until_event'});
    return {fixture,cmd,act,wait,restore,cases,get save(){return JSON.parse(h.saved)}};
}
for(const [correct,choices] of [[true,['no_drug']],[true,['loperamide']],[true,['no_drug','loperamide']],[false,['no_drug']],[false,['no_drug','loperamide']]]){
    const e=boot('disposition/'+correct+'/'+choices.join(',')),{c,s}=e.fixture('onc_rectal_01');
    const dx=correct?c.correctDiagnosisId:s.options[0].diagnosis.find(d=>d.id!==c.correctDiagnosisId).id;
    const before=e.cmd('diagnosis',[dx]);let r=e.cmd('drug',choices);
    if (choices.includes('no_drug')){
        const expected=correct?(choices.length===1?45:35):(choices.length===1?30:20);
        assert.equal(r.patients[0].settled_score,expected);
        assert.equal(r.stats.correct_treatments,correct?1:0);
        const ledger=r.doctor.entries.slice(before.doctor.entries.length);
        assert(!ledger.some(x=>x.reason==='有效用药'),'matched disposition is not effective medication');
        assert(e.cmd('drug',choices,0,true).error);
        r=e.cmd('discharge');assert.equal(r.patients[0].report.receipt.scoreAfter,r.score);
        e.restore(e.save);
    }else{
        assert.equal(r.patients[0].settled_score,0);
        assert.equal(r.stats.correct_treatments,0);
    }
}
for(const order of ['drug','device','partial','wrong']){
    const e=boot('joint/'+order),{c,s}=e.fixture(order==='partial'?'psy_delirium_01':'psy_anxiety_01',{}, {difficulty:order==='wrong'?'normal':'hard'});
    e.cmd('physical');e.cmd('diagnosis',[c.correctDiagnosisId]);
    if(order==='partial') {
        e.cmd('drug',[c.correctDrugIds[0]]);
        let r=e.cmd('device',c.correctDeviceIds);
        assert.notEqual(r.patients[0].outcome,'improved');
        e.cmd('drug',c.correctDrugIds);r=e.cmd('device',c.correctDeviceIds);
        assert.equal(r.patients[0].settled_score,45);
    } else if(order==='wrong'){
        const bad=c.decoyDrugIds[0];assert(bad);
        e.cmd('drug',[bad]);let r=e.cmd('device',c.correctDeviceIds);
        assert.equal(r.stats.wrong_treatments,1);
        e.cmd('drug',c.correctDrugIds);r=e.cmd('device',c.correctDeviceIds);
        assert.equal(r.patients[0].settled_score,45);
    } else {
        e.cmd(order,order==='drug'?c.correctDrugIds:c.correctDeviceIds);
        const last=order==='drug'?'device':'drug';
        const r=e.cmd(last,last==='drug'?c.correctDrugIds:c.correctDeviceIds);
        assert.equal(r.patients[0].settled_score,45);
    }
    const after=e.cmd('discharge');assert.equal(after.patients[0].report.receipt.scoreAfter,after.score);e.restore(e.save);
}
{
    const e=boot('ordinary-consult');
    const c=e.cases.find(c=>!c.wardPlan&&c.diagnosisOptions.find(d=>d.id===c.correctDiagnosisId)?.primaryDept!==c.department);
    assert(c);e.fixture(c.id);
    e.cmd('diagnosis',[c.correctDiagnosisId]);
    const target=c.diagnosisOptions.find(d=>d.id===c.correctDiagnosisId).primaryDept;
    const r=e.cmd('consult',[target]);assert.equal(r.stats.consults,1);assert(r.patients[0].consulted);
    assert(e.cmd('consult',[target],0,true).error);
}
{
    const e=boot('ward-sequence');
    const c=e.cases.find(c=>c.wardPlan&&c.correctDeviceIds.length&&c.wardPlan.requiredExamIds?.length);
    assert(c);
    e.fixture(c.id,{slot:'wd-01',admitted:true});
    e.cmd('diagnosis',[c.correctDiagnosisId]);e.cmd('device',c.correctDeviceIds);
    if(c.wardConsultDeptIds?.length)e.cmd('consult',[c.wardConsultDeptIds[0]]);
    e.cmd('exam',c.wardPlan.requiredExamIds);
    let r;for(let i=0;i<10;i++){r=e.wait();if(r.patients[0].status==='active')break;}
    assert.equal(r.patients[0].status,'active');
    const meds=c.wardPlan.options.filter(x=>x.group==='drug'&&x.points>0).sort((a,b)=>b.points-a.points)[0];
    const orders=[...(meds?[meds.id]:[]),...(c.wardPlan.combination?["nicardipine_iv"]:[]),...c.wardPlan.options.filter(x=>x.group==='care'&&x.points>0).map(x=>x.id)];
    r=e.cmd('ward_plan',orders);assert(r.patients[0].ward_plan_due_at>0);
    for(let i=0;i<10&&r.patients[0].ward_plan_due_at>0;i++)r=e.wait();
    assert.equal(r.patients[0].settled_score,45);
    r=e.cmd('discharge');assert.equal(r.patients[0].report.receipt.scoreAfter,r.score);
}
{
    const e=boot('correct-surgery');
    const c=e.cases.find(c=>c.surgeryPlan?.correctId);assert(c);
    e.fixture(c.id,{slot:'wd-01',admitted:true});
    let r=e.cmd('surgery',[c.surgeryPlan.correctId]);assert(r.patients[0].surgery_until>0);
    for(let i=0;i<10&&r.patients[0].surgery_until>0;i++)r=e.wait();
    assert.equal(r.stats.successful_surgeries,1);
    r=e.cmd('discharge');assert.equal(r.patients[0].report.receipt.scoreAfter,r.score);
}
{
    const e=boot('reviewed-referral');
    const c=e.cases.find(c=>c.department!=='psychiatry'&&c.carePlan?.some(o=>o.correct)&&c.correctDeviceIds.length>0&&!c.wardPlan);assert(c);
    e.fixture(c.id);e.cmd('diagnosis',[c.correctDiagnosisId]);e.cmd('device',c.correctDeviceIds);
    const v=e.cmd('care',[c.carePlan.find(o=>o.correct).id]);assert.equal(v.patients[0].status,'referring');
    const r=e.wait();assert.equal(r.patients[0].status,'active');assert.equal(r.patients[0].settled_score,45);
    e.cmd('discharge');
}
if(out)fs.writeFileSync(out,JSON.stringify(trace,null,2)+'\n');
console.log('PASS',trace.length,'complete clinical reply/save/RNG traces',new Set(trace.map(x=>x.label)).size,'scenarios');
