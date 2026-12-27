// Per-engine storage session. The synchronous persist callback runs while the
// host action dispatcher holds the write lock; views only read and do not take it.
const CLINIC_SAVE_KEY = 'com.antares.clinic-in-session.web.demo-v1';

function createBrowserSaveSession(key = CLINIC_SAVE_KEY) {
    let originalSave = null;
    let saveBaseline = null;
    let backupKey = `${key}.before-case-index-v1.bak`;
    let saveError;

    function backUpOriginal() {
        if (originalSave === null) return;
        // Check only this game's backup namespace. A previous tab or a reload
        // after a rejected primary save may already have secured this exact
        // original under another timestamp (or a migration suffix).
        for (let i = 0; i < localStorage.length; i++) {
            const existing = localStorage.key(i);
            if (existing?.startsWith(`${key}.`) && existing.endsWith('.bak') &&
                localStorage.getItem(existing) === originalSave) return;
        }
        let candidate = backupKey;
        for (let i = 1; ; i++) {
            const prior = localStorage.getItem(candidate);
            if (prior === originalSave) return;
            if (prior === null) {
                localStorage.setItem(candidate, originalSave);
                return;
            }
            candidate = backupKey.replace(/\.bak$/, `.${i}.bak`);
        }
    }


    function persist(readNext) {
        try {
            // The caller holds the same lock as older tabs while the WASM
            // transaction persists. Check null too: two new tabs may race.
            if (localStorage.getItem(key) !== saveBaseline) {
                saveError = '存档已在其他页面更新，请刷新后继续。';
                return false;
            }
            backUpOriginal();
            // Read the Wasm memory only after checking CAS and securing a
            // required backup, preserving the original transaction order.
            const next = readNext();
            localStorage.setItem(key, next);
            saveBaseline = next;
            originalSave = null;
            return true;
        } catch {
            return false;
        }
    }

    return {
        readPrimary() {
            saveBaseline = localStorage.getItem(key);
            return saveBaseline;
        },
        preserveOriginal(saved, restoreFailed = false) {
            originalSave = saved;
            if (restoreFailed) backupKey = `${key}.${Date.now()}.bak`;
        },
        persist,
        resetError() { saveError = null; },
        get error() { return saveError; }
    };
}

function withBrowserSaveLock(kind, run) {
    // Web Locks covers the complete transition, not just the primary write.
    // A readonly view works even when the browser provides no lock API.
    if (kind === 'view') return run();
    if (!navigator.locks?.request) {
        throw new Error('当前浏览器不支持安全的多标签页存档锁定，请升级浏览器后重试。');
    }
    return navigator.locks.request('clinic-save', {mode: 'exclusive'}, run);
}
