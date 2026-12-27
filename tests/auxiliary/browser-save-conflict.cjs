// Exercise the browser save callback without a real browser or compiled WASM.
const vm = require('node:vm');
const assert = require('node:assert/strict');

const KEY = 'com.antares.clinic-in-session.web.demo-v1';
const BACKUP_KEY = `${KEY}.before-case-index-v1.bak`;
const {runClassicGroup} = require('../support/web-script-order.cjs');

function createLockManager(requests = []) {
    const tails = new Map();
    return {
        request(name, options, callback) {
            requests.push([name, options?.mode || 'exclusive']);
            if (typeof options === 'function') callback = options;
            const previous = tails.get(name) || Promise.resolve();
            let release;
            const current = new Promise(resolve => { release = resolve; });
            const tail = previous.then(() => current);
            tails.set(name, tail);
            return previous.then(callback).finally(() => {
                release();
                if (tails.get(name) === tail) tails.delete(name);
            });
        }
    };
}

async function harness(initialSave, skipped = null, shared = {}) {
    const storage = shared.storage || new Map();
    if (initialSave !== null && !storage.has(KEY)) storage.set(KEY, initialSave);
    const localStorage = {
        get length() { return storage.size; },
        key(index) { return [...storage.keys()][index] ?? null; },
        getItem(key) {
            if (shared.denyRead) throw new DOMException('blocked', 'SecurityError');
            return storage.has(key) ? storage.get(key) : null;
        },
        setItem(key, value) {
            shared.writes?.push(key);
            if (shared.denyWrite === key) throw new DOMException('full','QuotaExceededError');
            storage.set(key, String(value));
        }
    };
    const memory = new WebAssembly.Memory({initial: 1});
    const encoder = new TextEncoder();
    const decoder = new TextDecoder();
    let imports;
    let offset = 8;
    let lastInput;
    let revision = 0, tutorial = false, phase = 'menu';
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
            const save = JSON.parse(decoder.decode(new Uint8Array(memory.buffer, lastInput.ptr, lastInput.length)));
            if (!shared.restoreFailure) {
                revision = save.revision;
                tutorial = !!save.tutorial;
                phase = save.phase || 'menu';
            }
            const reply = shared.restoreFailure ? {error:'unreadable'} : {skipped};
            const bytes = encoder.encode(JSON.stringify(reply));
            const ptr = engine.input(bytes.length);
            new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
            imports.browser.reply(ptr, bytes.length);
            return !shared.restoreFailure;
        },
        action() {
            const action = JSON.parse(decoder.decode(
                new Uint8Array(memory.buffer, lastInput.ptr, lastInput.length)));
            const render = () => ({
                cases: [], departments: [], drugs: [], devices: [],
                surgeries: [], abbreviations: [], phase, revision, tutorial, settings:{}
            });
            let result;
            if (action.kind === 'view') result = render();
            else {
                const nextTutorial = action.kind === 'tutorial' ? action.enabled : tutorial;
                const bytes = encoder.encode(JSON.stringify({
                    case_index_version: 1, revision: revision + 1, tutorial: nextTutorial, phase:'game'
                }));
                const ptr = engine.input(bytes.length);
                new Uint8Array(memory.buffer, ptr, bytes.length).set(bytes);
                const saved = imports.browser.persist(ptr, bytes.length);
                // Rust commits the trial state only when persist succeeds.
                if (saved) {
                    revision++; tutorial = nextTutorial; phase='game';
                }
                result = saved ? render() : {error: 'save rejected'};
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
    const navigator = shared.withoutLocks ? {} : {locks: shared.locks || createLockManager()};
    const window = {navigator, addEventListener(){}, innerHeight:900};
    const document = {documentElement:{style:{setProperty(){}},classList:{toggle(){}}}, querySelector(){return null;}, getElementById(){return null;}, addEventListener(){}};
    const context = vm.createContext({
        WebAssembly: fakeWebAssembly,
        TextEncoder,
        TextDecoder,
        Uint8Array,
        localStorage,
        navigator, window, document,
        Date: class extends Date {static now(){return shared.now ?? Date.now();}},
        clinicWasmBytes: async () => new Uint8Array()
    });
    runClassicGroup(context, 'runtime');
    return {dispatch: a => window.__TAURI__.core.invoke('action', {a}), storage, context};
}

// Execute the actual UI bridge boot and continuation over the save adapter;
// replace presentation only, not dispatch(), resumeActiveRun() or setTutorial().
async function boot(h) {
    const errors = [], modals = [];
    Object.assign(h.context, {
        console:{error:e=>errors.push(String(e))},
        showModal:(title,body)=>modals.push([title,body]),
        closeModal:()=>{}, renderScreen:()=>{}, renderHUD:()=>{},
        collectFeedback:()=>{}, escapeHtml:String
    });
    runClassicGroup(h.context, 'state', {afterEntry:`
        // replace unrelated UI/notification rendering before startup's async callback
        syncView = view => { snapshot = view; gameState.caseDataLoaded = true; };
        resetPanels = () => {};
        loadPreferences = () => {};
        publishNotices = () => {};
    `});
    // Wait for initial view AND anything it enqueued. Waiting for just one
    // promise would miss the unwanted implicit tutorial persist.
    await vm.runInContext('(async () => { await sequence; await sequence; })()',h.context);
    return {errors,modals,resume:async()=> {
        await vm.runInContext('resumeActiveRun()',h.context);
        await vm.runInContext('sequence',h.context);
        return vm.runInContext('gameState.screen',h.context);
    }};
}

const deadline = setTimeout(() => { console.error('Timed out: nested save lock or unresolved action'); process.exit(1); }, 5000);
(async () => {
    const initial = JSON.stringify({case_index_version: 1, revision: 0});

    // Exercise the public adapter as well as the engine. An extra outer lock
    // would deadlock when it nests the same origin-wide lock below it.
    {
        const calls = [], writes = [];
        const h = await harness(initial, null, {locks:createLockManager(calls), writes});
        await h.dispatch({kind:'view'});
        assert.deepEqual(calls, []); assert.deepEqual(writes, []);
        await h.dispatch({kind:'advance'});
        assert.deepEqual(calls, [['clinic-save','exclusive']], 'one interoperable lock per action');
        assert.deepEqual(writes, [KEY]);
    }
    // A saved tutorial does not grant permission to modify it when a tab boots.
    {
        const lesson=JSON.stringify({case_index_version:1,revision:7,phase:'game',tutorial:true});
        const calls=[], writes=[], storage=new Map([[KEY,lesson]]);
        const shared={storage,locks:createLockManager(calls),writes};
        const first=await harness(null,null,shared), second=await harness(null,null,shared);
        const tabs=await Promise.all([boot(first),boot(second)]);
        const readonly=await boot(await harness(null,null,{...shared,withoutLocks:true}));
        for (const tab of [...tabs,readonly]) {
            assert.deepEqual(tab.errors,[]);
            assert.deepEqual(tab.modals,[]);
        }
        assert.equal(storage.get(KEY),lesson,'boot does not end a persisted tutorial');
        assert.deepEqual(calls,[],'boot needs no write lock');
        assert.deepEqual(writes,[],'boot writes nothing');

        // User explicitly continuing a normal shift may choose to end that
        // tutorial. A failed explicit write must stay on the menu and leave
        // the saved tutorial untouched, rather than using tutorial hints.
        assert.equal(await readonly.resume(),'menu');
        assert.equal(storage.get(KEY),lesson);
        assert.equal(readonly.modals.length,1);
        assert.equal(await tabs[0].resume(),'game');
        assert.equal(JSON.parse(storage.get(KEY)).tutorial,false);
        assert.deepEqual(calls,[['clinic-save','exclusive']]);
    }
    // Denied reads surface, failed writes do not move baseline, and a retry can commit.
    {
        const shared = {denyRead:true};
        const denied = await harness(initial, null, shared);
        await assert.rejects(denied.dispatch({kind:'view'}), {name:'SecurityError'});
        shared.denyRead = false;
        const tab = await harness(initial, null, shared);
        await tab.dispatch({kind:'view'});
        shared.denyWrite = KEY;
        await assert.rejects(tab.dispatch({kind:'advance'}));
        assert.equal(tab.storage.get(KEY), initial);
        assert.equal((await tab.dispatch({kind:'view'})).revision, 0);
        shared.denyWrite = null;
        await tab.dispatch({kind:'advance'});
        assert.equal(JSON.parse(tab.storage.get(KEY)).revision, 1);
    }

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

    // Two tabs start from the same baseline and submit at nearly the same time.
    // The exclusive lock lets one commit; the second observes the new baseline
    // and is rejected instead of overwriting the first tab's progress.
    {
        const shared = {storage: new Map([[KEY, initial]]), locks: createLockManager()};
        const firstTab = await harness(initial, null, shared);
        const secondTab = await harness(initial, null, shared);
        await firstTab.dispatch({kind: 'view'});
        await secondTab.dispatch({kind: 'view'});
        const outcomes = await Promise.allSettled([
            firstTab.dispatch({kind: 'advance'}),
            secondTab.dispatch({kind: 'advance'})
        ]);
        assert.equal(outcomes.filter(item => item.status === 'fulfilled').length, 1);
        assert.equal(outcomes.filter(item => item.status === 'rejected').length, 1);
        assert.equal(JSON.parse(shared.storage.get(KEY)).revision, 1,
            'the losing stale tab must not overwrite the winning save');
        const loser = outcomes[0].status === 'rejected' ? firstTab : secondTab;
        assert.equal((await loser.dispatch({kind:'view'})).revision, 0);
        const reloaded = await harness(null, null, shared);
        assert.equal((await reloaded.dispatch({kind:'view'})).revision, 1);
        await reloaded.dispatch({kind:'advance'});
        assert.equal(JSON.parse(shared.storage.get(KEY)).revision, 2);
    }

    // Fail closed when Web Locks are unavailable instead of using an unsafe fallback.
    {
        const h = await harness(initial, null, {withoutLocks: true});
        await h.dispatch({kind: 'view'});
        await assert.rejects(h.dispatch({kind: 'advance'}), /不支持安全的多标签页存档锁定/);
        assert.equal(h.storage.get(KEY), initial, 'unsupported browsers must not write unsafely');
    }

    // Migration keeps its one-time backup without replacing it on later saves.
    {
        const writes = [];
        const h = await harness(initial, 1, {writes});
        await h.dispatch({kind: 'view'});
        await h.dispatch({kind: 'advance'});
        assert.equal(h.storage.get(BACKUP_KEY), initial);
        await h.dispatch({kind: 'advance'});
        assert.equal(h.storage.get(BACKUP_KEY), initial);
        assert.equal(writes.filter(k => k === BACKUP_KEY).length, 1);
    }

    {
        const oldBackup = '{"revision":-2}';
        const shared = {storage:new Map([[BACKUP_KEY,oldBackup]]), writes:[], denyWrite:KEY};
        const h = await harness(initial, 1, shared);
        await assert.rejects(h.dispatch({kind:'advance'}));
        assert.equal(h.storage.get(KEY), initial);
        assert.equal(h.storage.get(BACKUP_KEY), oldBackup, 'never overwrite an earlier migration backup');
        shared.denyWrite = null;
        await h.dispatch({kind:'advance'});
        assert.equal([...h.storage.entries()].filter(([k,v]) => k !== KEY && v === initial).length,1);
        assert.equal(shared.writes.filter(k => k !== KEY).length,1, 'retry reuses the original backup');
    }

    // An unreadable original uses a timestamped backup. A quota failure after
    // the backup, followed by a full reload at a new time, must not duplicate
    // that original or overwrite an older, different unreadable save.
    {
        const unreadable='{"revision":-3}';
        const earlier='{"revision":-8}';
        const oldKey=`${KEY}.111.bak`;
        const storage=new Map([[KEY,unreadable],[oldKey,earlier]]);
        const shared={storage,restoreFailure:true,denyWrite:KEY,now:222,writes:[]};
        const first=await harness(null,null,shared);
        await assert.rejects(first.dispatch({kind:'advance'}));
        assert.equal(storage.get(KEY),unreadable);
        assert.equal(storage.get(oldKey),earlier);
        const previousBackup=`${KEY}.222.bak`;
        assert.equal(storage.get(previousBackup),unreadable);
        shared.denyWrite=null;
        shared.now=333;
        const afterReload=await harness(null,null,shared);
        await afterReload.dispatch({kind:'advance'});
        assert.equal([...storage].filter(([k,v])=>k.startsWith(KEY+'.')&&k.endsWith('.bak')&&v===unreadable).length,1,
            'timestamp changes on reload must not clone the saved original');
        assert.equal(storage.get(oldKey),earlier);
        assert.equal(storage.get(previousBackup),unreadable);
        assert.notEqual(storage.get(KEY),unreadable);
    }

    console.log('Browser save concurrency and migration backup checks passed.');
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
}).finally(() => clearTimeout(deadline));
