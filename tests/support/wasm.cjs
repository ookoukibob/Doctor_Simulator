// Test-only adapter for the shipped WASM ABI. Never imports production rule logic.
// Each instance has its own Game, random stream, response buffer and storage.
'use strict';
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { resolve } = require('node:path');
const { gunzipSync } = require('node:zlib');
const { createHash, randomFillSync } = require('node:crypto');

const repoRoot = resolve(__dirname, '../..');
const SAVE_KEY = 'com.antares.clinic-in-session.web.demo-v1';
function loadWasmBundle(bundle = resolve(repoRoot, 'web/generated/engine.js')) {
    const source = readFileSync(bundle, 'utf8');
    const packed = source.match(/\bconst data\s*=\s*"([A-Za-z0-9+/=]+)"/);
    assert(packed, 'missing embedded WASM payload: ' + bundle);
    const bytes = gunzipSync(Buffer.from(packed[1], 'base64'));
    return {bytes, sha256:createHash('sha256').update(bytes).digest('hex'), module:new WebAssembly.Module(bytes)};
}

// The published specialty manifest is the single authority for data paths.
// A human-readable directory (e.g. otorhinolaryngology) need not equal its ID.
function readDepartmentJson(departmentId, file) {
    const database = resolve(repoRoot,'database');
    const { departments } = JSON.parse(readFileSync(resolve(database,'manifests/specialties.json'),'utf8'));
    const entry = departments.find(department => department.id === departmentId);
    assert(entry, 'unregistered specialty: ' + departmentId);
    assert(['cases.json','drugs.json','exams.json'].includes(file), 'unknown specialty source: ' + file);
    return JSON.parse(readFileSync(resolve(database,entry.directory,file),'utf8'));
}

function seededRandom(seed) {
    let state = seed | 0;
    return bytes => {
        for (let i=0;i<bytes.length;i++) {
            state ^= state << 13; state ^= state >>> 17; state ^= state << 5;
            bytes[i] = state & 255;
        }
    };
}

function createWasmHarness({
    bundle, artifact = loadWasmBundle(bundle), seed, randomBytes,
    storage = new Map(), saveKey = SAVE_KEY, persist = () => true,
} = {}) {
    assert(storage instanceof Map, 'test storage must be an explicit Map');
    assert(!(randomBytes && seed !== undefined), 'choose a seed or a byte source');
    const fill = randomBytes || (seed === undefined ? randomFillSync : seededRandom(seed));
    let engine, response, rawReply = null, replyBytes = 0, writes = 0;
    const memory = (p,n) => Buffer.from(engine.memory.buffer,p,n);
    engine = new WebAssembly.Instance(artifact.module, {browser:{
        random_bytes(p,n) { fill(new Uint8Array(engine.memory.buffer,p,n)); },
        reply(p,n) {
            rawReply = memory(p,n).toString('utf8');
            response = JSON.parse(rawReply);
            replyBytes = n;
        },
        persist(p,n) {
            const next = memory(p,n).toString('utf8');
            if (!persist(next,storage.get(saveKey) ?? null)) return false;
            storage.set(saveKey,next);
            writes++;
            return true;
        },
    }}).exports;

    function inputRaw(text) {
        const bytes = Buffer.from(text,'utf8'), ptr = engine.input(bytes.length);
        new Uint8Array(engine.memory.buffer,ptr,bytes.length).set(bytes);
        response = null;
        rawReply = null;
        replyBytes = 0;
    }
    function submit(action) {
        inputRaw(JSON.stringify(action));
        engine.action();
        assert(response,'engine action produced no reply');
        return response;
    }
    function act(action) {
        const result = submit(action);
        assert(!result.error, result.error);
        return result;
    }
    function restore(value) {
        inputRaw(typeof value === 'string' ? value : JSON.stringify(value));
        assert(engine.restore(), response?.error || 'restore failed');
        return response;
    }
    return {
        submit, act, restore, view:()=>act({kind:'view'}),
        get saved(){ return storage.get(saveKey) ?? null; },
        get writes(){ return writes; },
        get replyBytes(){ return replyBytes; },
        get memoryCapacity(){ return engine.memory.buffer.byteLength; },
        get lastResponse(){ return response; },
        get rawReply(){ return rawReply; },
    };
}
module.exports = {repoRoot,SAVE_KEY,loadWasmBundle,createWasmHarness,seededRandom,readDepartmentJson};
