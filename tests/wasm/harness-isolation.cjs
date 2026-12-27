// Contracts for the test harness itself. Real embedded WASM, isolated saves.
'use strict';
const assert = require('node:assert/strict');
const { test } = require('node:test');
const { loadWasmBundle, createWasmHarness, readDepartmentJson } = require('../support/wasm.cjs');

const start = {kind:'start', department:'psychiatry', mode:'endless', difficulty:'hard', level:1};

test('same seed reproduces the same full opening in independent WASM instances', () => {
    const artifact = loadWasmBundle();
    const a = createWasmHarness({artifact,seed:12345});
    const b = createWasmHarness({artifact,seed:12345});
    const initial = a.act(start);
    assert.deepEqual(b.act(start),initial);
    assert.equal(a.saved,b.saved);
    const before = b.saved;
    assert.equal(initial.settings.hintsEnabled,true);
    const settings = {...initial.settings,hintsEnabled:false};
    a.act({kind:'settings',settings});
    assert.notEqual(a.saved,b.saved);
    assert.equal(b.saved,before);
    assert.equal(b.view().settings.hintsEnabled,true);
    assert.equal(a.view().settings.hintsEnabled,false);
    // Rust and JS may stringify integral floating-point values differently.
    assert.equal(a.replyBytes,Buffer.byteLength(a.rawReply));
    assert.deepEqual(JSON.parse(a.rawReply),a.lastResponse);
    assert(a.memoryCapacity > 0);
});

test('explicit raw restore uses exact bytes, rejected saves are atomic', () => {
    let deny = false;
    const a = createWasmHarness({seed:12345,persist:()=>!deny});
    a.act(start);
    const before = a.saved, view = a.view(), writes = a.writes;
    // Valid settings change rejected by our deliberately failing storage.
    deny = true;
    const response = a.submit({kind:'settings',settings:{...view.settings,hintsEnabled:false}});
    assert(response.error);
    assert.equal(a.saved,before);
    assert.equal(a.writes,writes);
    assert.deepEqual(a.view(),view);
    deny = false;
    assert.equal(a.restore(before).skipped,null);
    assert.equal(a.view().now,view.now);
    assert.equal(a.view().settings.hintsEnabled,true);
    const invalid = a.submit({kind:'not_a_valid_action',i:999});
    assert(invalid.error);
    assert.equal(a.saved,before);
    assert.equal(a.writes,writes);
});

test('storage sharing requires an explicit Map and does not share live Game', () => {
    const storage = new Map();
    const a = createWasmHarness({seed:9,storage});
    const b = createWasmHarness({seed:10,storage});
    assert.equal(a.saved,null);
    assert.equal(b.saved,null);
    a.act(start);
    assert.equal(a.saved,b.saved);
    assert.notEqual(b.view().phase,'game');
    b.restore(b.saved);
    assert.equal(b.view().phase,'game');
    assert.equal(b.writes,0);
});

test('custom random byte source is local to the harness', () => {
    const fill = bytes => bytes.fill(21);
    const a = createWasmHarness({randomBytes:fill});
    const b = createWasmHarness({randomBytes:fill});
    assert.deepEqual(a.act(start),b.act(start));
    assert.equal(a.saved,b.saved);
});

test('Node-only bridge adapter isolates its default storage too', async () => {
    const {createBrowserBridgeHarness} = require('../support/browser-bridge.cjs');
    const a = createBrowserBridgeHarness(), b = createBrowserBridgeHarness();
    assert.equal((await a({kind:'start', ...start})).phase,'game');
    assert.equal((await b({kind:'view'})).phase,'menu');
});

// Directory names are human-readable, not internal department IDs.
test('specialty source fixture resolves registered paths rather than assuming ID equals directory', () => {
    const cases = readDepartmentJson('ent','cases.json');
    assert(cases.length > 0);
    assert(cases.every(c => c.department === 'ent'));
    const catalog = createWasmHarness({seed:42}).view();
    assert.deepEqual(cases,catalog.cases.filter(c => c.department === 'ent'));
    assert.throws(() => readDepartmentJson('nonexistent_department','cases.json'), /unregistered specialty/);
});
