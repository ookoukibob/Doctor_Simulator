'use strict';
// Independent real-module checks, not a parser that accepts metadata alone.
const assert = require('node:assert/strict');
const {readFileSync} = require('node:fs');
const {repoRoot,loadWasmBundle,createWasmHarness} = require('../tests/support/wasm.cjs');
const {resolve} = require('node:path');

function verify(file,source) {
    const artifact=loadWasmBundle(file);
    const {module}=artifact;
    const imports=WebAssembly.Module.imports(module).map(x=>[x.module,x.name,x.kind].join(':')).sort();
    const exports=WebAssembly.Module.exports(module).map(x=>[x.name,x.kind].join(':')).sort();
    assert.deepEqual(imports,['browser:persist:function','browser:random_bytes:function','browser:reply:function']);
    assert.deepEqual(exports,['__getrandom_custom:function','action:function','input:function',
        'memory:memory','restore:function']);
    const tags=WebAssembly.Module.customSections(module,'.custom_section.clinic_build_input');
    assert.equal(tags.length,1,'compiled source sections');
    assert.equal(tags[0].byteLength,64,'compiled source tag length');
    assert.equal(Buffer.from(tags[0]).toString('ascii'),source,'compiled source tag');

    const harness=createWasmHarness({artifact,seed:21});
    const expected=JSON.parse(readFileSync(resolve(repoRoot,'database/manifests/case-index.json'),'utf8'))
        .map(row=>row[0]);
    assert.deepEqual(harness.view().cases.map(c=>c.id),expected,'actual case catalogue');
    const started=harness.act({kind:'start',department:'psychiatry',difficulty:'easy',level:1,mode:'endless'});
    assert.equal(started.phase,'game');
    assert(harness.saved && harness.writes>0,'actual start must persist');
    const restored=createWasmHarness({artifact,seed:21});
    restored.restore(harness.saved);
    const view=restored.view();
    assert.equal(view.now,started.now);
    assert.equal(view.department,started.department);
    assert.deepEqual(view.patients,started.patients,'actual persisted patient round trip');
    console.log('WASM ABI: 3 imports, 5 exports, compiled source and real view/start/restore verified');
}

try {
    if (!process.argv[2] || !/^[0-9a-f]{64}$/.test(process.argv[3]||''))
        throw Error('usage: verify-engine-abi.cjs bundle.js source-sha256');
    verify(process.argv[2],process.argv[3]);
} catch (error) {
    console.error('WASM ABI verification failed:',error.message);
    process.exitCode=1;
}
