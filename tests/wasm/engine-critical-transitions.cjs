// Deterministic characterization of actual embedded WASM. Optional args:
// node tests/wasm/engine-critical-transitions.cjs /path/to/engine.js /path/to/trace.json
// The complete reply/save digests and random stream calls make structural changes
// comparable to a separately frozen pre-refactor bundle. Synthetic fixtures below
// exist only in local memory, and do not stand for natural clinical play.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const {createHash} = require('node:crypto');
const {gunzipSync} = require('node:zlib');
const assert = require('node:assert/strict');
const sha = b=>createHash('sha256').update(b).digest('hex');
const packed = fs.readFileSync(process.argv[2] || path.join(__dirname,'../../web/generated/engine.js'),'utf8');
const mod = new WebAssembly.Module(gunzipSync(Buffer.from(packed.match(/const data = "([^"]+)"/)[1],'base64')));
const traces=[];
function boot(label, seed=20261226) {
    let engine, response, saved, replyHash, writes=0;
    const rng=[];
    const read=(p,l)=>Buffer.from(engine.memory.buffer,p,l);
    engine=new WebAssembly.Instance(mod,{browser:{
        random_bytes(p,l){const b=read(p,l);for(let i=0;i<l;i++){seed^=seed<<13;seed^=seed>>>17;seed^=seed<<5;b[i]=seed&255;}rng.push([l,sha(b)]);},
        persist(p,l){saved=read(p,l).toString();writes++;return true;},
        reply(p,l){const b=read(p,l);replyHash=sha(b);response=JSON.parse(b.toString());}
    }}).exports;
    function input(x){const b=Buffer.from(typeof x==='string'?x:JSON.stringify(x)),p=engine.input(b.length);b.copy(read(p,b.length));}
    function record(action){
        traces.push({label,action,replyHash,savedHash:saved?sha(saved):null,writes,rng:rng.splice(0),now:response.now,phase:response.phase,score:response.score,rating:response.rating,coins:response.coins,stats:response.stats});
    }
    function act(action, allowRejected=false){input(action);engine.action();record(action);if(!allowRejected)assert(!response.error,response.error);return response;}
    function restore(value){const data=typeof value==='string'?value:JSON.stringify(value);saved=data;input(data);assert(engine.restore(),response.error);record(['restore',sha(data)]);return act({kind:'view'});}
    const cat=act({kind:'view'}),cases=cat.cases;
    const start=(dept='psychiatry',mode='endless',difficulty='hard')=>act({kind:'start',department:dept,mode,difficulty,level:1});
    const base=(id,dept='psychiatry',mode='endless',difficulty='hard')=>{
        start(dept,mode,difficulty);const g=JSON.parse(saved),source=g.patients.find(p=>p.status==='active'),caseIndex=cases.findIndex(c=>c.id===id);assert(caseIndex>=0);
        return {g:{...g,now:480,next_arrival:0,critical_enabled:true},p:{...source,case:caseIndex,name:'fixture',slot:'op-01',status:'active',spawn:480,visit:480,clinical_feedback:null,critical:false,stabilized:false,unstable:false,countdown:0,progression:1e6,deterioration:1e6}};
    };
    return {act,restore,start,base,cases,get save(){return JSON.parse(saved)}};
}
const wait={kind:'standby_until_event'};
function assertTerminal(v,i){
    const q=v.patients[i];
    assert.deepEqual([q.status,q.countdown,q.slot,q.pending_exams.length,q.pending_referral,q.referral_returning,q.exam_returning,q.return_queue_due,q.exam_followthrough,q.exam_batch_done.length,q.ward_plan_due_at,q.ward_plan_orders.length,q.surgery_until,q.surgery_prep_until,q.surgery_preparing,q.surgery_id],['deceased',0,'',0,null,false,false,null,false,0,0,0,0,0,false,'']);
    assert.deepEqual([q.critical_rescue_extension_used,q.critical_rescue_extension_minutes],[true,10]);
    assert.equal(v.notice_log.filter(n=>n.patient===i&&n.text==='不幸去世').length,1);
}
function dying(p,status,countdown) {
    return {...p,status,slot:status==='active'?'op-01':'',critical:true,countdown,
        critical_rescue_extension_used:true,critical_rescue_extension_minutes:10,
        pending_exams:[{id:'tsh',due_at:481}],pending_referral:status==='referring'?{id:'assessment',due_at:481}:null,
        exam_returning:status==='waiting',referral_returning:status==='waiting',return_queue_due:479,
        exam_followthrough:true,exam_batch_done:['fixture'],ward_plan_due_at:481,ward_plan_orders:['fixture'],
        surgery_preparing:true,surgery_id:'fixture',surgery_prep_until:481,surgery_until:501};
}
for (const status of ['active','waiting','examining','referring']) for (const countdown of [0,1]) {
    const e=boot('death/'+status+'/'+countdown),{g,p}=e.base(status==='referring'?'exp_psy_old_carpenter':'psy_delirium_01');
    let v=e.restore({...g,patients:[dying(p,status,countdown)]});
    if(countdown===1)v=e.act(wait);
    assert.equal(v.now,480+countdown);assert.equal(v.stats.deaths,1);assertTerminal(v,0);
    // Persist the boundary-resolved state, then reload it and ensure a second
    // deadline pass cannot charge death twice. No patient action is accepted.
    const denied=e.act({kind:'diagnosis',i:0,choices:['delirium']},true);assert(denied.error);
    v=e.act({kind:'standby',minutes:15});assert.equal(v.stats.deaths,1);assertTerminal(v,0);
    v=e.restore(e.save);assert.equal(v.stats.deaths,1);assertTerminal(v,0);
}
for(const mode of ['endless','campaign'])for(const count of [0,1]){
    const e=boot('threshold/'+mode+'/'+count),{g,p}=e.base('psy_delirium_01','psychiatry',mode);
    let v=e.restore({...g,endless_deaths:mode==='endless'?1:0,patients:[dying(p,'examining',count),{...dying(p,'examining',count),name:'fixture2'}]});
    if(count===1)v=e.act(wait);
    assert.equal(v.phase,'fail');assert.equal(v.stats.deaths,2);
    for(const i of [0,1])assertTerminal(v,i);
    assert.deepEqual(v.notice_log.filter(n=>n.text==='不幸去世').map(n=>[n.at,n.patient]),[[480+count,0],[480+count,1]]);
}
{
    const e=boot('onset'),{g,p}=e.base('card_ppcm_02','cardiology','endless','hell');
    let v=e.restore({...g,patients:[{...p,slot:'wd-01',progression:1,critical_rescue_extension_used:true,critical_rescue_extension_minutes:25}]});
    assert(!v.patients[0].critical);
    v=e.act(wait);
    assert.deepEqual([v.now,v.patients[0].critical,v.patients[0].countdown,v.patients[0].critical_rescue_extension_used,v.patients[0].critical_rescue_extension_minutes],[481,true,55,false,0]);
}
for(const [stable,prior,remaining,used] of [[true,0,40,false],[true,4,4,true],[false,40,25,true],[false,4,4,true]]){
    const e=boot('operation/'+stable+'/'+prior),{g,p}=e.base('card_stemi_shock_01','cardiology','endless','hell');
    let v=e.restore({...g,patients:[{...p,slot:'wd-01',critical:true,stabilized:stable,countdown:prior,critical_rescue_extension_used:true,critical_rescue_extension_minutes:10,surgery_id:'rf_ablation',surgery_preparing:false,surgery_until:490}]});
    v=e.act(wait);
    assert.deepEqual([v.now,v.stats.wrong_surgeries,v.patients[0].countdown,v.patients[0].critical_rescue_extension_used,v.patients[0].critical_rescue_extension_minutes],[490,1,remaining,used,used?10:0]);
}
for(const urgent of [true,false]){
    const e=boot('return/'+urgent),{g,p}=e.base('card_stemi_shock_01','cardiology','endless','hell');
    const c=e.cases[p.case];
    let v=e.restore({...g,patients:[{...p,slot:'wd-01',critical:true,countdown:55,complexity:-95,severity:5,needs_admission:true,admitted:true}]});
    for(const [kind,choices] of [['diagnosis',[c.correctDiagnosisId]],['device',c.correctDeviceIds],['physical',[]],['discharge',[]]])v=e.act({kind,i:0,choices});
    assert(v.patients[0].critical_rescue_extension_used);
    const saved=e.save;saved.patients[0].monitor.returnRoll=urgent?0:1;saved.patients[0].followup=v.now+5;
    v=e.restore(saved);v=e.act(wait);
    const returned=v.patients[urgent?0:1];
    assert(returned?.critical);assert.deepEqual([returned.countdown,returned.critical_rescue_extension_used,returned.critical_rescue_extension_minutes],[55,false,0]);
}

// T2 characterization: preserve stable insertion order at the same boundary,
// all returning patients are queued before bed assignment / ordinary walk-ins.
function filler(p,slot,name=slot){return {...p,slot,name,status:'active',critical:false,stabilized:true,countdown:0,pending_exams:[],pending_referral:null,exam_returning:false,referral_returning:false,exam_followthrough:false,return_queue_due:null,surgery_until:0,ward_plan_due_at:0};}
{
    const e=boot('same-minute-referral-exam-arrival'),{g,p}=e.base('exp_psy_old_carpenter');
    const exam={...p,name:'exam',status:'examining',slot:'',exam_from_ward:true,pending_exams:[{id:'tsh',due_at:490},{id:'cbc',due_at:490}]};
    const wards=Array.from({length:5},(_,n)=>filler(p,'wd-0'+(n+2)));
    const clinics=Array.from({length:9},(_,n)=>filler(p,'op-0'+(n+1)));
    let v=e.restore({...g,patients:[{...p,slot:'wd-01',admitted:true},exam,...wards,...clinics]});
    v=e.act({kind:'care',i:0,choices:['assessment']});
    const due=v.patients[0].pending_referral.due_at;
    const saved=e.save;saved.next_arrival=due;
    for (const order of saved.patients[1].pending_exams)order.due_at=due;
    v=e.restore(saved);v=e.act(wait);
    assert.equal(v.now,due);assert.equal(v.patients[0].slot,'wd-01');
    assert.equal(v.patients[1].status,'waiting');assert.equal(v.patients[1].exams.length,2);
    assert.equal(v.patients.at(-1).status,'waiting');
    // Immediate ward vacancy returns the already-finished exam ahead of the
    // ordinary newcomer. Receipt must include the same-time placement.
    v=e.act({kind:'discharge',i:2});
    assert.equal(v.now,due);assert.equal(v.patients[1].slot,'wd-02');
    assert.equal(v.patients[2].report.receipt.scoreAfter,v.score);
    assert.equal(v.patients[2].report.receipt.ratingAfter,v.rating);
    v=e.restore(e.save);assert.equal(v.patients[1].slot,'wd-02');
}
{
    const e=boot('overdue-batches'),{g,p}=e.base('psy_delirium_01');
    const a={...p,name:'old-A',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:470},{id:'cbc',due_at:479}]};
    const b={...p,name:'old-B',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:475}]};
    const occupied=Array.from({length:8},(_,n)=>filler(p,'op-0'+(n+1)));
    let v=e.restore({...g,patients:[a,b,...occupied]});v=e.act({kind:'standby',minutes:15});
    assert.equal(v.patients[1].slot,'op-09');assert.equal(v.patients[0].status,'waiting');
    assert.equal(v.patients[0].exams.length,2);assert.equal(v.patients[1].exams.length,1);
}
{
    const e=boot('same-minute-death-return'),{g,p}=e.base('psy_delirium_01');
    const exam={...p,name:'returning',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:485}]};
    const ordinary={...p,name:'ordinary',status:'waiting',slot:'',spawn:479};
    const dying={...p,name:'dying',slot:'op-01',critical:true,countdown:5};
    const occupied=Array.from({length:8},(_,n)=>filler(p,'op-0'+(n+2)));
    let v=e.restore({...g,next_arrival:485,patients:[exam,ordinary,dying,...occupied]});
    v=e.act(wait);assert.equal(v.now,485);assert.equal(v.stats.deaths,1);
    assert.equal(v.patients[0].slot,'op-01');assert.equal(v.patients[1].status,'waiting');
    assert.equal(v.patients.at(-1).status,'waiting');assert.equal(v.patients.at(-1).spawn,485);
}
{
    const e=boot('monitor-rest-interrupt'),{g,p}=e.base('psy_delirium_01');
    const exam={...p,name:'exam',status:'examining',slot:'',pending_exams:[{id:'tsh',due_at:483}]};
    const monitored={...p,name:'monitor',status:'discharged',slot:'',monitor:{active:true,dischargedAt:480,windowMinutes:5,shouldDeteriorate:false}};
    let v=e.restore({...g,patients:[exam,monitored]});
    v=e.act(wait);assert.equal(v.now,483);assert.equal(e.save.rest_minutes,3);
    assert.equal(v.patients[1].monitor.elapsedMinutes,3);
    v=e.act({kind:'standby',minutes:15});assert.equal(v.patients[1].monitor.elapsedMinutes,5);
    assert.equal(e.save.rest_minutes,(v.now-480)%5);
}
{
    const e=boot('extension-no-event'),{g,p}=e.base('psy_delirium_01');
    let v=e.restore({...g,now:1020,exam_overtime:true,patients:[{...p,status:'waiting',slot:'',exam_followthrough:true}]});
    const before=e.save,denied=e.act(wait,true);
    assert.match(denied.error,/暂无可等待的事件/);assert.deepEqual(e.save,before);
}
{
    const e=boot('preparing-operation-horizon'),{g,p}=e.base('card_stemi_shock_01','cardiology','endless','hell');
    let v=e.restore({...g,now:1020,exam_overtime:true,patients:[{...p,slot:'wd-01',critical:true,countdown:50,surgery_preparing:true,surgery_id:'rf_ablation',surgery_prep_until:1030,surgery_until:1060,exam_followthrough:true}]});
    v=e.act(wait);assert.equal(v.now,1030);assert.equal(v.patients[0].countdown,40);assert(!v.patients[0].surgery_preparing);
    v=e.act(wait);assert.equal(v.now,1060);assert.equal(v.stats.wrong_surgeries,1);assert.equal(v.patients[0].countdown,25);
}
if(process.argv[3])fs.writeFileSync(process.argv[3],JSON.stringify(traces,null,2)+'\n');
console.log('PASS', traces.length,'full reply/save/RNG transitions across',new Set(traces.map(t=>t.label)).size,'isolated scenarios');
