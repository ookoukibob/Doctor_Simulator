'use strict';
// Frozen integrated package, local in-memory synthetic charts only.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {createHash} = require('node:crypto');
const {loadWasmBundle,createWasmHarness,seededRandom,SAVE_KEY} = require('../support/wasm.cjs');
const hash = x => createHash('sha256').update(typeof x==='string' ? x : JSON.stringify(x)).digest('hex');
const bundle = process.argv.find(a => a.startsWith('--bundle='))?.slice(9);
const out = process.argv.find(a => a.startsWith('--out='))?.slice(6);
const requireCodes = !process.argv.includes('--baseline');
const exact = process.argv.includes('--exact');
assert(!exact || requireCodes, 'exact comparisons require both packages to expose stable codes');
const storage = new Map();
const fill = seededRandom(0xe57113b8);
let random = 0, rng = [];
const h = createWasmHarness({artifact:loadWasmBundle(bundle),storage,randomBytes(bytes) {
    fill(bytes);
    random += bytes.length;
    rng.push([bytes.length,createHash('sha256').update(bytes).digest('hex')]);
}});
const records = [];
const codesFor = (section,text) => {
    const known = {
        '开具诊断':'diagnosis_required','确认正确诊断':'correct_diagnosis_required',
        '确认首诊诊断':'correct_diagnosis_required','知情人访谈':'informant_interview_required',
        '完成知情人访谈':'informant_interview_required','完成首诊治疗并稳定病情':'initial_treatment_stability_required',
        '收治入院':'admission_required','完成首诊监护':'initial_monitoring_required',
        '等待肾功能回报':'ward_renal_report_required','等待血气分析回报':'ward_abg_report_required',
        '等待其他留观检查回报':'ward_other_report_required'
    };
    if (section === 'reassessment' && !known[text]) return 'reassessment_exam_required';
    return known[text];
};
// The new code field is intentionally additive. Strip that exact property
// from known options sections only for full legacy response comparisons.
function legacyReply(value) {
    const normalizeOptions = opts => {
        const next = {...opts};
        for (const section of ['treatment','reassessment','wardPlan']) {
            if (!opts[section]) continue;
            const item = {...opts[section]};
            if (Array.isArray(item.missing)) {
                const expected = item.missing.map(text=>codesFor(section,text));
                assert(expected.every(Boolean), 'unmapped requirement in '+section+': '+item.missing);
                if (requireCodes) assert.deepEqual(item.missingCodes,expected,section+' reason codes');
            }
            delete item.missingCodes;
            next[section] = item;
        }
        return next;
    };
    return Array.isArray(value.options) ? {...value,options:value.options.map(normalizeOptions)} : value;
}
function record(action, r) {
    const normalized = legacyReply(r); // validates the stable codes first
    records.push({action, reply:hash(exact ? h.rawReply : normalized), save:h.saved === null ? null : hash(h.saved),
        writes:h.writes, rng:rng.splice(0)});
}
function act(action) {
    const r=h.submit(action);record(action,r);return r;
}
const ok=action=>{const a=act(action);assert(!a.error,a.error);return a};
const catalog=ok({kind:'view'});
function restore(g) {
    storage.set(SAVE_KEY,JSON.stringify(g));
    const r=h.restore(g);record(['restore',hash(storage.get(SAVE_KEY))],r);
    return ok({kind:'view'});
}
const cases=catalog.cases, results=[];
function bad(name,action,message) {
 const before=hash(legacyReply(ok({kind:'view'}))), prior=hash(h.saved||''), n=h.writes,r0=random;
 const a=act(action);assert.equal(a.error,message,name);assert.equal(h.writes,n,name+' wrote save');
 assert.equal(hash(h.saved||''),prior,name+' changed saved data');assert.equal(hash(legacyReply(ok({kind:'view'}))),before,name+' changed committed view');
 results.push({name,kind:action.kind,error:a.error,randomBytes:random-r0});
}
function fixture(id,props={},gameProps={}){
 const i=cases.findIndex(c=>c.id===id);assert(i>=0,id);const c=cases[i];
 const v=ok({kind:'start',mode:'endless',department:c.department,difficulty:'hard',level:1});
 const g=JSON.parse(h.saved), p={...g.patients[0],case:i,name:'fixture',variant:0,slot:'op-01',status:'active',spawn:480,visit:480,
 critical:false,countdown:0,stabilized:false,unstable:false,progression:1e6,deterioration:1e6,diagnosis:'',correct:null,
 pending_exams:[],pending_referral:null,exam_returning:false,referral_returning:false,surgery_until:0,surgery_preparing:false,surgery_prep_until:0,surgery_id:'',ward_plan_due_at:0,...props};
 const state={...g,next_arrival:0,critical_enabled:true,patients:[p],...gameProps};
 return {view:restore(state),caseData:c,state,p};
}
const a=(kind,choices=[],i=0)=>({kind,i,choices});
bad('missing kind',{},'缺少操作');
bad('phase menu patient',a('diagnosis'),'请先开始值班');
bad('invalid start',{kind:'start',department:'missing',difficulty:'hard',mode:'endless',level:1},'请选择有效的科室、难度、模式和班次');
bad('settings nonobject',{kind:'settings',settings:[]},'设置格式错误');
const rectal=cases.find(c=>c.id==='onc_rectal_01');
let f=fixture(rectal.id);
bad('missing patient',{kind:'diagnosis'},'请选择患者');
bad('nonexistent patient',a('diagnosis',[],99999),'患者不存在');
bad('unknown clinical route',a('unknown'),'未知诊疗操作');
bad('invalid standby',{kind:'standby',minutes:14},'无效的待命时长');
bad('missing skill',{kind:'upgrade'},'请选择技能');
bad('invalid skill',{kind:'upgrade',skill:'unknown'},'未知技能');
bad('insight before learning',a('insight'),'尚未学习洞察');
bad('unoffered diagnosis',a('diagnosis',['not-id']),'选项重复或不可用');
const opts=f.view.options[0].diagnosis;
bad('duplicate diagnosis',a('diagnosis',[opts[0].id,opts[0].id]),'选项重复或不可用');
bad('multiple valid diagnoses',a('diagnosis',[opts[0].id,opts[1].id]),'请选择一项');
bad('empty diagnosis',a('diagnosis'),'请选择一项');
bad('invalid wardplan',a('ward_plan'),'本病例没有留观处置');
bad('drug prerequisites',a('drug',['no_drug']),'用药前请完成：开具诊断');
assert.equal(f.view.options[0].treatment.drugBlockReason,'prerequisites');
bad('wrong exam ID',a('exam',['not-id']),'选项重复或不可用');
const before=f.view.now, x=ok(a('exam',[]));assert.equal(x.now,before);assert.equal(x.patients[0].pending_exams.length,0);
results.push({name:'empty exam is committed noop',kind:'exam',now:x.now,writes:h.writes});
f=fixture(rectal.id,{physical:true});
bad('repeat physical',a('physical'),'已经完成查体');
f=fixture(rectal.id,{status:'examining',slot:'',pending_exams:[{id:'cbc',due_at:490}]});
bad('exam offbed',a('drug',['no_drug']),'患者正在检查，回来后才能继续接诊');
assert.equal(f.view.options[0].treatment.drugBlockReason,'inactive');
f=fixture('exp_psy_old_carpenter',{status:'referring',slot:'',pending_referral:{id:'assessment',due_at:490}});
bad('referral offbed',a('diagnosis'),'患者正在转介，回来后才能继续接诊');
bad('finish pending referral',{kind:'finish'},'还有转介患者尚未返回床位，不能离岗');
fixture(rectal.id,{status:'waiting',slot:''});
bad('waiting patient',a('physical'),'患者不在床位或正在手术');
f=fixture(rectal.id,{surgery_until:490,surgery_id:'fixture'});
bad('surgery in progress',a('physical'),'患者不在床位或正在手术');
assert.equal(f.view.options[0].treatment.drugBlockReason,'surgery');
f=fixture(rectal.id,{ward_plan_due_at:490});
bad('ward in progress',a('physical'),'留观处置正在执行，床位保留；完成后可继续接诊');
bad('finish pending ward',{kind:'finish'},'还有留观处置正在执行，完成后才能离岗');
assert.equal(f.view.options[0].treatment.drugBlockReason,'ward_in_progress');
f=fixture(rectal.id,{outcome:'improved'});
bad('completed ordinary',a('drug',['no_drug']),'患者已完成有效治疗');
assert.equal(f.view.options[0].treatment.drugBlockReason,'completed');
f=fixture(rectal.id,{diagnosis:rectal.correctDiagnosisId,correct:true});
bad('empty multiple prescription',a('drug'),'请先诊断并选择药物');
bad('duplicate prescription',a('drug',['no_drug','no_drug']),'选项重复或不可用');
bad('no device',a('device'),'本病例没有可提交的仪器医嘱');
bad('invalid care',a('care',['not-id']),'无效的转介方案');
bad('invalid reassess',a('reassess',['not-id']),'无效的复评方案');
bad('own consult',a('consult',[rectal.department]),'本科无需会诊');
f=fixture(rectal.id,{slot:'wd-01'});
bad('admit already in ward',a('admit'),'患者已在病房');
f=fixture(rectal.id);
bad('expedite when free bed',a('expedite',['1']),'病房尚有空床');
const w=cases.find(c=>c.wardPlan);
f=fixture(w.id);
bad('ward drug redirect',a('drug',['no_drug']),'普通用药不适用于本阶段，请通过「留观处置」开具用药。');
assert.equal(f.view.options[0].treatment.drugBlockReason,'ward_plan');
bad('ward plan needs diagnosis',a('ward_plan',[w.wardPlan.options[0].id]),'请先开具诊断');
bad('ward empty device',a('device'),'请选择仪器');
f=fixture(w.id,{diagnosis:w.correctDiagnosisId,correct:true});
bad('ward duplicate doctor order',a('ward_plan',[w.wardPlan.options[0].id,w.wardPlan.options[0].id]),'选项重复');
bad('ward unknown order',a('ward_plan',['not-id']),'未知留观医嘱');
let y=ok(a('ward_plan',[]));assert.equal(y.now,f.view.now);assert.equal(y.score,f.view.score);
assert.equal(y.patients[0].ward_plan_due_at,0);
results.push({name:'ward incomplete prereqs accepted corrective',missing:f.view.options[0].wardPlan.missing,feedback:y.patients[0].clinical_feedback});
f=fixture(w.id,{diagnosis:w.correctDiagnosisId,correct:true,slot:'wd-01',stabilized:true,settled_devices:w.correctDeviceIds,exams:w.wardPlan.requiredExamIds.map(id=>({id}))});
assert.equal(f.view.options[0].wardPlan.missing.length,0);
bad('ward ready but no choices',a('ward_plan',[]),'至少选择一项留观处置');
const r=cases.find(c=>c.reassessment&&c.reassessment.options.length);
f=fixture(r.id);
bad('reassessment diagnosis missing',a('reassess',[r.reassessment.options[0].id]),'请先开具诊断');
f=fixture(r.id,{diagnosis:r.correctDiagnosisId,correct:true});
y=ok(a('reassess',[r.reassessment.options[0].id]));assert.equal(y.now,f.view.now);assert(y.patients[0].reassessment_result==null);
results.push({name:'reassess incomplete prereqs accepted corrective',missing:f.view.options[0].reassessment.missing,feedback:y.patients[0].clinical_feedback});
const ca=cases.find(c=>c.department!=='psychiatry'&&c.carePlan?.some(o=>o.correct)&&c.correctDeviceIds.length>0);
f=fixture(ca.id);const care=ca.carePlan.find(o=>o.correct).id;
bad('specialty referral requires correct dx',a('care',[care]),'请先确认首诊诊断');
f=fixture(ca.id,{diagnosis:ca.correctDiagnosisId,correct:true});
bad('specialty referral requires monitoring',a('care',[care]),'请先落实当前病例的床旁监护与支持');
assert.equal(f.view.options[0].treatment.drugBlockReason,'no_route');bad('no ordinary route',a('drug'),'本病例没有普通用药治疗路线');
for(const coins of [0,3,50]) {
 f=fixture('psy_anxiety_01',{},{coins});y=ok(a('care',['unplanned_referral']));assert.equal(y.now,f.view.now);
 assert.equal(y.stats.completeness_score,f.view.stats.completeness_score-25);
 assert.equal(y.coins-f.view.coins,(0-Math.min(coins,12)));
 results.push({name:'unplanned referral committed penalty/wallet '+coins,coinsDelta:y.coins-f.view.coins,basicDelta:y.stats.completeness_score-f.view.stats.completeness_score,doctorStress:y.doctor.stress-f.view.doctor.stress,ledger:y.doctor.entries.at(-1)});
}
const rx=cases.find(c=>c.department==='psychiatry'&&c.requiresMedicationReview===true&&c.correctDrugIds.length>0&&!c.wardPlan);
f=fixture(rx.id);
results.push({name:'review missing ordered codes baseline',missing:f.view.options[0].treatment.missing});
bad('review diagnoses/interview prereq',a('drug'),"用药前请完成："+f.view.options[0].treatment.missing.join('、'));
f=fixture(rectal.id,{spawn:1079},{now:1080,exam_overtime:true,overtime:false});
bad('post rescue cap not followthrough',a('physical'),'抢救加班已结束，仅可处理续诊患者');
f=fixture(rectal.id,{spawn:1049},{now:1050,exam_overtime:true,overtime:false});
bad('followthrough gate new examination',a('exam'),'延时接诊期间仅处理续诊患者的新增检查或转介');
if(out)fs.writeFileSync(out,JSON.stringify({results,records},null,2)+'\n');
console.log('Action eligibility contracts:',results.length,'controls,',results.filter(x=>x.error).length,'explicit rejects,',records.length,'full legacy response/save/RNG trace steps; stable code validation:',requireCodes?'enabled':'baseline');
