// Tests actual event chronology in the shipped, self-contained WebAssembly.
// Run at the repository root; optional argument points to a different engine.js.
// Isolated process-local saves only; no browser profile or real player files.
'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { gunzipSync } = require('node:zlib');
const crypto = require('node:crypto');
const packed = fs.readFileSync(process.argv[2] || 'engine.js', 'utf8').match(/\bconst data\s*=\s*"([A-Za-z0-9+/=]+)"/);
assert(packed, 'missing embedded WASM');
let engine, response, save;
const read = (p, n) => Buffer.from(engine.memory.buffer, p, n).toString('utf8');
engine = new WebAssembly.Instance(new WebAssembly.Module(gunzipSync(Buffer.from(packed[1], 'base64'))), {browser:{
    random_bytes(p,n) { crypto.randomFillSync(new Uint8Array(engine.memory.buffer,p,n)); },
    reply(p,n) { response = JSON.parse(read(p,n)); },
    persist(p,n) { save = read(p,n); return true; },
}}).exports;
function input(value) {
    const bytes = Buffer.from(JSON.stringify(value));
    const ptr = engine.input(bytes.length);
    new Uint8Array(engine.memory.buffer,ptr,bytes.length).set(bytes);
    response = null;
}
function act(a) { input(a); engine.action(); assert(response && !response.error, response?.error); return response; }
function restore(s) { input(s); assert(engine.restore(), response?.error); }
const cases = act({kind:'view'}).cases;
act({kind:'start', department:'psychiatry', mode:'campaign', difficulty:'normal', level:1});
const template = JSON.parse(save);
const initial = template.patients.find(p => p.status === 'active');
assert(initial);
const index = cases.findIndex(c => c.department==='psychiatry' && c.canBecomeCritical && !c.requiresMedicationReview && !c.correctDeviceIds?.length);
assert(index >= 0, 'unrelated illness fixture missing');
const patient = {...initial, case:index, variant:0, name:'时间回归患者', slot:'op-01', status:'active',
    critical:false, unstable:false, stabilized:false, countdown:0, progression:50, deterioration:200,
    severity:1, complexity:1, visit:480, spawn:480, diagnosis:'', correct:null, physical:false,
    interviewed:false, exams:[], pending_exams:[], exam_batch_done:[], exam_returning:false,
    exam_followthrough:false, drugs:[], devices:[], drugs_confirmed:false, devices_confirmed:false,
    settled_drugs:[], settled_devices:[], settled_score:0, outcome:'', treatment_tier:'', surgery_until:0,
    ward_plan_due_at:0, needs_admission:false, admitted:false, followup:0, followup_done:false, carried:false};
const fresh = (extra={}, game={}) => ({...template, difficulty:'hell', phase:'game', now:480, end:1020,
    critical_enabled:true, next_arrival:0, overtime:false, exam_overtime:false, overtime_settled:false,
    patients:[{...patient,...extra}], ...game});
const wait = minutes => ({kind:'standby',minutes});
function run(s, actions) { restore(s); let result; for (const a of actions) result = act(a); return result; }
const completed = (s,id=0) => s.patients[id].exams.some(x=>x.id==='tsh');
let failures=[];
function test(name, fn) { try { fn(); console.log('PASS',name); } catch(e) { failures.push({name,message:e.message}); console.error('FAIL',name,e.message); } }
test('equal actual wait, equal critical countdown',()=>{
    for (const actions of [[wait(30)],[wait(15),wait(15)]]) {
        const s=run(fresh(),actions);
        assert.equal(s.now,520); assert.equal(s.patients[0].status,'active');
        assert.equal(s.patients[0].critical,true); assert.equal(s.patients[0].countdown,25);
    }
});
const exam = (countdown,due) => fresh({status:'examining',slot:'',critical:true,countdown,progression:0,
    pending_exams:[{id:'tsh',due_at:due}],exam_from_ward:false});
