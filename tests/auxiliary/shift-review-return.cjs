// The shift review combines a live chart with a stored, possibly historical receipt.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const assert = require('node:assert/strict');
const test = require('node:test');

const {readDepartmentJson} = require('../support/wasm.cjs');
const root = path.join(__dirname, '../..');
const c = readDepartmentJson('psychiatry','cases.json').find(c=>c.id==='psy_nms_01');
const drugs = readDepartmentJson('psychiatry','drugs.json').items;
const catalogs = JSON.parse(fs.readFileSync(path.join(root,'database/shared/catalogs.json'), 'utf8'));
const patientTemplate = {
    uid:'0', name:'测试患者', age:c.age || 44, sex:c.sex, caseData:c, options:{exam:[]},
    status:'active', isReturned:true, returns:1, diagnosisId:'heat_stroke', diagnosisCorrect:false,
    outcome:'improved', stabilized:true, treatedWrongDx:true, treatmentTier:'effective',
    settledDrugs:['ns_iv','lorazepam'], settledDevices:c.correctDeviceIds, examsDone:[],
    surgeryHistory:[], lastCompletenessReport:{
        totalScore:72, grade:'存在不足', diagnosisReview:{
            selected:c.diagnosisOptions.find(d=>d.id===c.correctDiagnosisId).label,
            correct:c.diagnosisOptions.find(d=>d.id===c.correctDiagnosisId).label, isCorrect:true
        },
        finalDrugs:c.correctDrugIds, finalDevices:c.correctDeviceIds,
        breakdown:[
            {key:'diagnosis',label:'临床诊断',score:25,max:25,detail:'正确（首诊）'},
            {key:'treatment',label:'治疗',score:45,max:45,detail:'首次治疗完成'}
        ],
        receipt:{ratingBefore:100,ratingAfter:90,ratingNet:-10,scoreBefore:0,scoreAfter:40,scoreNet:40,baseDelta:40,loadDelta:-2,monitoring:true,windowMinutes:5},
        ratingDelta:-4, scoreDelta:40, penalties:[]
    }
};
const esc = s => String(s).replace(/[&<>"']/g, x=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'})[x]);
const context = vm.createContext({
    window:{matchMedia:()=>({addEventListener(){}})},
    document:{getElementById:()=>null}, escapeHtml:esc,
    DRUGS:drugs, DEVICES:catalogs.devices, SURGERIES:[],
    gameState:{}, snapshot:{doctor:{entries:[]}}, portrait:()=>'', coinIcon:()=>'',
    renderWardPlanResult:()=>'', renderMedicationReviewNote:()=>''
});
for (const name of ['web/ui/presentation.js','web/ui/patient-details.js','web/ui/shift-review.js'])
    vm.runInContext(fs.readFileSync(path.join(root,name), 'utf8'), context);
const container={innerHTML:'', querySelectorAll:()=>[]};
function render(p) {
    context.gameState.patients=[p];
    context.renderShiftReviewScreen(container);
    return container.innerHTML;
}
const liveDiagnosis = html => html.match(/<div class="review-kv diagnosis-picked [^"]*"><strong>你的诊断<\/strong>([^<]*)<\/div>/)[1];
const scorePill = html => html.match(/<div class="review-score-pill">\s*([^<]*?)\s*<\/div>/)[1];
const patient = overrides => ({...structuredClone(patientTemplate),...overrides});

test('unfinished return uses current diagnosis and current orders, with the prior score explicitly historical',()=>{
    for (const status of ['active','waiting','referring','examining','transferred_out','deceased']) {
        const p=patient({status}), before=JSON.stringify(p);
        const html=render(p);
        assert.equal(liveDiagnosis(html),'中暑（有误）',status);
        assert.match(html,/diagnosis-picked diagnosis-missed/);
        assert.match(html,/本次未结算 · 上次离院 72分/);
        assert.equal(scorePill(html),'本次未结算');
        assert.match(html,/上次离院加减分明细/);
        assert.match(html,/以下为上次离院.*72 分/);
        const renderedDrugList=html.match(/<strong>治疗用药<\/strong>([^<]+)/)[1];
        assert.match(renderedDrugList,/劳拉西泮/);
        assert.doesNotMatch(renderedDrugList,/地西泮/);
        assert.equal(JSON.stringify(p),before, 'render must not change the score or the original receipt');
    }
});
test('a previously settled return report is not the current handoff score',()=>{
    const p=patient({});
    p.lastCompletenessReport.repeatFinish=true;
    const html=render(p);
    assert.equal(scorePill(html),'本次未结算');
    assert.match(html,/本次未结算 · 上次离院 72分/);
    assert.match(html,/以下为上次离院.*72 分/);
    assert.match(html,/上次为返院重结/);
});
test('explicit historical report view still uses that report\'s stored diagnosis, not the live chart',()=>{
    const p=patient({});
    assert.match(liveDiagnosis(context.renderDiagnosisReview(p.lastCompletenessReport,p)),/抗精神病药恶性综合征.*（正确）/);
});
test('second completed discharge uses its actual report and normal score labels',()=>{
    const p=patient({status:'discharged'});
    // Re-discharge has now replaced the prior receipt with a new settled report.
    p.lastCompletenessReport={...p.lastCompletenessReport, totalScore:61, repeatFinish:true,
        diagnosisReview:{...p.lastCompletenessReport.diagnosisReview, selected:'中暑',isCorrect:false},
        finalDrugs:p.settledDrugs, breakdown:[{key:'diagnosis',label:'临床诊断',score:0,max:25,detail:'诊断有误（中暑）'}]};
    assert.equal(liveDiagnosis(render(p)), '中暑（有误）');
    assert.match(scorePill(container.innerHTML), /^61 分/);
    assert.doesNotMatch(container.innerHTML,/本次未结算|上次离院加减分明细/);
    assert.match(container.innerHTML,/返院重结：仅更新评分/);
});
test('first visit without any receipt remains unscored',()=>{
    const p=patient({isReturned:false,returns:0,lastCompletenessReport:null});
    const html=render(p);
    assert.equal(liveDiagnosis(html),'中暑（有误）');
    assert.equal(scorePill(html),'未结算');
    assert.doesNotMatch(html,/上次离院/);
});
test('operation review displays actual historical summaries, not internal outcome identifiers',()=>{
    const history=[
        {displayName:'术式A',outcome:'success',summary:'术式A 术式得当，病情明显好转（基础分 +50）'},
        {displayName:'术式B',outcome:'redundant',summary:'术式B 重复手术（基础分 -30）'},
        {displayName:'术式C',outcome:'unindicated',summary:'术式C 无手术指征过度手术，术后病情加重（基础分 -60）'},
        {displayName:'术式D',outcome:'wrong',summary:'术式D 术式不当，术后病情恶化（基础分 -60，可重新预约补救）'}
    ];
    const row=render(patient({surgeryHistory:history})).match(/<strong>手术记录<\/strong>([^<]+)/)[1];
    assert.deepEqual(row,history.map(s=>s.summary).join('；'));
    const fallback=render(patient({surgeryHistory:history.map(({summary,...s})=>s)})).match(/<strong>手术记录<\/strong>([^<]+)/)[1];
    assert.match(fallback,/术后好转/);
    assert.match(fallback,/重复手术/);
    assert.match(fallback,/无手术指征/);
    assert.match(fallback,/术式不当/);
    assert.doesNotMatch(fallback,/success|redundant|unindicated|wrong/);
});

test('read-only review shows persisted corrective category and respects player hint policy',()=>{
    const p=patient({status:'deceased',outcome:'worsened',clinical_feedback:{
        kind:'treatment',text:'治疗后病情加重 · 仪器方案不完整，缺少必需监护项目。',
        hint_text:'治疗后病情加重 · 缺少必需监护项目：测试提示限定名称。'
    }});
    for(const status of ['deceased','active','discharged']) {
        p.status=status;
        context.gameState.settings={hintsEnabled:false};
        let before=JSON.stringify(p), html=render(p);
        assert.match(html,/末次实际反馈/);
        assert(html.includes(p.clinical_feedback.text));
        assert.doesNotMatch(html,/测试提示限定名称/);
        assert.equal(JSON.stringify(p),before);
        context.gameState.settings={hintsEnabled:true};
        html=render(p);
        assert(html.includes(p.clinical_feedback.hint_text));
        assert.equal(JSON.stringify(p),before);
    }
    p.clinical_feedback=null;
    assert.doesNotMatch(render(p),/末次实际反馈/,'no synthetic explanation or stale historical receipt feedback');
});
