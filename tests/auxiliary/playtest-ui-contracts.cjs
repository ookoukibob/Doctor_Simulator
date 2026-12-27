'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict'),vm=require('node:vm'),fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'../..');
function context(){
    const ui=vm.createContext({
        gameState:{patients:[],settings:{},department:'general_surgery'},
        showModalHTML:()=>{throw Error('unexpected HTML modal')},
        document:{},t:key=>key
    });
    for(const f of ['web/ui/clinical-workflow.js','web/ui/dialogs.js'])
        vm.runInContext(fs.readFileSync(path.join(root,f),'utf8'),ui,{filename:f});
    // dialogs.js defines showModal; intercept the presentation API only.
    ui.shown=[];
    ui.showModal=(title,text)=>ui.shown.push({title,text});
    return ui;
}
function patient(overrides={},options={}){
    return {uid:'0',status:'active',slotKey:'wd-01',critical:false,stabilized:false,
        deathCountdown:0,caseData:{},outcome:'',name:'fixture',
        options:{exam:[],drug:[],device:[],surgery:[],treatment:{drugBlockReason:null},...options},...overrides};
}
test('empty actual surgery options do not make operating possible, even in ward or critical',()=>{
    const ui=context();
    for(const props of [{},{slotKey:'op-01',critical:true},{slotKey:'op-01'}]){
        const p=patient(props);
        assert.equal(ui.clinicalSurgeryView(p).allowed,false);
        assert.equal(ui.clinicalSurgeryView(p).reason,'no_options');
    }
});
test('offered surgery options preserve ward, critical and soft admission checks',()=>{
    const ui=context(),opts={surgery:[{id:'actual_choice',hint:false}]};
    assert.equal(ui.clinicalSurgeryView(patient({},opts)).allowed,true);
    assert.equal(ui.clinicalSurgeryView(patient({slotKey:'op-01',critical:true},opts)).allowed,true);
    assert.equal(ui.clinicalSurgeryView(patient({slotKey:'op-01'},opts)).reason,'needs_admission');
    assert.equal(ui.clinicalSurgeryView(patient({status:'examining'},opts)).allowed,false);
});
test('direct surgery opener with no actual choices explains unavailable procedure instead of silently returning',()=>{
    const ui=context();ui.gameState.patients=[patient()];
    ui.surgeryPresentation=p=>({choices:p.options.surgery});
    ui.openSurgeryModal('0');
    assert.equal(ui.shown.length,1);
    assert.match(ui.shown[0].text,/本病例未开放手术/);
});
test('care prerequisites consume engine codes and labels without inventing a condition from correctDeviceIds',()=>{
    const ui=context();
    const p=patient({caseData:{correctDeviceIds:[]}}, {
        care:[{id:'a'}],careMinutes:15,
        careRequirements:{missing:['Translated monitor prompt'],missingCodes:['initial_monitoring_required']}
    });
    const access=ui.clinicalWorkflowView(p);
    assert(access.canOpenCare,'the menu can explain why transfer is blocked');
    assert(access.careRequirements,'public typed prerequisites missing');
    assert(access.careRequirements.pending);
    assert(access.careRequirements.has('initial_monitoring_required'));
    assert.deepEqual([...access.careRequirements.labels],['Translated monitor prompt']);
});
test('referral deadline risk is advisory only, includes ties and does not apply to stabilized or fallback patients',()=>{
    const ui=context(),options={care:[{id:'a'}],careMinutes:15};
    for(const [props,opts,warn] of [
        [{critical:true,deathCountdown:14},options,true],
        [{critical:true,deathCountdown:15},options,true],
        [{critical:true,deathCountdown:16},options,false],
        [{critical:true,deathCountdown:0},options,false],
        [{critical:true,stabilized:true,deathCountdown:5},options,false],
        [{critical:false,deathCountdown:5},options,false],
        [{critical:true,deathCountdown:5},{...options,careFallback:true},false]
    ]){
        const p=patient(props,opts);
        assert.equal(ui.clinicalWorkflowView(p).careDeadlineRisk,warn);
        assert.equal(ui.clinicalWorkflowView(p).canOpenCare,true);
    }
});
test('real device modal disables an empty selection, toggles the last item, and never submits an empty event',()=>{
    const ui=context(),calls=[];
    const control=dataset=>({
        dataset,disabled:false,innerHTML:'',listeners:{},
        classList:{toggle(){},remove(){},add(){}},setAttribute(){},querySelector(){return null},
        addEventListener(name,fn){this.listeners[name]=fn;}
    });
    const confirm=control({}),row=control({deviceChoice:'monitor_multi'}),close=control({}),cancel=control({});
    const controls={devConfirm:confirm,modalClose:close,devClose:cancel};
    Object.assign(ui,{
        document:{getElementById:id=>controls[id]||null,querySelectorAll:()=>[row]},
        showModalHTML(){},notifyTutorialAction(){},isClinicalHintActive(){return false;},
        isTutorialTempHintActive(){return false;},escapeHtml:String,renderSelectionCheckMarkup:()=>'',closeModal(){},
        clinical:(p,kind,choices)=>calls.push({kind,choices:[...choices]}),setTimeout:()=>0,clearTimeout:()=>{}
    });
    ui.gameState.patients=[patient({devicesUsed:[]},{
        treatment:{canOrderDevice:true,drugBlockReason:null},device:[{id:'monitor_multi',displayName:'监护仪'}]
    })];
    ui.openDeviceModal('0');assert(confirm.disabled,'initial empty selection should be disabled');
    assert.match(confirm.innerHTML,/请选择仪器/);
    row.listeners.click();assert(!confirm.disabled);
    row.listeners.click();assert(confirm.disabled);
    confirm.listeners.click();assert.deepEqual(calls,[]);
    row.listeners.click();confirm.listeners.click();assert.deepEqual(calls,[{kind:'device',choices:['monitor_multi']}]);
});
