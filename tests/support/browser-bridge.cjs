// Node-only adapter running the actual web/runtime/bootstrap.js and shipped embedded WASM.
// It does NOT model all browser API behavior: cross-page/DOM tests still use
// real Chromium, and browser-save-conflict has its own explicit lock contract.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { webcrypto } = require('node:crypto');
const { repoRoot } = require('./wasm.cjs');
const { runClassicGroup } = require('./web-script-order.cjs');

function createBrowserBridgeHarness({root=repoRoot, storage=new Map(), writeSave=(k,v)=>storage.set(k,v)}={}) {
    const read=file=>fs.readFileSync(path.join(root,file),'utf8');
    const window = { addEventListener() {}, visualViewport: null, innerWidth: 1366 };
    const document = {
        documentElement: {style: {setProperty() {}}, classList: {toggle() {}}},
        elementFromPoint: () => null,
        querySelector: () => null
    };
    const localStorage = {
        get length() { return storage.size; },
        key: index => [...storage.keys()][index] ?? null,
        getItem: k => storage.get(k) ?? null,
        setItem: writeSave,
        removeItem: k => storage.delete(k)
    };
    const context = vm.createContext({
        window, document, localStorage, navigator: {locks: {request: (_name, _options, callback) => Promise.resolve().then(callback)}}, WebAssembly, TextEncoder, TextDecoder, Uint8Array, atob, Blob, Response, DecompressionStream,
        crypto: webcrypto
    });
    vm.runInContext(read('web/generated/engine.js'), context, {filename: 'web/generated/engine.js'});
    runClassicGroup(context,'runtime',{projectRoot:root});
    return a => window.__TAURI__.core.invoke('action', {a});
}

module.exports = {createBrowserBridgeHarness};
