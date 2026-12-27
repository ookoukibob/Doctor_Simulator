'use strict';
// Contract: expose, but do not change, the existing referral prerequisites.
const {test}=require('node:test');
const assert=require('node:assert/strict');
const {createWasmHarness,loadWasmBundle}=require('../support/wasm.cjs');
const artifact=loadWasmBundle();
function fixture(id,props={}){
    const h=createWasmHarness({artifact,seed:81913}),catalog=h.view();
    const index=catalog.cases.findIndex(c=>c.id===id),c=catalog.cases[index];assert(c,id);
    h.act({kind:'start',mode:'endless',department:c.department,difficulty:'hard',level:1});
    const g=JSON.parse(h.saved),base=g.patients.find(p=>p.status==='active');
    const p={...base,case:index,variant:0,slot:'wd-01',status:'active',spawn:480,visit:480,
        critical:true,stabilized:false,unstable:false,countdown:45,progression:1e6,deterioration:1e6,
        diagnosis:'',correct:null,outcome:'',drugs:[],devices:[],settled_drugs:[],settled_devices:[],
        drugs_confirmed:false,devices_confirmed:false,treatment_tier:'',settled_score:0,
        pending_exams:[],pending_referral:null,exam_returning:false,referral_returning:false,
        surgery_until:0,surgery_prep_until:0,surgery_preparing:false,surgery_id:'',ward_plan_due_at:0,
        ...props};
    h.restore({...g,patients:[p],next_arrival:0,critical_enabled:true,tutorial:false});
    return {h,c,act:(kind,choices=[])=>h.act({kind,i:0,choices})};
}
function rejected(h,choices,error){
    const before=h.saved,writes=h.writes,view=h.view();
    assert.equal(h.submit({kind:'care',i:0,choices}).error,error);
    assert.equal(h.writes,writes);assert.equal(h.saved,before);assert.deepEqual(h.view(),view);
}
const codes=h=>h.view().options[0].careRequirements?.missingCodes;
test('specialty referral projects exact diagnosis and monitoring gates; valid monitoring releases the gate',()=>{
    const {h,c,act}=fixture('ext_general_surgery_gastric_perforation');
    const option=c.carePlan.find(o=>o.correct).id;
    rejected(h,[option],'请先确认首诊诊断');
    assert.deepEqual(codes(h),['correct_diagnosis_required','initial_monitoring_required']);
    act('diagnosis',[c.correctDiagnosisId]);
    rejected(h,[option],'请先落实当前病例的床旁监护与支持');
    assert.deepEqual(codes(h),['initial_monitoring_required']);
    assert.deepEqual(h.view().options[0].careRequirements.missing,['请先落实当前病例的床旁监护与支持']);
    const afterMonitor=act('device',c.correctDeviceIds),p=afterMonitor.patients[0];
    assert.equal(p.treatment_tier,'monitoring');assert(p.stabilized&&!p.unstable);
    assert.deepEqual(codes(h),[]);
    const before=h.view().now,minutes=h.view().options[0].careMinutes;
    const away=act('care',[option]);
    assert.equal(away.now,before);assert.equal(away.patients[0].status,'referring');
    assert.equal(away.patients[0].pending_referral.due_at,before+minutes);
});
test('unmonitored referral remains legal even at an equal critical deadline; death ordering unchanged',()=>{
    const {h,c,act}=fixture('ext_general_surgery_mesenteric_venous',{
        diagnosis:'mesenteric_venous',correct:true,countdown:15});
    const option=c.carePlan.find(o=>o.correct).id;
    assert.deepEqual(codes(h),[]);
    const before=h.view(),minutes=before.options[0].careMinutes;
    assert.equal(before.patients[0].countdown,minutes);
    const away=act('care',[option]);assert.equal(away.now,before.now);
    assert.equal(away.patients[0].status,'referring');
    const after=act('standby_until_event');
    assert.equal(after.patients[0].status,'deceased');
});
test('completed-care guard retains existing meaning',()=>{
    const {h,c}=fixture('ext_general_surgery_gastric_perforation',{diagnosis:'gastric_perforation',correct:true,outcome:'improved'});
    rejected(h,[c.carePlan.find(o=>o.correct).id],'已完成治疗，不能重复转介结算');
    // Completed cases remain covered by the pre-existing completed check, not the new prerequisites.
});

test('psychiatry deliberately offered unplanned referral remains executable for existing feedback',()=>{
    const {h}=fixture('psy_nms_01');
    const options=h.view().options[0];
    assert(options.careFallback);assert.equal(options.careRequirements,undefined);
    const before=h.view().now;
    const after=h.act({kind:'care',i:0,choices:[options.care[0].id]});
    assert.equal(after.patients[0].status,'active');
    assert(after.now>=before);
    assert.equal(after.patients[0].clinical_feedback.kind,'referral');
});
