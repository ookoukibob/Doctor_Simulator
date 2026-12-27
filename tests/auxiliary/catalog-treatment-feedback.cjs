// Player-visible fallback text must agree with the engine's treatment stage,
// including old saves where a structured feedback record may not yet exist.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const assert = require('node:assert/strict');

const root = path.join(__dirname, '../..');
const devices = JSON.parse(fs.readFileSync(path.join(root, 'database/shared/catalogs.json'), 'utf8')).devices;
const {departments} = JSON.parse(fs.readFileSync(path.join(root, 'database/manifests/specialties.json'), 'utf8'));
const cases = departments.flatMap(entry =>
    JSON.parse(fs.readFileSync(path.join(root, 'database', entry.directory, 'cases.json'), 'utf8')));
const context = vm.createContext({ DEVICES: devices });
for (const name of ['web/ui/clinical-workflow.js','web/ui/presentation.js'])
    vm.runInContext(fs.readFileSync(path.join(root,name),'utf8'), context);
const format = p => context.formatTreatmentFeedback(p);
const mockPatient = (id, overrides) => ({
    caseData: cases.find(c => c.id === id), options: {}, settledScore: 45,
    settledDrugs: [], settledDevices: [], outcome: 'improved', treatmentTier: 'first_line',
    ...overrides
});
let errors = [];
for (const [id, expected] of [
    ['ext_ent_epistaxis_front', '已完成辅助仪器处置'],
    ['ext_general_internal_masked_hypertension', '已完成监护稳定'],
    ['ext_neurology_basilar_occlusion', '已完成监护与其他仪器处置']
]) {
    const patient = mockPatient(id, { outcome: 'partial', treatmentTier: 'monitoring', stabilized:true, settledScore: 25 });
    patient.settledDevices = patient.caseData.correctDeviceIds;
    const text = format(patient);
    if (!text.includes(expected) || !text.includes('25/45')) errors.push({ id, expected, text });
}
for (const [id, expected, reject] of [
    ['card_myocarditis_fulminant_01', '支持处置', '病因治疗好转'],
    ['onc_rectal_01', '暂不开药', '病因治疗好转'],
    ['gs_appendicitis_01', '病因治疗好转', '支持处置'],
    ['card_vasovagal_syncope_01', '仪器处置完成', '病因治疗好转'],
    ['card_vt_unstable_01', '仪器处置完成', '病因治疗好转']
]) {
    const patient = mockPatient(id, {});
    patient.settledDrugs = patient.caseData.correctDrugIds;
    patient.settledDevices = patient.caseData.correctDeviceIds;
    const text = format(patient);
    if (!text.includes(expected) || text.includes(reject) || !text.includes('45/45')) errors.push({ id, expected, text });
}
assert.deepEqual(errors, []);
console.log('Catalog treatment presentation: 8 fixtures passed.');

for (const [outcome, tier, expected] of [
    ['relapsed', '', '需重新处置'],
    ['improved', 'first_line', '补救处置已完成'],
    ['improved', 'surgical_rescue', '手术补救已完成'],
    ['improved', 'referral', '评估转介已完成'],
    ['improved', 'ward_treatment', '留观处置已完成']
]) {
    const p = mockPatient('psy_nms_01', {outcome, treatmentTier:tier, settledScore:30,
        first_treatment_credit:{score:30, wrong_dx:true}, referral:tier==='referral' ? '已提交的转介' : ''});
    const text = format(p);
    assert.ok(text.includes(expected) && text.includes('首次') && text.includes('30/45'), text);
    assert.doesNotMatch(text, /一线|45\/45|ns_iv|恶性综合征/);
}
console.log('Relapsed and rescued charts: 5 feedback fixtures passed.');

