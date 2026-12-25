// All active cases must persist the latest corrective message, including when
// outcome is empty. Isolated in-memory fixtures, never real player saves.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {gunzipSync} = require('node:zlib');
const root=path.resolve(__dirname,'..');
const packed=fs.readFileSync(path.join(root,'engine.js'),'utf8').match(/\bconst data\s*=\s*"([A-Za-z0-9+/=]+)"/);
assert(packed);
let engine,response,save,seed=0x66656564;
const read=(p,n)=>Buffer.from(engine.memory.buffer,p,n).toString('utf8');
engine=new WebAssembly.Instance(new WebAssembly.Module(gunzipSync(Buffer.from(packed[1],'base64'))),{browser:{
    random_bytes(p,n){const bytes=new Uint8Array(engine.memory.buffer,p,n); for(let i=0;i<n;i++){seed^=seed<<13; seed^=seed>>>17; seed^=seed<<5; bytes[i]=seed&255;}},
    reply(p,n){response=JSON.parse(read(p,n));},persist(p,n){save=read(p,n);return true;}
}}).exports;
function input(value){const bytes=Buffer.from(JSON.stringify(value)),p=engine.input(bytes.length);new Uint8Array(engine.memory.buffer,p,bytes.length).set(bytes);response=null;}
function act(kind,choices=[],more={}){input({kind,i:0,choices,...more});engine.action();assert(response&&!response.error,response?.error);return response;}
function restore(value){input(value);assert(engine.restore(),response?.error);}
const view=act('view'), cases=view.cases;
assert.equal(cases.length,1082);
const rules=Object.fromEntries(view.departments.map(d=>[d.id,JSON.parse(fs.readFileSync(path.join(root,'database',d.id,'drugs.json'),'utf8')).rules||[]]));
const templates={};
function fresh(c,hints){
    if(!templates[c.department]){
        act('start',[],{mode:'endless',difficulty:'hard',level:1,department:c.department});
        templates[c.department]=JSON.parse(save);
    }
    const base=templates[c.department], src=base.patients.find(p=>p.status==='active');
    assert(src,c.id);
    const fixture={...src,case:cases.indexOf(c),variant:0,name:'反馈回归测试',slot:'wd-01',status:'active',critical:false,unstable:false,stabilized:false,countdown:0,
        progression:1e6,deterioration:1e6,diagnosis:c.correctDiagnosisId,correct:true,physical:true,interviewed:true,needs_admission:true,admitted:true,outcome:'',
        drugs:[],devices:[],drugs_confirmed:false,devices_confirmed:false,settled_drugs:[],settled_devices:[],settled_score:0,treatment_tier:'',exams:[],pending_exams:[],exam_batch_done:[],
        exam_returning:false,exam_followthrough:false,surgery_until:0,ward_plan_due_at:0,ward_plan_result:null,ward_order_penalty:0,referral:'',followup:0,followup_done:false,carried:false,
        spawn:base.now,visit:base.now,clinical_feedback:null};
    restore({...base,next_arrival:0,critical_enabled:false,notices:[],notice_log:[],next_notice_id:0,patients:[fixture],settings:{...base.settings,hintsEnabled:hints},used_hints:hints,tutorial:false});
    // A real diagnosis action returns the current options without copying the entire catalog.
    return act('diagnosis',[c.correctDiagnosisId]).options[0];
}
let tested=0;
const counts={treatment:0,referral:0,ward:0};
for(const c of cases)for(const hints of [false,true]){
    const o=fresh(c,hints), required=c.correctDeviceIds||[];
    let result, kind;
    if(o.treatment.hasDrugRoute&&!c.wardPlan){
        // Select one offered item that is not part of any authored valid
        // regimen and not a named decoy. That guarantees an incomplete or
        // incompatible regimen, not an intentional risk-warning path.
        const valid=new Set([...(c.correctDrugIds||[]),...(c.effectiveDrugIds||[]),...(c.secondaryDrugIds||[]),
            ...(c.effectiveRegimens||[]).flat(),...rules[c.department].filter(r=>r.reviewedForGame&&r.caseId===c.id).flatMap(r=>r.drugIds)]);
        const wrong=o.drug.find(x=>x.id!=='no_drug'&&!valid.has(x.id)&&!(c.decoyDrugIds||[]).includes(x.id));
        assert(wrong,c.id+' missing a distinct incompatible option');
        result=act('drug',[wrong.id]);
        if(required.length)result=act('device',required);
        kind='treatment';
    }else if(required.length){
        const wrong=o.device.find(x=>!required.includes(x.id));
        assert(wrong,c.id+' missing device distractor');
        result=act('device',[wrong.id]);kind=c.wardPlan?'ward':'treatment';
    }else{
        const wrong=c.carePlan?.find(x=>x.correct!==true);
        assert(wrong,c.id+' missing wrong referral fixture');
        result=act('care',[wrong.id]);kind='referral';
        assert.equal(result.patients[0].status,'referring',c.id+' referral did not leave bed');
        assert(!result.patients[0].clinical_feedback,c.id+' referral reported correction prematurely');
        for(let i=0;i<4&&result.patients[0].status==='referring';i++)result=act('standby',[],{minutes:15});
        assert.equal(result.patients[0].status,'active',c.id+' referral did not return');
    }
    const patient=result.patients[0], feedback=patient.clinical_feedback;
    assert(feedback?.text,c.id+' latest correction absent from patient');
    assert.equal(feedback.kind,kind,c.id+' wrong correction kind');
    const latest=result.notice_log.findLast(n=>n.patient===0&&n.kind==='change');
    assert(latest,c.id+' latest corrective notification missing');
    assert.equal(latest.text,hints&&feedback.hint_text?feedback.hint_text:feedback.text,c.id+' correction is stale or inconsistent');
    assert.notEqual(patient.outcome,'improved',c.id+' incorrect order settled');
    const names=[...view.drugs,...view.devices].filter(d=>[...(c.correctDrugIds||[]),...required].includes(d.id)).map(d=>d.displayName).filter(Boolean);
    for(const name of names)assert(!feedback.text.includes(name),c.id+' generic feedback revealed answer');
    tested++;counts[kind]++;
}
assert.equal(tested,2164);
console.log('Structured feedback coverage: '+tested+'/'+tested+' actions, 1082 cases, hints off/on '+JSON.stringify(counts));
