// The clinical workflow routes by engine reason code, not translated prose.
// These narrow presenter cases never inspect a case answer or execute a command.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm'),fs=require('node:fs'),path=require('node:path');
const root=path.resolve(__dirname,'../..');
function context(){
    const ui=vm.createContext({gameState:{screen:'game',settings:{hintsEnabled:false},department:'psychiatry',patients:[]},
        snapshot:{coins:0},TUTORIAL_STEPS:[{id:'core_treatment',taskPrompt:'step'}],
        t:key=>key});
    // The helper is a real classic script, loaded before the consumer; old
    // production code without it is still exercised for the RED observation.
    const helper=path.join(root,'web/ui/clinical-workflow.js');
    if(fs.existsSync(helper)) vm.runInContext(fs.readFileSync(helper,'utf8'),ui,{filename:helper});
    for(const name of ['web/ui/presentation.js','web/ui/workflow.js','web/ui/tutorial.js'])
        vm.runInContext(fs.readFileSync(path.join(root,name),'utf8'),ui,{filename:name});
    return ui;
}
const normalize=value=>JSON.parse(JSON.stringify(value));
const patient=(overrides={},policy={},options={})=>({
    uid:'0',status:'active',slotKey:'op-01',inSurgery:false,stabilized:false,unstable:false,
    hasSeenPhysicalExam:false,examsDone:[],diagnosisId:'',diagnosisCorrect:false,
    outcome:'',caseData:{department:'psychiatry',interview:{text:'text'},diagnosisOptions:[]},
    options:{exam:[],drug:[],device:[],treatment:{drugBlockReason:'prerequisites',canOrderDrug:false,
        canOrderDevice:false,hasDrugRoute:true,hasDeviceRoute:false,missing:[],missingCodes:[],...policy},...options},
    ...overrides
});
const action=(ui,p)=>ui.medicationNavigation(p);

test('ordinary and review diagnosis shortcuts are independent of the displayed language',()=>{
    const ui=context();
    for(const code of ['diagnosis_required','correct_diagnosis_required']){
        const p=patient({}, {missing:['Unrelated translated text'], missingCodes:[code]});
        const nav=normalize(action(ui,p));
        assert.deepEqual(nav,{text:'开药前请完成：Unrelated translated text。',actionId:'btnDiag',label:'打开诊断'});
    }
});

test('informant interview focus is a reason-coded navigation, not text matching',()=>{
    const ui=context(),p=patient({diagnosisId:'selected',diagnosisCorrect:true},
        {missing:['Informant interview needed'],missingCodes:['informant_interview_required']});
    assert.deepEqual(normalize(action(ui,p)),{text:'开药前请完成：Informant interview needed。',actionId:'btnInterview',label:'定位知情人访谈',focusOnly:true});
});

test('unknown or unavailable requirement codes show authored text without guessing a shortcut',()=>{
    const ui=context();
    for(const codes of [['unrecognized_reason'],undefined]){
        const p=patient({}, {missing:['开具诊断'],missingCodes:codes});
        assert.deepEqual(normalize(action(ui,p)),{text:'开药前请完成：开具诊断。'});
    }
});

test('staged workflow points to initial monitoring even with non-Chinese missing label',()=>{
    const ui=context(),p=patient({diagnosisId:'selected',diagnosisCorrect:true,stabilized:true},
        {drugBlockReason:'ward_plan',hasDrugRoute:false,canOrderDevice:true},
        {wardPlan:{complete:false,missing:['Initial monitoring'],missingCodes:['initial_monitoring_required']}});
    assert.equal(action(ui,p).actionId,'btnWardPlan');
    assert.equal(ui.getPatientWorkflowGuidance(p).steps.find(s=>s.key==='treat').actionId,'btnDevice');
});

test('tutorial admission shortcut reads structured reasons without parsing text',()=>{
    const ui=context(),p=patient({diagnosisId:'selected',diagnosisCorrect:true,stabilized:true},
        {drugBlockReason:'ward_plan',hasDrugRoute:false,canOrderDevice:true},
        {wardPlan:{complete:false,missing:['Admission needed'],missingCodes:['admission_required']}});
    ui.gameState.patients=[p];vm.runInContext('tutorialState.active=true;tutorialState.patientId=0',ui);
    assert.equal(ui.tutorialStep().selector,'#btnTransfer');
});

test('inactive, in-progress or completed rows do not grant visible medication actions',()=>{
    const ui=context();
    for(const [overrides,reason,text] of [
        [{status:'examining'},'inactive','患者当前不在接诊中，暂不能开药。'],
        [{inSurgery:true,surgeryState:{phase:'preparing'}},'surgery','术前准备中，暂不能开药。'],
        [{},'ward_in_progress','留观处置执行中。可接诊其他患者，或等待下一事件推进时间。'],
        [{outcome:'improved'},'completed','治疗已完成，无需重复开药。'],
    ]){
        const p=patient(overrides,{drugBlockReason:reason,canOrderDrug:false,canOrderDevice:false});
        assert.deepEqual(normalize(action(ui,p)),{text});
    }
});
