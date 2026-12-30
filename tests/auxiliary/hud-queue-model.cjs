// The HUD must derive one presentation model without reordering the engine's
// patient array or losing awaiting/exam/referral records.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm'), fs=require('node:fs'), path=require('node:path');
const queue=path.join(__dirname,'../../web/ui/hud-queue.js');
const context=vm.createContext({});
vm.runInContext(fs.readFileSync(queue,'utf8'),context,{filename:queue});
const build=context.buildHudQueueModel;
const normalized=x=>JSON.parse(JSON.stringify(x));

test('full beds and both off-bed services use a stable read-only projection',()=>{
    const patients=[
        {uid:'0',slotKey:'op-02',status:'active'},
        {uid:'1',slotKey:'',status:'waiting',exam_returning:true},
        {uid:'2',slotKey:'op-01',status:'active'},
        {uid:'3',slotKey:'',status:'examining',pending_exams:[{due_at:620}]},
        {uid:'4',slotKey:'',status:'referring',pending_referral:{due_at:630}},
        {uid:'5',slotKey:'wd-01',status:'active'},
        {uid:'6',slotKey:'',status:'waiting',referral_returning:true},
        {uid:'7',slotKey:'wd-02',status:'deceased'},
    ];
    const before=JSON.stringify(patients);
    const model=build({outpatientCapacity:2},patients);
    assert.equal(JSON.stringify(patients),before);
    assert.deepEqual(normalized(model.outpatients.map(row=>[row.slotKey,row.patient?.uid])),[['op-01','2'],['op-02','0']]);
    assert.deepEqual(normalized(model.wards.map(row=>row.patient?.uid??null)),['5',null,null,null,null,null]);
    assert.equal(model.occupiedOutpatients,2);assert.equal(model.occupiedWards,1);
    assert.deepEqual(normalized(model.waiting.map(row=>row.uid)),['1','6']);
    assert.deepEqual(normalized(model.examining.map(row=>row.uid)),['3']);
    assert.deepEqual(normalized(model.referring.map(row=>row.uid)),['4']);
});

test('variable outpatient capacity and filtering stay consistent',()=>{
    const model=build({outpatientCapacity:9},[]);
    assert.equal(model.outpatients.length,9);assert.equal(model.wards.length,6);
    assert.equal(model.occupiedOutpatients,0);assert.equal(model.occupiedWards,0);
    assert.equal(model.waiting.length,0);assert.equal(model.examining.length,0);assert.equal(model.referring.length,0);
});

// Registration is verified with an isolated classic-script evaluation so a
// missing dependency or duplicate listener fails without launching Chromium.
// Full DOM behavior is covered separately by ui-screen-characterization.
test('index orders the HUD/screen modules and their UI initializer installs only once',()=>{
    const root=path.join(__dirname,'../..');
    const index=fs.readFileSync(path.join(root,'index.html'),'utf8');
    // Query versions distinguish HTTP cache entries, not on-disk modules.
    const entry=[...index.matchAll(/<script src="([^"]+)"><\/script>/g)].map(m=>m[1].split(/[?#]/,1)[0]);
    const first=entry.indexOf('web/ui/workflow.js'), last=entry.indexOf('web/ui/initialize.js');
    assert(first>=0&&last>first,'the screen module group is declared in the real entry');
    const scripts=entry.slice(first,last+1);
    assert(scripts.every(file=>file.startsWith('web/ui/')));
    assert.equal(scripts.at(-1),'web/ui/initialize.js');
    assert.equal(new Set(scripts).size,scripts.length);
    let listenerCount=0;
    const sandbox=vm.createContext({
        window:{matchMedia:()=>({addEventListener(event){assert.equal(event,'change');listenerCount++;}})},
        renderEncyclopediaScreen(){}, t:key=>key
    });
    for(const file of scripts) vm.runInContext(fs.readFileSync(path.join(root,file),'utf8'),sandbox,{filename:file});
    assert.equal(listenerCount,1);
    for(const name of ['renderGameHUD','renderScreen','renderHUD','openSettingsModal','renderShiftReviewScreen',
        'openTutorialOverlay','tutorialActionComplete','getPatientWorkflowGuidance','renderHudQueue','renderPatientDetails',
        'closeMobileDrawer','refreshSettingsControls','syncHudMusicButton']) assert.equal(typeof sandbox[name],'function',name);
    const settings=sandbox.buildSettingsItems('fullscreen');
    assert.equal(settings.itemsByTab.display.find(row=>row.key==='resolution').disabled,true);
    assert.equal(sandbox.buildSettingsItems('windowed').itemsByTab.display.find(row=>row.key==='resolution').disabled,false);
});