for (const [name,deadline] of [['expiry before report',500],['expiry at exact report time',485]]) {
    test(name,()=>{const s=run(exam(5,deadline),[wait(15)]); assert.equal(s.patients[0].status,'deceased'); assert(!completed(s)); assert.equal(s.stats.deaths,1);});
}
test('report return does not erase remaining elapsed time',()=>{
    const s=run(exam(25,500),[wait(15)]); assert.equal(s.patients[0].status,'active'); assert(completed(s)); assert.equal(s.patients[0].countdown,5); assert.equal(s.stats.deaths,0);
});
test('early terminal action charges only elapsed work',()=>{
    const s=run(fresh({critical:true,countdown:1,progression:0},{stats:{...template.stats,deaths:1}}),[{kind:'physical',i:0,choices:[]}]);
    assert.equal(s.now,481); assert.equal(s.phase,'fail'); assert.equal(s.doctor.energy,template.doctor.energy); assert.equal(s.doctor.focus,template.doctor.focus);
});
test('overdue reports keep cross-patient chronological bed priority',()=>{
    const a={...patient,name:'过期报告甲',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:470},{id:'cbc',due_at:479}],progression:1e6};
    const b={...patient,name:'过期报告乙',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:475}],progression:1e6};
    const fillers=Array.from({length:8},(_,n)=>({...patient,name:`占床${n}`,slot:`op-${String(n+1).padStart(2,'0')}`,stabilized:true,progression:1e6}));
    const s=run(fresh({}, {patients:[a,b,...fillers]}),[wait(15)]);
    assert.equal(s.now,500); assert.equal(s.patients[1].status,'active'); assert.equal(s.patients[1].slot,'op-09');
    assert.equal(s.patients[0].status,'waiting'); assert(s.patients[0].exams.some(e=>e.id==='cbc')); assert(completed(s,1));
});
test('no new arrivals exactly at shift handoff while rescuing',()=>{
    const s=run(fresh({critical:true,countdown:100,progression:0,spawn:1015,visit:1015},{now:1015,next_arrival:1020}),[wait(15)]);
    assert.equal(s.now,1020); assert.equal(s.overtime,true); assert.equal(s.patients.length,1);
});
test('expired legacy save cannot settle a final order; stabilized zero survives',()=>{
    const ci=cases.findIndex(c=>c.id==='card_stemi_shock_01'), c=cases[ci];
    act({kind:'start', department:'cardiology', mode:'campaign', difficulty:'hell', level:1});
    const game=JSON.parse(save);
    const fixture={...patient,case:ci,slot:'wd-01',critical:true,countdown:55,progression:0,
        complexity:-95,severity:5,spawn:game.now,visit:game.now};
    restore({...game,next_arrival:0,patients:[fixture]});
    for(const [kind,choices] of [['diagnosis',[c.correctDiagnosisId]],['physical',[]],
        ['interview',[]],['device',c.correctDeviceIds]]) act({kind,i:0,choices});
    const before=JSON.parse(save);
    assert.equal(before.patients[0].status,'active');
    assert(before.patients[0].devices_confirmed);
    assert(!before.patients[0].stabilized);
    const expired={...before,patients:[{...before.patients[0],countdown:0}]};
    restore(expired);
    let state=act({kind:'view'});
    assert.equal(state.patients[0].status,'deceased');
    assert.equal(state.stats.deaths,before.stats.deaths+1);
    assert.equal(state.now,before.now);
    assert.equal(state.coins,before.coins);
    input({kind:'drug',i:0,choices:c.correctDrugIds}); engine.action();
    assert(response.error,'expired order must be rejected');
    state=act({kind:'view'});
    assert.equal(state.stats.correct_treatments,before.stats.correct_treatments);
    restore({...expired,patients:[{...expired.patients[0],stabilized:true}]});
    state=act({kind:'view'});
    assert.equal(state.patients[0].status,'active');
    assert.equal(state.patients[0].countdown,0);
    assert.equal(state.stats.deaths,before.stats.deaths);
});
console.log(`${8-failures.length}/8 event timing checks passed`);
if(failures.length) process.exitCode=1;
