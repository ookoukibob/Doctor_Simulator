// Regression contracts for the actual shipped bundle, fixed RNG for the original audit replay.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const assert = require('node:assert/strict');

const packed = fs.readFileSync(path.join(__dirname, '../../web/generated/engine.js'), 'utf8');
const mod = new WebAssembly.Module(zlib.gunzipSync(Buffer.from(packed.match(/const data = "([^"]+)"/)[1], 'base64')));
function boot() {
    let e, result, save;
    const bytes = (p, l) => Buffer.from(e.memory.buffer, p, l);
    e = new WebAssembly.Instance(mod, {browser: {
        random_bytes(p, l) { bytes(p, l).fill(21); },
        persist(p, l) { save = bytes(p, l).toString(); return true; },
        reply(p, l) { result = JSON.parse(bytes(p, l).toString()); },
    }}).exports;
    function input(json) {
        const b = Buffer.from(json);
        const p = e.input(b.length);
        b.copy(bytes(p, b.length));
    }
    const act = (kind, i=0, choices=[], extra={}) => {
        input(JSON.stringify({kind, i, choices, ...extra}));
        e.action();
        assert(!result.error, result.error);
        return result;
    };
    const start = (difficulty, level=1) => act('start', 0, [], {
        mode: 'campaign', department: 'psychiatry', difficulty, level
    });
    const restore = () => {
        input(save);
        assert(e.restore(), result.error);
        return act('view');
    };
    return {act, start, restore, get save() {return JSON.parse(save);}};
}

function auditReplay() {
    const e = boot();
    e.act('view');
    e.start('normal');
    e.act('exam', 0, ['tsh']);
    e.act('finish');
    e.restore();
    return e;
}
{
    const e = auditReplay();
    let before = e.start('easy');
    assert.equal(before.settings.hintsEnabled,true,'default hints must remain enabled');
    assert.equal(before.used_hints,true,'default-enabled hints lock the shift score discount');
    for (let k=0; k<8; k++) before=e.act('standby_until_event');
    assert.deepEqual([before.now,before.rating,before.score,before.patients.findIndex(p=>p.slot==='op-01'),before.patients.filter(p=>p.status==='waiting').length],[950,59,677,0,1]);
    const final=e.act('discharge',0);
    assert.deepEqual([final.now,final.rating,final.score,final.patients.findIndex(p=>p.slot==='op-01'),final.patients.filter(p=>p.status==='waiting').length],[950,48,625,9,0]);
    const receipt=final.patients[0].report.receipt;
    assert.deepEqual([receipt.ratingBefore,receipt.scoreBefore,receipt.ratingAfter,receipt.scoreAfter,receipt.ratingNet,receipt.scoreNet],[59,677,48,625,-11,-52],'direct discharge receipt must settle after the same-time bed is assigned');
    const notice=final.notice_log.find(n=>n.patient===0 && n.kind==='followup');
    assert(notice.text.endsWith('当班净变化 -11 · 总分 -52'),notice.text);
    assert(e.save.notices.some(n=>n.endsWith('当班净变化 -11 · 总分 -52')));
    assert.deepEqual(e.restore().patients[0].report.receipt,receipt);
    console.log('PASS same-time bed assignment receipt agrees with final rating/score: 48 / 625');
}

{
    const e=boot();
    e.start('normal');
    const exam=e.act('exam',0,['tsh']);
    assert.deepEqual(exam.patients[0].pending_exams,[{due_at:496,id:'tsh'}]);
    const final=e.act('finish'), saved=e.save;
    const readback=e.restore();
    const state=v=>[v.now,v.phase,v.patients[0].status,v.patients[0].slot,v.patients[0].pending_exams,v.patients[0].exam_returning,v.patients[0].exams];
    assert.equal(final.phase,'handoff');
    assert.equal(final.now,480);
    assert.equal(final.patients[0].status,'examining');
    assert.deepEqual(final.patients[0].pending_exams,[]);
    assert.equal(final.patients[0].exam_returning,false);
    assert.deepEqual(state(readback),state(final),'historical early handoff must not pretend canceled exams returned');
    assert.deepEqual(readback.stats,final.stats);
    assert.deepEqual(e.save,saved,'readback must not overwrite the original save');
    const retried=e.act('retry');
    assert.equal(retried.phase,'game');
    assert(retried.patients.every(p=>!p.carried&&!p.exam_returning&&!p.pending_exams.length));
    console.log('PASS early handoff cancelled exam snapshot unchanged after restore, clean retry');
}
