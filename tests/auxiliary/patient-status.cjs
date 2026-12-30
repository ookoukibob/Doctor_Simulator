// Exercise the same bridge view model used by the bedside card and patient drawer.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const {readDepartmentJson} = require('../support/wasm.cjs');
const root = path.join(__dirname, '../..');
const c = readDepartmentJson('psychiatry','cases.json')
    .find(row => row.id === 'exp_psy_old_carpenter');
const bridge = vm.createContext({
    document:{addEventListener(){}, getElementById(){return null;}},
    window:{__TAURI__:{core:{invoke:()=>new Promise(()=>{})}}},
    getSurgeryById:()=>null
});
vm.runInContext(fs.readFileSync(path.join(root,'web/ui/i18n.js'),'utf8'),bridge);
vm.runInContext(fs.readFileSync(path.join(root,'web/state/view-state.js'),'utf8'),bridge);
const base={case:0,status:'active',surgery_until:0,ward_plan_due_at:0,variant:0,diagnosis:'',correct:null,outcome:''};
const diagnosed={diagnosis:c.correctDiagnosisId,correct:true};
const treated={...diagnosed,outcome:'improved'};
let checked=0;
function expect(title, changes, options, expected) {
    const patient = {...base,...changes};
    bridge.view={cases:[c],options:[options]};
    vm.runInContext('snapshot=view',bridge);
    assert.equal(bridge.patientView(patient,0).label, expected, title);
    checked++;
}
expect('observed case before diagnosis', {}, {}, c.chiefComplaint.slice(0,14)+'…');
expect('diagnosis, no hidden solution text',diagnosed,{},'已确认诊断 · 待处置');
expect('incorrect diagnosis must not be called confirmed',{diagnosis:'other',correct:false},{},'诊断待复核');
expect('still needs authored reassessment',treated,{reassessment:{missing:[],choices:[]}},'首轮处置完成 · 待留观复评');
expect('screenshot after completion',{...treated,reassessment_result:{points:10}},{reassessment:{missing:[]}},'已完成首轮处置');
expect('a zero-point submission is still finished',{...treated,reassessment_result:{points:0}},{reassessment:{}},'已完成首轮处置');
expect('psychiatry fallback is not pending',treated,{reassessment:{fallback:true}},'已完成首轮处置');
expect('visible surgery indication, not its answer',treated,{surgery:[{hint:true}]},'首轮处置完成 · 待评估手术');
expect('no hidden surgical indication',treated,{surgery:[{hint:false}]},'已完成首轮处置');
expect('completed surgery alone',{...diagnosed,surgery_done:true},{},'手术已完成');
expect('active procedure takes precedence',{...treated,surgery_until:600},{},'手术中');
expect('ward plan is not ordinary completed treatment',treated,{wardPlan:{complete:false}},'留观处置待完成');
expect('ward plan in progress',{...diagnosed,ward_plan_due_at:600},{wardPlan:{complete:false,until:600}},'留观处置中');
expect('ward plan finished',treated,{wardPlan:{complete:true}},'已完成留观处置');
expect('new order is not settled',{...diagnosed,drugs_confirmed:true},{},'医嘱待补齐');
expect('a later wrong surgery must not look settled',{...treated,unstable:true,wrong_surgeries:1},{},'术后病情不稳 · 待重新处置');
expect('incomplete treatment',{...diagnosed,outcome:'partial'},{},'处置未完成');
expect('worsened treatment',{...diagnosed,outcome:'worsened'},{},'病情加重 · 待重新处置');
expect('diagnosed patient away for tests',{...treated,status:'examining'},{},'检查中');
expect('returning from tests',{...treated,status:'waiting',exam_returning:true},{},'检查已完成 · 等待回床');
expect('referral away',{...diagnosed,status:'referring',pending_referral:{id:'assessment',due_at:600}},{},'转介中');
expect('returning from referral',{...treated,status:'waiting',referral_returning:true},{},'转介已完成 · 等待回床');
expect('already discharged overrides pending clinical flags',{...treated,status:'discharged',ward_plan_due_at:600},{},'已出院');
expect('terminal outcome',{...treated,status:'deceased'},{},'已死亡');
expect('transferred to a different service',{...treated,status:'transferred_out'},{},'已转科');
expect('left before visit',{status:'left'},{},'已离院');
expect('variant marker retained',{...treated,variant:1},{},'已完成首轮处置（变体）');
for (const [preparing, label, phase] of [[true,'术前准备','preparing'],[false,'手术中','operating']]) {
    const patient = {...base,surgery_id:'procedure',surgery_until:635,surgery_prep_until:preparing ? 600 : 0,surgery_preparing:preparing};
    bridge.view={now:592,cases:[c],options:[{}]};
    vm.runInContext('snapshot=view',bridge);
    const model=bridge.patientView(patient,0);
    assert.equal(model.label,label,'authoritative surgery phase');
    assert.equal(model.inSurgery,true);
    assert.equal(model.surgeryState.phase,phase);
    assert.equal(model.surgeryState.completeAt,preparing ? 600 : 635);
    assert.equal(model.surgeryState.remainingMinutes,preparing ? 8 : 43);
    checked++;
}
expect('monitored return with a previous success is not fresh intake',
    {...diagnosed,returns:1,outcome:'relapsed',first_treatment_credit:{score:45}}, {}, '病情再次不稳 · 待重新处置');
expect('successful repeat treatment is not a new first treatment',
    {...treated,first_treatment_credit:{score:45}}, {}, '已完成补救处置');
console.log('Patient status labels: '+checked+' fixtures passed (including return, rescue and both surgery phases).');

// Unreviewed template prose must not give a closed-hints player the answer
// incidentally. The original record and the diagnosis menu stay intact.
const legacyName='HER2阳性乳腺癌';
const template={
    id:'add_test_legacy_template',
    patientStatement:'「我担心是'+legacyName+'，希望先把危险情况排除。」',
    title:legacyName, initialLabel:legacyName, labelProgression:[legacyName],
    chiefComplaint:legacyName+'相关不适', medicalRecord:'疑似'+legacyName,
    physicalExam:legacyName+'相关体征', interview:{text:legacyName+'相关症状'},
    formalChart:{presentIllness:legacyName+'相关病史'},
    exams:[{id:'legacy_exam',result:legacyName+'相关表现'}],
    carePlan:[{id:'legacy_care',label:'按'+legacyName+'评估并交接'}],
    diagnosisOptions:[{id:'legacy_dx',label:legacyName,correct:true}]
};
const options={care:template.carePlan,diagnosis:template.diagnosisOptions};
bridge.view={cases:[template],options:[options],phase:'game',settings:{hintsEnabled:false}};
vm.runInContext('snapshot=view',bridge);
const original=JSON.stringify(bridge.view);
for(const correct of [null,false]) {
    const p=bridge.patientView({...base,correct,exams:template.exams},0);
    const data=p.caseData;
    assert.doesNotMatch(JSON.stringify([p.label,data.chiefComplaint,data.patientStatement,data.formalChart,
        data.interview,data.physicalExam,data.medicalRecord,data.exams,p.examsDone,p.options.care]),/HER2阳性乳腺癌/);
    assert.equal(p.options.diagnosis,options.diagnosis);
    assert.equal(p.practiceDiagnosis,'HER2阳性乳腺癌');
}
assert.equal(JSON.stringify(bridge.view),original);
assert.equal(bridge.patientView({...base,correct:true},0).caseData,template);
bridge.view.settings.hintsEnabled=true;
assert.equal(bridge.patientView(base,0).caseData,template);
