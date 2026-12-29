'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const path = require('node:path');
const zlib = require('node:zlib');
const vm = require('node:vm');
const root = path.join(__dirname, '../..');
const bytes = zlib.gunzipSync(Buffer.from(
    fs.readFileSync(path.join(root, 'web/generated/engine.js'), 'utf8').match(/const data = "([^"]+)"/)[1], 'base64'));
const mod = new WebAssembly.Module(bytes);

function boot() {
    let e, reply, save;
    let seed = 0x66656564;
    const buf = (p, l) => Buffer.from(e.memory.buffer, p, l);
    e = new WebAssembly.Instance(mod, {browser: {
        random_bytes(p, l) {
            const bytes = buf(p, l);
            for (let i = 0; i < l; i++) {
                seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5;
                bytes[i] = seed & 255;
            }
        },
        persist(p, l) { save = buf(p, l).toString(); return true; },
        reply(p, l) { reply = JSON.parse(buf(p, l).toString()); }
    }}).exports;
    function act(command) {
        const b = Buffer.from(JSON.stringify(command));
        const ptr = e.input(b.length);
        b.copy(buf(ptr, b.length));
        e.action();
        assert.ok(!reply.error, reply.error);
        return reply;
    }
    return { act, saved: () => JSON.parse(save) };
}

function rectalCase() {
    const engine = boot();
    const fullCatalog = engine.act({kind:'view'});
    const catalog = fullCatalog.cases;
    for (let j = 0; j < 200; j++) {
        const g = engine.act({kind:'start',mode:'campaign',department:'oncology',difficulty:'normal',level:1});
        const i = g.patients.findIndex(p => catalog[p.case].id === 'onc_rectal_01' && p.status === 'active');
        if (i >= 0) {
            const c = catalog[g.patients[i].case];
            const before = engine.act({kind:'diagnosis',i,choices:[c.correctDiagnosisId]});
            return {engine, i, before, fullCatalog};
        }
    }
    throw new Error('deterministic rectal fixture did not arrive');
}

// Render the actual completed/current patient view through the production
// review and complete-chart note functions, with no synthetic therapy ledger.
function reviewProjection(catalog, current, i) {
    const ui = vm.createContext({
        view:{...catalog, ...current},
        index:i, container:{innerHTML:'',querySelectorAll:()=>[]},
        document:{getElementById:()=>null}, portrait:()=>'', coinIcon:()=>'',
    });
    for (const script of ['web/state/view-state.js','web/ui/presentation.js',
        'web/ui/patient-details.js','web/ui/dialogs.js','web/ui/shift-review.js']) {
        vm.runInContext(fs.readFileSync(path.join(root,script),'utf8'),ui,{filename:script});
    }
    const before = JSON.stringify(ui.view);
    const rendered = vm.runInContext(`
        snapshot=view; DRUGS=view.drugs; DEVICES=view.devices; DEPARTMENTS=view.departments;
        SURGERIES=view.surgeries; ABBREV_TIPS=view.abbreviations;
        gameState.department=view.department; gameState.settings=view.settings;
        gameState.patients=view.patients.map(patientView);
        const selected=gameState.patients[index];
        gameState.reviewPatientUid=selected.uid;
        renderShiftReviewScreen(container);
        ({review:container.innerHTML, chart:renderVisitSupplement(selected)});
    `,ui);
    assert.equal(JSON.stringify(ui.view),before,'rendering cannot change the clinical snapshot');
    const row = rendered.review.match(/<strong>治疗用药<\/strong>([^<]*)<\/div>/)?.[1];
    assert.notEqual(row,undefined,'actual review row missing');
    return {row, review:rendered.review, chart:rendered.chart};
}

for (const [choices, points, coins, correct, harmful, reasons] of [
    [['no_drug'],45,29,1,0,[['治疗好转 · 70 分',20],['有效处置',9]]],
    [['loperamide'],0,0,0,0,[]],
    [['no_drug','loperamide'],35,26,1,1,[['治疗好转 · 60 分',20],['有效处置',9],['多余治疗 × 1',-3]]]
]) {
    const {engine, i, before, fullCatalog} = rectalCase();
    assert.equal(before.doctor.pending_diagnosis,15);
    const noOrders = reviewProjection(fullCatalog,before,i);
    assert.equal(noOrders.row,'无','no treatment submitted');
    const after = engine.act({kind:'drug',i,choices});
    const p = after.patients[i];
    assert.deepEqual([p.settled_score, after.coins - before.coins, after.stats.correct_treatments,
        p.harmful], [points,coins + (correct ? 15 : 0),correct,harmful], choices.join('+'));
    assert.equal(after.doctor.pending_diagnosis ?? 0,correct ? 0 : 15);
    if (correct) reasons.unshift(['诊断奖励 · 暂存结算',15]);
    if (correct) {
        const notice = after.notice_log.at(-1).text;
        assert.match(notice, /暂不开药方案已选/);
        assert.equal(notice.includes('处方包含不适用或存在风险'), harmful > 0);
    }
    const added = after.doctor.entries.slice(before.doctor.entries.length);
    assert.deepEqual(engine.saved().doctor.entries, after.doctor.entries);
    assert.deepEqual(added.map(e => [e.reason,e.delta]), reasons, choices.join('+'));
    const beforeRender = JSON.stringify(engine.saved());
    const displayed = reviewProjection(fullCatalog,after,i);
    const med = fullCatalog.drugs.find(d=>d.id==='loperamide');
    const medLabel = med.prescribingLabels?.oncology || med.displayName;
    const expected = choices.includes('no_drug')
        ? (choices.length === 1 ? '暂不开药' : '暂不开药；另选：'+medLabel)
        : medLabel;
    assert.equal(displayed.row,expected,'onc_rectal_01 real submitted '+choices.join('+'));
    if (choices.includes('no_drug')) {
        assert.match(displayed.chart,/<h4>用药<\/h4><p>暂不开药/);
        assert.match(displayed.review,/暂不开药方案已选/);
        if(choices.length>1) {
            assert(displayed.chart.includes(medLabel),'the complete chart retains the selected risk medicine');
            assert.match(displayed.review, /有效处置/);
            assert.match(displayed.review, /多余治疗 × 1/);
        }
    }
    assert.equal(JSON.stringify(engine.saved()),beforeRender,'review must not modify the actual game save');
    if (choices.length>1) {
        // The real post-discharge report is the other source of effective
        // orders. It must preserve the exact same submitted orders in review.
        const discharged = engine.act({kind:'discharge',i});
        const report = discharged.patients[i].report;
        assert.equal(discharged.patients[i].status,'discharged');
        assert.deepEqual([...report.finalDrugs].sort(), [...choices].sort());
        const savedDischarge = JSON.stringify(engine.saved());
        const finalDisplay = reviewProjection(fullCatalog,discharged,i);
        assert.equal(finalDisplay.row,expected,'actual discharge receipt mixed orders');
        assert.match(finalDisplay.chart,/<h4>用药<\/h4><p>暂不开药/);
        assert(finalDisplay.chart.includes(medLabel));
        assert.equal(JSON.stringify(engine.saved()),savedDischarge,'review must not change the stored discharge');
    }
}
// A mistaken diagnosis retains all existing amounts, including the historically
// paid five-coin entry for the mixed submission. The label alone follows the
// matched disposition rather than the extra medication.
for (const [choices, points, harmful, reasons] of [
    [['no_drug'],30,0,[['治疗好转 · 30 分',6]]],
    [['no_drug','loperamide'],20,1,[['治疗好转 · 20 分',4],['有效处置',5],['多余治疗 × 1',-3]]]
]) {
    const {engine,i} = rectalCase();
    const b = engine.act({kind:'view'});
    const wrong = b.options[i].diagnosis.find(x => x.id !== b.patients[i].diagnosis).id;
    const before = engine.act({kind:'diagnosis',i,choices:[wrong]});
    const after = engine.act({kind:'drug',i,choices});
    assert.deepEqual([after.patients[i].settled_score, after.coins-before.coins,
        after.stats.correct_treatments, after.patients[i].harmful], [points,6,0,harmful]);
    assert.deepEqual(after.doctor.entries.slice(before.doctor.entries.length).map(e=>[e.reason,e.delta]), reasons);
}
console.log('Treatment ledger/review: matched no-drug disposition, actual selected orders, discharge, points, risk and coin controls passed.');
