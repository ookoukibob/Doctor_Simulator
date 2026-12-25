// Targeted regressions against the shipped WASM, using process-local synthetic
// saves only. This is an engine test, not an automated playthrough.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const {gunzipSync} = require('node:zlib');
const crypto = require('node:crypto');
const packed = fs.readFileSync(process.argv[2] || 'engine.js', 'utf8')
    .match(/\bconst data\s*=\s*"([A-Za-z0-9+/=]+)"/);
assert(packed);
let engine, response, save;
const read = (p,n) => Buffer.from(engine.memory.buffer,p,n).toString('utf8');
engine = new WebAssembly.Instance(new WebAssembly.Module(gunzipSync(Buffer.from(packed[1],'base64'))),{browser:{
    random_bytes(p,n) { crypto.randomFillSync(new Uint8Array(engine.memory.buffer,p,n)); },
    reply(p,n) { response=JSON.parse(read(p,n)); },
    persist(p,n) { save=read(p,n); return true; },
}}).exports;
function input(value) {
    const bytes=Buffer.from(JSON.stringify(value)), p=engine.input(bytes.length);
    new Uint8Array(engine.memory.buffer,p,bytes.length).set(bytes); response=null;
}
function act(kind,choices,more={}) {
    input({kind,i:0,choices,...more}); engine.action();
    assert(response && !response.error,response?.error);
    return response;
}
function restore(value) { input(value); assert(engine.restore(),response?.error); }
const cases=act('view').cases, index=cases.findIndex(c=>c.id==='gs_appendicitis_01');
assert(index>=0);
const c=cases[index];
act('start',[],{mode:'endless',difficulty:'hard',level:1,department:'general_surgery'});
const template=JSON.parse(save), src=template.patients.find(p=>p.status==='active');
assert(src);
function fixture(hints) {
    const p={...src,case:index,slot:'wd-01',status:'active',critical:false,unstable:false,
        stabilized:false,countdown:0,progression:1e6,deterioration:1e6,variant:0,diagnosis:c.correctDiagnosisId,
        correct:true,physical:true,interviewed:true,needs_admission:true,admitted:true,
        outcome:'',drugs:[],devices:[],drugs_confirmed:false,devices_confirmed:false,
        settled_drugs:[],settled_devices:[],settled_score:0,treatment_tier:'',exams:[],
        pending_exams:[],exam_batch_done:[],exam_returning:false,exam_followthrough:false,
        surgery_until:0,ward_plan_due_at:0,followup:0,followup_done:false,carried:false,
        age:17,spawn:template.now,visit:template.now};
    return {...template,next_arrival:0,patients:[p],settings:{...template.settings,hintsEnabled:hints}};
}
let failures=0;
function test(name,fn) { try { fn(); console.log('PASS '+name); } catch(e) { failures++; console.error('FAIL '+name+': '+e.message); } }
test('inapplicable HCG is optional, not rewarded, and does not reduce the two-exam score',()=>{
    restore(fixture(true));
    const info=act('view');
    const hints=info.options[0].exam.filter(e=>e.hint).map(e=>e.id).sort();
    assert.deepEqual(hints,['cbc','us_abd']);
    act('exam',['cbc','us_abd']); let state=act('standby',[],{minutes:30});
    assert.equal(state.patients[0].exams.length,2);
    const before=state.coins;
    act('exam',['hcg']); state=act('standby',[],{minutes:15});
    assert.match(state.patients[0].exams.find(e=>e.id==='hcg').result,/不适用.*未采样/);
    assert.equal(state.coins,before,'optional HCG earned recommended-exam reward');
    state=act('discharge',[]);
    assert.equal(state.patients[0].report.breakdown.find(x=>x.key==='exams').score,20);
    restore(fixture(true));
    act('exam',['cbc','us_abd']); act('standby',[],{minutes:30});
    state=act('discharge',[]);
    assert.equal(state.patients[0].report.breakdown.find(x=>x.key==='exams').score,20);
});
test('hard-mode incomplete combination reports both missing sides without leaking exact items',()=>{
    restore(fixture(false));
    assert(c.correctDrugIds.length>1 && c.correctDeviceIds.length>0);
    act('drug',[c.correctDrugIds[0]]); const state=act('device',['infusion_pump']);
    const msg=state.notice_log.findLast(x=>x.patient===0&&x.kind==='change').text;
    assert.notEqual(state.patients[0].outcome,'improved');
    assert.match(msg,/(药物|用药|处方)[^，。；]*?(缺项|缺少|不足|未覆盖|不完整|未齐)|(缺项|缺少|不足|未覆盖|不完整|未齐)[^，。；]*?(药物|用药|处方)/);
    assert.match(msg,/(仪器|设备|监护|操作|支持)[^。；]*?(缺|不足|未覆盖|不完整|未齐)|(缺|不足|未覆盖|不完整|未齐)[^。；]*?(仪器|设备|监护|操作|支持)/);
    const v=act('view');
    const names=[...v.drugs,...v.devices].filter(x=>[...c.correctDrugIds,...c.correctDeviceIds].includes(x.id)).map(x=>x.displayName).filter(Boolean);
    for(const name of names) assert(!msg.includes(name),'closed hints leaked '+name);
});
test('complete authored combination retains full treatment reward',()=>{
    restore(fixture(false)); act('drug',c.correctDrugIds);
    const state=act('device',c.correctDeviceIds);
    assert.equal(state.patients[0].outcome,'improved');
    assert.equal(state.patients[0].settled_score,45);
});
if(failures) process.exitCode=1;
console.log((3-failures)+'/3 playtest WASM regressions passed');
