// Exercise both bedside entry points, without using the diagnosis answer key to gate either.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const button = {};
const container = {querySelector: () => null};
const ui = vm.createContext({
    gameState: {department:'psychiatry', patients:[]},
    document: {
        getElementById: id => id === 'btnConsult' ? button : id === 'modalContainer' ? container : {addEventListener(){},focus(){}},
        querySelectorAll: () => []
    },
    isClinicalHintActive: () => false, closeModal(){}, escapeHtml: String,
    DEPARTMENTS: [{id:'general_internal', name:'普内科'}]
});
for (const name of ['web/ui/clinical-workflow.js','web/ui/dialogs.js'])
    vm.runInContext(fs.readFileSync(path.join(__dirname,'../..',name),'utf8'),ui);
function check({correct, completed = false, ward = false, wardAllowed = true, selectedDept = 'general_internal'}, enabled) {
    const p = {uid:'0', status:'active', name:'patient', diagnosisId:'selected', correct, diagnosisCorrect:correct,
        consultCompleted:completed, caseData:{diagnosisOptions:[{id:'selected', primaryDept:selectedDept, correct}]},
        options:{wardPlan:ward, treatment:{canOrderConsult:wardAllowed}}};
    ui.gameState.patients = [p];
    container.innerHTML = '';
    ui.updateConsultButtonState(p);
    assert.equal(!button.disabled, enabled, 'consult button');
    ui.openConsultModal(p.uid);
    assert.equal(Boolean(container.innerHTML), enabled, 'direct modal entry');
    return {title:button.title, html:container.innerHTML};
}
assert.deepEqual(check({correct:false}, true), check({correct:true}, true), 'no hidden answer leak');
check({correct:true, completed:true}, false);
check({correct:false, selectedDept:'psychiatry'}, false);
check({correct:false, wardAllowed:false}, true);
check({correct:true, ward:true, completed:true}, true);
check({correct:true, ward:true, wardAllowed:false}, false);
console.log('Ordinary and ward consultation: button and modal entry gates passed.');