const test = require('node:test');
test('rescue distinguishes this prescription diagnosis from the immutable first score', () => {
    for (const [firstWrong, nowWrong, score] of [[false,true,45],[true,false,30]]) {
        const text = format(mockPatient('psy_nms_01', {first_treatment_credit:{score, wrong_dx:firstWrong},
            treatedWrongDx:nowWrong, treatmentTier:'effective'}));
        assert.equal(text.includes('本次仅对症改善'), nowWrong, text);
        assert.equal(text.includes('当时诊断未确认/有误'), firstWrong, text);
        assert.equal(text.includes('补救时诊断已确认'), !nowWrong, text);
        assert.ok(text.includes(score + '/45') && !text.includes('折减'), text);
    }
});
test('current orders on an active return never fall back to older discharge orders', () => {
    const report = {finalDrugs:['ns_iv','diazepam_iv','lorazepam'],finalDevices:['monitor_multi']};
    const p = {status:'active', lastCompletenessReport:report, settledDrugs:['ns_iv','lorazepam'],
        settledDevices:['monitor_multi','oxygen_therapy'], drugsUsed:[], devicesUsed:[]};
    function read() { return JSON.parse(JSON.stringify(context.effectivePatientOrders(p))); }
    assert.deepEqual(read(), {drugs:p.settledDrugs, devices:p.settledDevices});
    Object.assign(p, {drugsConfirmed:true, drugsUsed:['ns_iv']});
    assert.deepEqual(read(), {drugs:['ns_iv'], devices:[]}, 'do not mix pending medication with previously settled devices');
    p.status = 'discharged';
    assert.deepEqual(read(), {drugs:report.finalDrugs,devices:report.finalDevices});
    report.finalDevices = [];
    assert.deepEqual(read().devices, [], 'an empty report list is final, not missing');
});
test('monitoring stage after relapse retains the first score, not a new 25/45', () => {
    const p = mockPatient('ext_general_internal_masked_hypertension', {outcome:'partial',
        stabilized:true, unstable:false, treatmentTier:'monitoring', first_treatment_credit:{score:45,wrong_dx:false}});
    const text = format(p);
    assert.match(text, /已完成监护.*仍需评估转介/);
    assert.match(text, /首次治疗得分 45\/45/);
    assert.doesNotMatch(text, /25\/45/);
});
test('interrupted monitoring never directs patients straight to referral or claims stability', () => {
    const p = mockPatient('ext_general_surgery_gastric_perforation', {status:'active',outcome:'partial',
        stabilized:false, unstable:true, treatmentTier:'monitoring', options:{treatment:{canOrderDevice:true,
        hasDrugRoute:false,drugBlockReason:'no_route'},care:[{}]}});
    assert.match(format(p), /重新.*监护/);
    assert.equal(context.medicationNavigation(p).actionId, 'btnDevice');
});

// Check the actual chart formatter against every authored referral and ward route.
context.DRUGS = [];
for (const c of cases) {
    const text = context.getCorrectTreatmentText(c);
    for (const item of c.carePlan || []) {
        if (item.correct) assert(text.includes(item.label), c.id);
    }
    if (c.wardPlan) {
        for (const step of ['监护','入院','检查','留观处置']) assert(text.includes(step), c.id);
    }
    if (c.id === 'card_flutter_cti_01') assert.match(text,/监护.*→.*转介/);
    if (c.id === 'ext_psychiatry_e0985421') assert.match(text,/或.*转介/);
}
for (const c of cases) {
    const labels = c.diagnosisOptions.map(o => o.primaryDept+'|'+context.diagnosisDisplayText(o.label));
    assert.equal(new Set(labels).size, labels.length, c.id);
}

test('approved BP equivalent shown as one slot, excluded special measurement remains exact', () => {
    const heat = cases.find(c => c.id === 'ext_general_internal_dehydration_heat');
    const home = cases.find(c => c.id === 'ext_general_internal_hypertension_home');
    assert.match(context.getCorrectTreatmentText(heat), /电子血压计.*多参数监护仪.*任选其一/);
    assert.doesNotMatch(context.getCorrectTreatmentText(home), /任选其一/);
});
