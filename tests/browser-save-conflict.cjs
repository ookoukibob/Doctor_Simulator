// Exercise the browser save callback without a real browser or compiled WASM.
const fs = require('node:fs');
const vm = require('node:vm');
const assert = require('node:assert/strict');

const KEY = 'com.antares.clinic-in-session.web.demo-v1';
const BACKUP_KEY = `${KEY}.before-case-index-v1.bak`;
const source = fs.readFileSync(require.resolve('../browser.js'), 'utf8');
const entry = source.indexOf('\nasync function applyBrowserWindow');
assert(entry > 0, 'browser engine bootstrap should remain at the top of browser.js');

async function harness(initialSave, skipped = null) {
    const storage = new Map();
    if (initialSave !== null) storage.set(KEY, initialSave);
    const localStorage = {
        getItem(key) { return storage.has(key) ? storage.get(key) : null; },
        setItem(key, value) { storage.set(key, String(value)); }
    };
    const memory = new WebAssembly.Memory({initial: 1});
    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    let imports;
    let offset = 8;
    let lastInput;
    let revision = 0;
    const engine = {
        memory,
        input(length) {
            const ptr = offset;
            offset += Math.max(length, 1) + 8;
            const needed = ptr + length;
            if (needed > memory.buffer.byteLength) {
                memory.grow(Math.ceil((needed - memory.buffer.byteLength) / 65536));
            }
            lastInput = {ptr, length};
            return ptr;
        },
        restore() {
            const bytes = encoder.encode(JSON.stringify({skipped, error: null}));
            const ptr = engine.input(bytes.length);
            new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
            imports.browser.reply(ptr, bytes.length);
            return true;
        },
        action() {
            const action = JSON.parse(decoder.decode(
                new Uint8Array(memory.buffer, lastInput.ptr, lastInput.length)));
            let result;
            if (action.kind === 'view') {
                result = {
                    cases: [], departments: [], drugs: [], devices: [],
                    surgeries: [], abbreviations: [], phase: 'menu'
                };
            } else {
                const bytes = encoder.encode(JSON.stringify({
                    case_index_version: 1, revision: ++revision
                }));
                const ptr = engine.input(bytes.length);
                new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
                const saved = imports.browser.persist(ptr, bytes.length);
                result = saved ? {phase: 'game'} : {error: 'save rejected'};
            }
            const bytes = encoder.encode(JSON.stringify(result));
            const ptr = engine.input(bytes.length);
            new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
            imports.browser.reply(ptr, bytes.length);
        }
    };
    const fakeWebAssembly = {
        Memory: WebAssembly.Memory,
        instantiate: async (_bytes, importsObject) => {
            imports = importsObject;
            return {instance: {exports: engine}};
        }
    };
    const context = vm.createContext({
        WebAssembly: fakeWebAssembly,
        TextEncoder,
        TextDecoder,
        Uint8Array,
        localStorage,
        clinicWasmBytes: async () => new Uint8Array()
    });
    vm.runInContext(source.slice(0, entry), context, {filename: 'browser.js'});
    return {dispatch: await context.createClinicEngine(), storage};
}

(async () => {
    const initial = JSON.stringify({case_index_version: 1, revision: 0});

    // A valid save must be protected too, not only saves undergoing migration.
    {
        const h = await harness(initial);
        await h.dispatch({kind: 'view'});
        const otherTab = JSON.stringify({case_index_version: 1, revision: 1, owner: 'other-tab'});
        h.storage.set(KEY, otherTab);
        await assert.rejects(h.dispatch({kind: 'advance'}), /存档已在其他页面更新/);
        assert.equal(h.storage.get(KEY), otherTab, 'stale tab must not overwrite newer progress');
    }

    // A new game must notice if another tab creates the first save after startup.
    {
        const h = await harness(null);
        await h.dispatch({kind: 'view'});
        const otherTab = JSON.stringify({case_index_version: 1, revision: 1, owner: 'other-tab'});
        h.storage.set(KEY, otherTab);
        await assert.rejects(h.dispatch({kind: 'advance'}), /存档已在其他页面更新/);
        assert.equal(h.storage.get(KEY), otherTab);
    }

    // The baseline must advance after a successful save so normal consecutive saves work.
    {
        const h = await harness(initial);
        await h.dispatch({kind: 'view'});
        await h.dispatch({kind: 'advance'});
        const first = h.storage.get(KEY);
        await h.dispatch({kind: 'advance'});
        const second = h.storage.get(KEY);
        assert.notEqual(first, second);
        assert.equal(JSON.parse(second).revision, 2);
    }

    // Migration keeps its one-time backup without replacing it on later saves.
    {
        const h = await harness(initial, 1);
        await h.dispatch({kind: 'view'});
        await h.dispatch({kind: 'advance'});
        assert.equal(h.storage.get(BACKUP_KEY), initial);
        await h.dispatch({kind: 'advance'});
        assert.equal(h.storage.get(BACKUP_KEY), initial);
    }

    console.log('Browser save concurrency and migration backup checks passed.');
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
