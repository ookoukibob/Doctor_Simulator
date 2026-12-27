// Observation-only baseline for a fixed legal sequence, not an oracle that
// blesses historical bugs. Output is reproducible JSON; does not use real saves.
'use strict';
const assert = require('node:assert/strict');
const {createHash} = require('node:crypto');
const {readFileSync} = require('node:fs');
const {resolve} = require('node:path');
const {parseArgs} = require('node:util');
const {repoRoot,loadWasmBundle,createWasmHarness,readDepartmentJson} = require('../support/wasm.cjs');
const {values:flags} = parseArgs({options:{bundle:{type:'string'},json:{type:'string'}}});
const artifact=loadWasmBundle(flags.bundle || resolve(repoRoot,'web/generated/engine.js'));
const hash = data => createHash('sha256').update(data).digest('hex');
const readJson = p=>JSON.parse(readFileSync(resolve(repoRoot,'database',p),'utf8'));

function observe() {
    const harness=createWasmHarness({artifact,randomBytes:bytes=>bytes.fill(21)});
    const catalog=harness.view(), entryIds=readJson('manifests/case-index.json');
    const cases=new Map(catalog.departments.flatMap(d=>readDepartmentJson(d.id,'cases.json')).map(c=>[c.id,c]));
    assert.deepEqual(catalog.cases,entryIds.map(([id])=>cases.get(id)));
    const initial={replyBytes:harness.replyBytes,memoryCapacity:harness.memoryCapacity};
    const history=[];
    function run(action) {
        const view=harness.act(action), options=view.options || [];
        const patients=(view.patients || []).map((p,i)=>({
            i,case:catalog.cases[p.case]?.id,status:p.status,slot:p.slot,
            critical:p.critical,countdown:p.countdown,settled_score:p.settled_score,
            pending_exams:p.pending_exams,exam_returning:p.exam_returning,
            referral_returning:p.referral_returning,ward_plan_due_at:p.ward_plan_due_at,
        }));
        history.push({
            action,now:view.now,phase:view.phase,rating:view.rating,score:view.score,coins:view.coins,
            stats:view.stats,patients,noticeLog:view.notice_log,
            replyBytes:harness.replyBytes,optionsBytes:Buffer.byteLength(JSON.stringify(options)),
            nonActiveOptionsBytes:Buffer.byteLength(JSON.stringify(options.filter((_,i)=>view.patients[i]?.status!=='active'))),
            saveBytes:Buffer.byteLength(harness.saved ?? ''),saveSha256:hash(harness.saved ?? ''),
            replySha256:hash(harness.rawReply),memoryCapacity:harness.memoryCapacity,
        });
        return view;
    }
    let view=run({kind:'start',department:'psychiatry',difficulty:'easy',level:2,mode:'endless'});
    for(let j=0;j<50&&view.phase==='game';j++) view=run({kind:'standby_until_event'});
    assert.notEqual(view.phase,'game','fixed sequence failed to reach its terminal state');
    return {initial,history,catalogueSize:catalog.cases.length};
}
const first=observe(), second=observe();
assert.deepEqual(first,second,'fixed-sequence evidence must be reproducible');
const result={wasmSha256:artifact.sha256,random:'all 21 bytes',scope:'synthetic deterministic wait-only sequence; not a full active playtest', ...first};
const json=JSON.stringify(result,null,2)+'\n';
if(flags.json)require('node:fs').writeFileSync(flags.json,json);
else process.stdout.write(json);
