// Deterministically select the scheduled-followup branch for the exact oncology
// case seen in live play. All visits, orders, receipts and ledgers are from
// actual WASM, not manufactured followup records.
'use strict';
const assert=require('node:assert/strict');
const {createWasmHarness}=require('../support/wasm.cjs');
const fs=require('node:fs');
const e=createWasmHarness({seed:20261227,bundle:process.argv[2]});
const cases=e.view().cases;
const start=e.act({kind:'start',department:'oncology',mode:'endless',difficulty:'hard',level:1});
const g=JSON.parse(e.saved), idx=cases.findIndex(c=>c.id==='ext_oncology_breast_inflam');
const c=cases[idx], template=g.patients.find(p=>p.status==='active');
assert(c && template);
const patient={...template,case:idx,name:'刘文静',variant:0,slot:'op-01',status:'active',
    critical:false,unstable:false,stabilized:false,countdown:0,progression:1e6,deterioration:1e6,
    complexity:c.initialComplexity,severity:2,needs_admission:false,spawn:480,visit:480,
    prior_exams:[],exams:[],physical:false,diagnosis:'',correct:null,drugs:[],devices:[],outcome:'',
    drugs_confirmed:false,devices_confirmed:false,clinical_feedback:null};
e.restore({...g,now:480,end:1020,next_arrival:1025,patients:[patient],notices:[],notice_log:[],next_notice_id:0});
const traces=[];
function act(action) {
    const v=e.act(action);
    const saved=JSON.parse(e.saved);
    traces.push({action,now:v.now,stats:v.stats,score:v.score,rating:v.rating,coins:v.coins,
        patients:v.patients.map(p=>({name:p.name,case:p.case,prior_exams:p.prior_exams,diag_rewarded:p.diag_rewarded,
            first_wrong_tx_forgiven:p.first_wrong_tx_forgiven,prior_success:p.prior_success,status:p.status,
            visit:p.visit,spawn:p.spawn,returns:p.returns,followup:p.followup,followup_done:p.followup_done,
            report:p.report,settled_score:p.settled_score})),doctor:saved.doctor,notices:v.notice_log,view:v,save:saved});
    return v;
}
const wait={kind:'standby_until_event'};
let v=e.view();
const visits=[0],seedChecks=[];
for(let visitNumber=0;visitNumber<=3;visitNumber++) {
    const i=visits[visitNumber];
    // A legitimate per-visit physical examination creates a real ledger row.
    // Prior-success/diagnosis credit suppress repeated treatment rewards.
    v=act({kind:'physical',i});
    v=act({kind:'diagnosis',i,choices:[c.correctDiagnosisId]});
    assert.equal(v.patients[i].correct,true);
    v=act({kind:'care',i,choices:[c.carePlan.find(x=>x.correct).id]});
    assert.equal(v.patients[i].status,'referring');
    const due=v.patients[i].pending_referral.due_at;
    for(let attempts=0;v.patients[i].status==="referring"&&attempts<10;attempts++) v=act(wait);
    assert.equal(v.now,due);
    assert.equal(v.patients[i].outcome,'improved');
    v=act({kind:'discharge',i});
    assert.equal(v.patients[i].status,'discharged');
    assert(v.patients[i].report.totalScore >= 0);
    if (visitNumber===3) break;
    // Force only the existing random scheduling choice; no new patient/name,
    // outcome, prior treatment credit, score, coins or reward is fabricated.
    const saved=JSON.parse(e.saved), p=saved.patients[i];
    p.followup=v.now+5;
    p.monitor.active=false;
    const recentCount=saved.recent_cases.filter(x=>x===idx).length;
    const priorCount=saved.patients.length;
    e.restore(saved);v=e.view();
    for(let attempts=0;!v.patients[i].followup_done&&attempts<10;attempts++) v=act(wait);
    // Hard standby can generate an independent new arrival. Identify the
    // actual recurrence by its native notice and template, not array length.
    const followup=v.notice_log.find(n=>n.kind==='followup'&&n.patient>=priorCount
        && v.patients[n.patient].case===idx&&n.at===p.followup);
    assert(followup,'scheduled followup');
    const nextIndex=followup.patient;
    visits.push(nextIndex);
    assert.equal(v.patients[nextIndex].case,idx);
    assert.equal(v.patients[nextIndex].visit,p.followup);
    assert.equal(v.patients[nextIndex].spawn,p.followup);
    assert.equal(v.patients[i].followup_done,true);
    assert.equal(v.patients[nextIndex].prior_success,true);
    assert.equal(v.patients[nextIndex].diag_rewarded,p.diag_rewarded);
    assert.equal(JSON.parse(e.saved).recent_cases.filter(x=>x===idx).length,recentCount);
    const original=JSON.parse(e.saved);
    // Option shuffle historically included the patient's name bytes. The
    // display-only correction must not move any choice in the real list.
    const oldNameSave=structuredClone(original);
    oldNameSave.patients[nextIndex].name='刘文静'+'（复诊）'.repeat(visitNumber+1);
    e.restore(oldNameSave);
    const oldOptions=e.view().options[nextIndex];
    e.restore(original);v=e.view();
    seedChecks.push({visitNumber:visitNumber+1,canonical:v.options[nextIndex],oldOptions});
}
if(process.argv[3])fs.writeFileSync(process.argv[3],JSON.stringify(traces,null,2));
const names=visits.map(i=>v.patients[i].name);
assert.deepEqual(names,['刘文静','刘文静（复诊）','刘文静（复诊）·第2次','刘文静（复诊）·第3次'],'first, second and third scheduled visits have one marker and distinct identities');
assert.equal(new Set(names).size,4);
for(const check of seedChecks)assert.deepEqual(check.canonical,check.oldOptions,'actual option order must survive display-only rename, followup '+check.visitNumber);
const ledger=v.doctor.entries;
for(const [i,name] of names.entries()) {
    const nextVisit=v.patients[visits[i+1]]?.visit??Infinity;
    const own=ledger.filter(e=>e.patient===name);
    assert(own.length>0,'per-visit settlement entries: '+name);
    assert(own.every(e=>e.at>=v.patients[visits[i]].visit&&e.at<nextVisit),'review will not mix other-visit ledger entries: '+name);
}
console.log('Actual WASM: first and 3 scheduled followups have distinct ledger identities, correct recurrence notice/time and inherited credit.');
