// Player-visible fallback text must agree with the engine's treatment stage,
// including old saves where a structured feedback record may not yet exist.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const assert = require('node:assert/strict');

const root = path.join(__dirname, '..');
const devices = JSON.parse(fs.readFileSync(path.join(root, 'database/catalogs.json'), 'utf8')).devices;
const cases = fs.readdirSync(path.join(root, 'database'), { withFileTypes: true })
    .filter(entry => entry.isDirectory()).flatMap(entry =>
        JSON.parse(fs.readFileSync(path.join(root, 'database', entry.name, 'cases.json'), 'utf8')));
const context = vm.createContext({ DEVICES: devices });
vm.runInContext(fs.readFileSync(path.join(root, 'presentation.js'), 'utf8'), context);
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
    const patient = mockPatient(id, { outcome: 'partial', treatmentTier: 'monitoring', settledScore: 25 });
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
